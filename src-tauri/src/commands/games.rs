//! The library's games: launching and ending them, readying their prefixes,
//! and their shortcuts. A launch goes through `launch`, its command through
//! `plan`; what's here is the state they share.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::State;
use uuid::Uuid;

use crate::env::{self, Env};
use crate::lock::LockExt;
use crate::models::RunnerKind;

mod desktop_entry;
mod in_prefix;
mod launch;
mod launch_env;
mod launch_steps;
mod launching;
mod library_entries;
mod own_commands;
mod plan;
mod prefix_setup;
mod processes;
mod shortcuts;
mod stop;
mod wine_prefix;

pub(crate) use desktop_entry::{own_executable_path, own_launch, OwnLaunch};
pub use in_prefix::run_installer;
pub(crate) use in_prefix::{prefix_wineserver, run_in_prefix};
pub use launch::{launch_game, launch_game_headless};
pub use launching::LaunchingGames;
pub(crate) use launching::{launch_locked_elsewhere, launch_marker, LaunchGuard};
pub use library_entries::{add_game, list_games, remove_game, update_game};
pub(crate) use prefix_setup::{prepare_prefix, steer_profile_to_steamuser};
pub use processes::game_processes_visible;
pub(crate) use processes::{games_with_processes, GAME_ID_VAR};
pub(crate) use shortcuts::write_shortcut_icon;
pub use shortcuts::{
    create_desktop_shortcut, create_menu_shortcut, ensure_install_desktop_entry,
    relink_legacy_shortcuts,
};
pub use stop::{
    end_all_games, end_game_session, end_games_on_signal, game_wine_session, kill_game,
    kill_running_game, stop_game_gracefully, stop_game_in_other_instance,
};
pub(crate) use wine_prefix::is_win32_prefix;

/// Checks whether `name` resolves to an executable file somewhere on `PATH`,
/// used to gate optional wrappers (e.g. `systemd-inhibit`) that may not be
/// installed on every system. `pub(crate)` since `commands::performance` also
/// needs it (to gate the `pkexec`-based max_map_count fix).
pub(crate) fn command_on_path(name: &str) -> bool {
    command_on_path_in(name, &env::process)
}

fn command_on_path_in(name: &str, env: Env) -> bool {
    env("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(name).is_file()))
        .unwrap_or(false)
}

/// A game process currently running under its runner, tracked so the tray
/// menu can list it and offer to kill it (e.g. when a Proton game hangs).
#[derive(Clone)]
pub struct RunningGame {
    pub name: String,
    /// PID of the process `launch_game` spawned — the outermost wrapper
    /// (gamescope, systemd-inhibit, ...) if any are in use, otherwise
    /// umu-run or wine itself. The root of the process tree
    /// `kill_running_game` takes down. `None` only if the OS didn't report
    /// one.
    pub pid: Option<u32>,
    /// How to reach the game's wine session, for `kill_running_game`.
    pub session: WineSession,
    /// The game's own exe path, as passed to wine/umu-run. Present verbatim
    /// in the command line of the process we spawned and the ones below it,
    /// so it doubles as a `pkill -f` pattern — see `kill_running_game`.
    pub exe_path: PathBuf,
    /// The launch's log, where `stop_game_gracefully` notes its steps.
    pub log_path: PathBuf,
    /// Set by `kill_running_game`, so `run_game` doesn't report the exit
    /// status of a game the user ended as a launch error.
    pub killed: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct RunningGames(pub Mutex<HashMap<Uuid, RunningGame>>);

/// What it takes to reach a game's wine session from outside: to ask it to
/// end (`end_wine_session`) or, as a fallback, to kill it
/// (`end_game_session`).
#[derive(Clone)]
pub struct WineSession {
    pub kind: RunnerKind,
    /// umu-run, for a Proton game.
    pub umu_run: PathBuf,
    /// The game's environment. umu needs at least `WINEPREFIX`, `PROTONPATH`
    /// and the game's `GAMEID`: without `PROTONPATH` it picks its default
    /// Proton and downloads it.
    pub env: Vec<(String, String)>,
    /// Path to the `wineserver` binary belonging to the runner this game was
    /// launched with, and the `WINEPREFIX` it's managing that game's session
    /// under. When a runner is invoked through `distrobox-host-exec` (see
    /// `runner_command`), the process actually runs on the host, in a
    /// different PID namespace than this app, so `RunningGame::pid` only
    /// ever reaches the local relay, not the real process. Running
    /// `wineserver -k` through the same `runner_command` reaches the real
    /// session either way, because wineserver finds it via the prefix's
    /// socket file rather than by PID.
    pub wineserver: PathBuf,
    pub wineprefix: String,
}

/// Appends a `[laufzeit]` note to a game's log; a log that can't be written
/// to only loses the note.
fn append_log_note(log_path: &Path, note: &str) {
    let _ = fs::OpenOptions::new()
        .append(true)
        .open(log_path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, note.as_bytes()));
}

/// A game this Laufzeit is launching or running, for the frontend to pick
/// its state back up after the webview reloaded (the launch events it
/// tracks that state from are gone by then).
#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ActiveGame {
    id: String,
    /// The process runs; otherwise it's still being prepared.
    running: bool,
}

#[tauri::command]
pub fn list_active_games(
    running: State<RunningGames>,
    launching: State<LaunchingGames>,
) -> Vec<ActiveGame> {
    let running: HashSet<Uuid> = running.0.locked().keys().copied().collect();
    launching
        .ids()
        .into_iter()
        .map(|id| ActiveGame {
            id: id.to_string(),
            running: running.contains(&id),
        })
        .collect()
}

/// Holds a `--launch <game-id>` argument found at startup, or forwarded by
/// a second app instance (see `run()` in `lib.rs`), so the frontend can pick
/// it up once and start that game immediately — this is what a desktop
/// shortcut created by `create_desktop_shortcut` invokes the app with. The
/// frontend takes it on startup and again on every `pending-launch` event.
pub struct PendingLaunch(pub Mutex<Option<String>>);

#[tauri::command]
pub fn take_pending_launch(state: State<PendingLaunch>) -> Option<String> {
    state.0.locked().take()
}

/// Holds a `--install <exe-path>` argument found at startup, or forwarded by
/// a second app instance (see `tauri_plugin_single_instance` in `lib.rs`) —
/// the "Install with Laufzeit" file-manager context menu entry launches
/// Laufzeit this way. The frontend picks it up once (via
/// `take_pending_install`, on startup and again on every `pending-install`
/// event a second instance triggers while the app is already running) and
/// opens the installer dialog with this exe path pre-filled.
pub struct PendingInstall(pub Mutex<Option<String>>);

#[tauri::command]
pub fn take_pending_install(state: State<PendingInstall>) -> Option<String> {
    state.0.locked().take()
}

/// An environment as `runner_command` takes it.
pub(crate) fn env_pairs(env: &[(String, String)]) -> Vec<(&str, &str)> {
    env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect()
}

/// Opens a launch's log file for appending, as a stdout/stderr pair for a
/// child process.
pub(crate) fn log_stdio(log_path: &Path) -> Result<(Stdio, Stdio), String> {
    let out = fs::OpenOptions::new()
        .append(true)
        .open(log_path)
        .map_err(|e| format!("Could not open log file: {e}"))?;
    let err = out
        .try_clone()
        .map_err(|e| format!("Could not open log file: {e}"))?;
    Ok((Stdio::from(out), Stdio::from(err)))
}

#[cfg(test)]
mod tests;
