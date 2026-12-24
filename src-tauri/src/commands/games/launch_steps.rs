//! The steps of a launch around the game itself (see `launch`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::AppHandle;

use super::plan::Available;
use super::processes::outlasting_programs_end;
use super::{append_log_note, command_on_path, env_pairs, log_stdio};
use crate::commands::graphics::mako_launcher;
use crate::commands::library::{game_key, record_play_session};
use crate::commands::runners::runner_command;
use crate::commands::stores::{self, StoreLaunch};
use crate::error::AppError;
use crate::host_env::{host_command, is_flatpak};
use crate::lock::LockExt;
use crate::models::{
    split_launch_args, EffectiveSettings, Game, RunnerKind, StoreLink, StorePrerequisites,
};
use crate::primary_output;

/// systemd units for CPU/process schedulers that manage niceness dynamically
/// (auto-nice daemons, sched-ext loaders). GameMode's `gamemoderun` also
/// writes niceness/governor directly, so running both fights over the same
/// knobs — seen in the wild as priority flapping. Checked in `launch_game`.
const COMPETING_SCHEDULER_UNITS: &[&str] = &[
    "ananicy.service",
    "ananicy-cpp.service",
    "scx.service",
    "scx_loader.service",
    "falcond.service",
];

/// Whether one of `COMPETING_SCHEDULER_UNITS` is currently active, in which
/// case GameMode's own niceness/governor tweaks should be skipped in favor of
/// `power_profile` (see `launch_game`).
///
/// One `systemctl is-active` call for all of them, which prints one state
/// per unit, in order.
async fn competing_scheduler_active() -> bool {
    host_command("systemctl")
        .arg("is-active")
        .args(COMPETING_SCHEDULER_UNITS)
        .output()
        .await
        .is_ok_and(|output| any_unit_active(&String::from_utf8_lossy(&output.stdout)))
}

pub(super) fn any_unit_active(states: &str) -> bool {
    states.lines().any(|state| state.trim() == "active")
}

/// The longest a launch waits for `primary_output::switch_to_active_output`.
/// It asks GTK for the window's monitor, KWin over D-Bus and X11, none of
/// which has a timeout of its own; one that never answers would otherwise
/// hold the launch, and with it the game's lock, until Laufzeit is killed.
const PRIMARY_SWITCH_TIMEOUT: Duration = Duration::from_secs(5);

/// Runs `work` on a blocking thread and gives its result, or `None` if it
/// panicked or didn't finish within `limit`. A thread that is still stuck
/// is left behind; whatever it returns later is dropped there, which for a
/// `PrimaryOutputSwitch` puts the primary output back right away.
pub(crate) async fn within_time_limit<T: Send + 'static>(
    limit: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    tokio::time::timeout(limit, tokio::task::spawn_blocking(work))
        .await
        .ok()?
        .ok()
}

/// How often a running game's play time is recorded.
const PLAYTIME_STEP: Duration = Duration::from_secs(5 * 60);

/// Readies a game installed from a store: what it wants in its prefix first
/// runs once, and the store's tool says how it starts. Online games need the
/// account's tokens on their command line, fresh for every launch.
pub(super) async fn prepare_store_game(
    app: &AppHandle,
    game: &Game,
    link: &StoreLink,
    runner_binary: &Path,
    env: &[(String, String)],
    log_path: &Path,
) -> Result<StoreLaunch, AppError> {
    let pending: Vec<_> = link.prerequisites.iter().filter(|p| !p.installed).collect();
    for prereq in &pending {
        run_store_prerequisites(
            runner_binary,
            env,
            &game.exe_path,
            link.install_path.as_deref(),
            prereq,
            log_path,
        )
        .await;
    }
    if !pending.is_empty() {
        // Like the stores' own launchers: whether they worked or not, they
        // aren't run again on every launch. The log shows it.
        let _ = tokio::task::block_in_place(|| stores::mark_prerequisites_installed(app, game.id));
    }
    stores::launch_command(app, link).await
}

/// Looks for the programs and services the settings ask for.
pub(super) async fn available_wrappers(settings: &EffectiveSettings) -> Available {
    let performance = &settings.performance;
    let system_bus = || Path::new("/run/dbus/system_bus_socket").exists();
    let competing_scheduler = performance.gamemode_enabled && competing_scheduler_active().await;
    // `get` tells whether the daemon runs and isn't just installed.
    let power_profiles = (performance.power_profile_enabled || competing_scheduler)
        && command_on_path("powerprofilesctl")
        && system_bus()
        && host_command("powerprofilesctl")
            .arg("get")
            .output()
            .await
            .is_ok_and(|out| out.status.success());
    Available {
        gamescope: command_on_path("gamescope")
            && std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_none(),
        mangoapp: command_on_path("mangoapp"),
        mako: settings.graphics.mako.enabled.then(mako_launcher).flatten(),
        power_profiles,
        inhibit_sleep: !is_flatpak() && command_on_path("systemd-inhibit") && system_bus(),
        competing_scheduler,
    }
}

/// Makes the monitor Laufzeit is on the primary one until what's returned is
/// dropped.
pub(super) async fn switch_primary_output(
    app: &AppHandle,
    log_path: &Path,
) -> Option<primary_output::PrimaryOutputSwitch> {
    let app = app.clone();
    let switched = within_time_limit(PRIMARY_SWITCH_TIMEOUT, move || {
        primary_output::switch_to_active_output(&app)
    })
    .await;
    let note = match &switched {
        Some(switch) => switch.as_ref()?.log_note(),
        None => format!(
            "[laufzeit] Choosing the game's monitor didn't finish within {} s; \
             the game starts without it\n",
            PRIMARY_SWITCH_TIMEOUT.as_secs()
        ),
    };
    append_log_note(log_path, &note);
    switched.flatten()
}

pub(super) fn spawn_game(
    command: &[String],
    env: &[(String, String)],
    exe_path: &Path,
    game_args: &[String],
    working_dir: Option<&Path>,
    log_path: &Path,
) -> Result<tokio::process::Child, String> {
    let (log_out, log_err) = log_stdio(log_path)?;
    let (binary, wrapped) = command.split_first().ok_or("Nothing to start")?;
    let mut command = runner_command(Path::new(binary), env_pairs(env));
    if let Some(dir) = working_dir {
        command.current_dir(dir);
    }
    command
        .args(wrapped)
        .arg(exe_path)
        .args(game_args)
        .stdout(log_out)
        .stderr(log_err)
        // Detaches the game from this app's own process group, so e.g. a
        // Ctrl+C on a dev server running Laufzeit doesn't also hit the game.
        .process_group(0)
        .spawn()
        .map_err(|e| format!("Could not start game: {e}"))
}

/// How a game's session ended.
pub(super) struct Ended {
    pub(super) status: std::io::Result<std::process::ExitStatus>,
    /// Programs of the game went on after what was started had exited.
    pub(super) outlasted: bool,
    pub(super) played: Duration,
}

/// Waits for a game to end. Its play time is recorded along the way, so a
/// crash or a power cut costs minutes, not the evening.
pub(super) async fn stay_until_the_end(
    app: &AppHandle,
    game: &Game,
    runner_kind: RunnerKind,
    mut child: tokio::process::Child,
) -> Ended {
    let started = Instant::now();
    let recorded_until = Mutex::new(started);
    let record_played = || {
        let (app, key) = (app.clone(), game_key(game));
        let played = {
            let mut until = recorded_until.locked();
            // Whole seconds are what's kept; the rest counts next time.
            let played = Duration::from_secs(until.elapsed().as_secs());
            *until += played;
            played
        };
        tokio::task::spawn_blocking(move || record_play_session(&app, &key, played))
    };
    let session = async {
        let status = child.wait().await;
        let outlasted = runner_kind == RunnerKind::Wine && outlasting_programs_end(game.id).await;
        (status, outlasted)
    };
    tokio::pin!(session);
    let (status, outlasted) = loop {
        tokio::select! {
            ended = &mut session => break ended,
            () = tokio::time::sleep(PLAYTIME_STEP) => {
                let _ = record_played().await;
            }
        }
    };
    let _ = record_played().await;
    Ended {
        status,
        outlasted,
        played: started.elapsed(),
    }
}

/// Runs a store game's prerequisites installer (Visual C++ runtimes and
/// the like, see `StorePrerequisites`) in its prefix and waits for it, its
/// output into the launch's log. Best-effort: a game often runs without
/// them, and the log says what happened.
async fn run_store_prerequisites(
    runner_binary: &Path,
    env: &[(String, String)],
    game_exe: &Path,
    install_dir: Option<&Path>,
    prereq: &StorePrerequisites,
    log_path: &Path,
) {
    use std::io::Write;
    let note = |text: String| {
        let _ = fs::OpenOptions::new()
            .append(true)
            .open(log_path)
            .and_then(|mut f| writeln!(f, "[laufzeit] {text}"));
    };
    // Shared redistributables have a path of their own; a game's own
    // installer is inside its install folder.
    let installer = if Path::new(&prereq.path).is_absolute() {
        PathBuf::from(&prereq.path)
    } else {
        let Some(dir) = install_dir
            .map(Path::to_path_buf)
            .or_else(|| store_install_dir(game_exe, &prereq.path))
        else {
            note(format!(
                "Prerequisites skipped: no install folder for {}",
                prereq.path
            ));
            return;
        };
        dir.join(&prereq.path)
    };
    let args = split_launch_args(&prereq.args).unwrap_or_default();
    note(format!(
        "Installing prerequisites: {} ({})",
        prereq.name,
        installer.display()
    ));
    let Ok((log_out, log_err)) = log_stdio(log_path) else {
        return;
    };
    let mut command = runner_command(runner_binary, env_pairs(env));
    if let Some(dir) = installer.parent().filter(|dir| dir.is_dir()) {
        command.current_dir(dir);
    }
    let result = command
        .arg(&installer)
        .args(&args)
        .stdout(log_out)
        .stderr(log_err)
        .status()
        .await;
    match result {
        Ok(status) => note(format!("Prerequisites installer exited with {status}")),
        Err(e) => note(format!("Could not run the prerequisites installer: {e}")),
    }
}

/// The folder a store game is installed in, from its exe and a path
/// relative to that folder: the exe's nearest ancestor holding the path.
pub(super) fn store_install_dir(game_exe: &Path, relative: &str) -> Option<PathBuf> {
    game_exe
        .ancestors()
        .skip(1)
        .find(|dir| dir.join(relative).exists())
        .map(Path::to_path_buf)
}

/// The folder a game starts in: its exe's own, as Windows starts a program
/// from a shortcut. Plenty of games read files next to the exe by a
/// relative path — Age of Empires IV its `App.ini`, without which it quits
/// right away — so starting them from wherever Laufzeit itself runs breaks
/// them. `None` for an exe whose folder is gone (the launch reports that).
pub(super) fn working_dir(exe: &Path) -> Option<&Path> {
    exe.parent().filter(|dir| dir.is_dir())
}
