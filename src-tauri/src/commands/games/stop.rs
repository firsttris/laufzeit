//! Ending games: killing one that hangs, stopping one gracefully, also in
//! another Laufzeit, and ending them all when Laufzeit quits.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

use super::launching::{launch_locked_elsewhere, LaunchingGames};
use super::processes::{
    game_processes_visible, kill_process_tree, marked_processes, others_in_prefix, own_processes,
    pkill_pattern, processes_end, signal_processes, GAME_ID_VAR, KILL_GRACE_PERIOD,
};
use super::{env_pairs, log_stdio, RunningGames, WineSession};
use crate::commands::github::read_token;
use crate::commands::runners::{runner_command, wineserver_binary};
use crate::commands::stores;
use crate::commands::umu::ensure_umu;
use crate::config::ConfigState;
use crate::error::AppError;
use crate::game_control::request_stop;
use crate::host_env::{flatpak_id, is_flatpak};
use crate::lock::LockExt;
use crate::models::{Game, Runner, RunnerKind};

/// Ends a running game's whole session, used by both the `kill_game`
/// command and the tray menu's per-game "beenden" entries. The tracked entry
/// itself is removed once `launch_game`'s `child.wait()` observes the
/// process actually exiting, not here.
///
/// `stop_game_gracefully` whenever the game's processes can be seen by
/// their marker (`GAME_ID_VAR`), so natively and in a Flatpak. Otherwise —
/// a game whose processes run on the host while Laufzeit runs in a distrobox,
/// where their environment can't be read — the hard kills below:
///
/// 1. `kill_process_tree` on the process `launch_game` spawned — for a
///    Proton game, this takes down the whole umu container session.
/// 2. SIGTERM to umu-run found by its command line, via `pkill` through
///    `runner_command`: the same container shutdown for a game started
///    through `distrobox-host-exec`, whose real process tree runs on the
///    host and isn't below the relay process we spawned. A no-op for a Wine
///    game, or once step 1 already got it.
/// 3. As a fallback, the same two mechanisms PortProton's `kill_portwine`
///    combines: `wineserver -k9` (asks the whole wine session to terminate
///    via wineserver's own IPC) and `pkill -9 -f` on the game's exe path.
///    These cover a Wine game's wineserver, which detaches from the process
///    tree, and a game started through `distrobox-host-exec`, where the tree
///    visible to us only contains the relay (see `WineSession::wineserver`).
pub async fn kill_running_game(running: &RunningGames, id: Uuid) -> Result<(), String> {
    let game = running
        .0
        .locked()
        .get(&id)
        .cloned()
        .ok_or_else(|| "Game is not running".to_string())?;
    game.killed.store(true, Ordering::SeqCst);

    if is_flatpak() || game_processes_visible(id) {
        stop_game_gracefully(id, &game.session, Some(&game.log_path)).await;
        return Ok(());
    }
    if let Some(pid) = game.pid {
        kill_process_tree(pid).await;
    }
    let session = &game.session;
    let alone = !running
        .0
        .locked()
        .iter()
        .any(|(other, game)| *other != id && game.session.wineprefix == session.wineprefix);
    let wineserver = alone.then_some(session.wineserver.as_path());
    end_game_session(wineserver, &session.wineprefix, &game.exe_path).await
}

/// Steps 2 and 3 of `kill_running_game`'s fallback, which need nothing from
/// the process that started the game: also how `laufzeit game stop` ends a
/// game whose processes it can't see. Without `wineserver`, only the game's
/// own program ends: another one runs in the same prefix.
pub async fn end_game_session(
    wineserver: Option<&Path>,
    wineprefix: &str,
    exe_path: &Path,
) -> Result<(), String> {
    let exe_path = exe_path.to_string_lossy();
    // umu-run's command line is `<python> .../umu/umu-run <exe> <args...>`.
    let umu_signalled = runner_command(Path::new("pkill"), [])
        .args(["-TERM", "-f"])
        .arg(pkill_pattern(&format!("umu-run {exe_path}")))
        .status()
        .await
        .is_ok_and(|status| status.success());
    if umu_signalled {
        tokio::time::sleep(KILL_GRACE_PERIOD).await;
    }

    let wineserver_result = match wineserver {
        Some(wineserver) => runner_command(wineserver, [("WINEPREFIX", wineprefix)])
            .arg("-k9")
            .status()
            .await
            .map(|_| ()),
        None => Ok(()),
    };

    let pkill_result = runner_command(Path::new("pkill"), [])
        .args(["-9", "-f"])
        .arg(pkill_pattern(&exe_path))
        .status()
        .await;

    // Either one actually running is a success; only report an error if
    // both failed to even run (a real environment problem, e.g. neither
    // binary exists) rather than surfacing e.g. wineserver's "no session
    // found" exit code as a failure when the process tree kill already got
    // it.
    match (wineserver_result, pkill_result) {
        (Err(e), Err(_)) => Err(format!("Could not run wineserver: {e}")),
        _ => Ok(()),
    }
}

/// How long each step of `stop_game_gracefully` gives the game to end.
pub(super) const STOP_STEP: Duration = Duration::from_secs(5);

/// The longest `end_wine_session` waits for umu or wineserver.
const END_WINE_SESSION_TIMEOUT: Duration = Duration::from_secs(10);

/// The longest `stop_game_gracefully` takes: `end_wine_session`, then a
/// `STOP_STEP` for the session to end, one after SIGTERM and one after
/// SIGKILL.
pub(super) const GRACEFUL_STOP_MAX: Duration =
    END_WINE_SESSION_TIMEOUT.saturating_add(STOP_STEP.saturating_mul(3));

/// How long `laufzeit game stop` waits for the instance that runs the game to
/// finish a stop it handed over: the longest stop, plus time for that
/// instance's `run_game` to see the game's process exit, record the session
/// and release the lock.
pub(super) const HANDED_OVER_STOP_WAIT: Duration =
    GRACEFUL_STOP_MAX.saturating_add(STOP_STEP.saturating_mul(2));

/// Ends a game the way Lutris does (`Game.force_stop`): first ask its wine
/// session to end, then SIGTERM what's left of its marked processes, and
/// only then SIGKILL. Measured in the Flatpak spike (#48): each
/// soft step ends a game cleanly on its own. The hard kills of the fallback
/// in `kill_running_game` leave a hung game behind in a Flatpak, where
/// pressure-vessel's container shares the app's PID namespace, and orphaned
/// wine services natively, where `wineserver -k9` kills the wineserver
/// before it can end them. A SIGTERM to umu-run alone (Bottles) isn't enough
/// in a Flatpak either: the portal, not umu, owns the container there. Its
/// steps go to `log_path`, if given.
///
/// With another game running in the same prefix, the session is that one's
/// too: only this game's own processes are ended then.
pub async fn stop_game_gracefully(id: Uuid, session: &WineSession, log_path: Option<&Path>) {
    let started = Instant::now();
    let note = |text: String| {
        let Some(log_path) = log_path else {
            return;
        };
        let _ = fs::OpenOptions::new()
            .append(true)
            .open(log_path)
            .and_then(|mut f| {
                use std::io::Write;
                writeln!(f, "[laufzeit] Stop: {text}")
            });
    };
    let shared = others_in_prefix(id, &session.wineprefix);
    let processes = || {
        if shared {
            own_processes(id)
        } else {
            marked_processes(id)
        }
    };
    let mut ended = if shared {
        note("another game runs in the prefix, so its wine session stays".to_string());
        false
    } else {
        note(format!(
            "ending the wine session, {} processes",
            processes().len()
        ));
        end_wine_session(session, log_path).await;
        processes_end(processes, STOP_STEP).await
    };
    for (signal, name) in [(libc::SIGTERM, "SIGTERM"), (libc::SIGKILL, "SIGKILL")] {
        if ended {
            break;
        }
        let left = processes().len();
        note(format!("{name} to {left} processes left"));
        ended = signal_processes(processes, signal).await;
    }
    let outcome = if ended {
        "done"
    } else {
        "processes still left"
    };
    note(format!(
        "{outcome} after {:.1} s",
        started.elapsed().as_secs_f32()
    ));
}

/// Asks the game's wine session to end: `umu-run wineboot -k` for a Proton
/// game (Lutris' `winekill`; `runinprefix`, so it doesn't wait for the game
/// to exit), `wineserver -k` without `-9` for a Wine game. Its output goes to
/// `log_path`, if given. Bounded, so a hanging call can't block the stop.
async fn end_wine_session(session: &WineSession, log_path: Option<&Path>) {
    let mut command = match session.kind {
        RunnerKind::Proton => {
            // Not marked itself, so waiting for the game's processes
            // doesn't wait for this call too.
            let env: Vec<(&str, &str)> = env_pairs(&session.env)
                .into_iter()
                .filter(|(key, _)| *key != GAME_ID_VAR)
                .chain([("PROTON_VERB", "runinprefix"), ("UMU_RUNTIME_UPDATE", "0")])
                .collect();
            let mut command = runner_command(&session.umu_run, env);
            command.args(["wineboot", "-k"]);
            command
        }
        RunnerKind::Wine => {
            let mut command = runner_command(
                &session.wineserver,
                [("WINEPREFIX", session.wineprefix.as_str())],
            );
            command.arg("-k");
            command
        }
    };
    command.stdin(Stdio::null()).kill_on_drop(true);
    match log_path.map(log_stdio) {
        Some(Ok((out, err))) => command.stdout(out).stderr(err),
        _ => command.stdout(Stdio::null()).stderr(Stdio::null()),
    };
    let _ = tokio::time::timeout(END_WINE_SESSION_TIMEOUT, command.status()).await;
}

/// The wine session of `game` under `runner`, for `laufzeit game stop`,
/// which didn't start the game itself: the same values `run_game` uses.
pub async fn game_wine_session(
    app: &AppHandle,
    state: &State<'_, ConfigState>,
    game: &Game,
    runner: &Runner,
) -> Result<WineSession, String> {
    let wineprefix = game.prefix_path.to_string_lossy().into_owned();
    let mut env = vec![("WINEPREFIX".to_string(), wineprefix.clone())];
    let umu_run = match runner.kind {
        RunnerKind::Proton => {
            env.push((
                "PROTONPATH".to_string(),
                runner.path.to_string_lossy().into_owned(),
            ));
            env.extend(game.umu_env());
            ensure_umu(app, read_token(state).as_deref()).await?
        }
        RunnerKind::Wine => PathBuf::new(),
    };
    Ok(WineSession {
        kind: runner.kind,
        umu_run,
        env,
        wineserver: wineserver_binary(&runner.path)?,
        wineprefix,
    })
}

/// `laufzeit game stop` in a Flatpak, for a game whose processes it can't
/// see: every `flatpak run` is its own PID namespace. The game's lock file
/// tells whether another Laufzeit process runs it. That process owns the
/// game's D-Bus name (see `game_control`), whether it's the window, a CLI
/// `game launch` or a Steam `--run`; it gets the stop, and this waits until
/// the game's lock is released. Instead of reporting a stop that didn't
/// happen, says so when the game isn't running, or when its process didn't
/// take the stop (still preparing the launch, or an older Laufzeit).
pub async fn stop_game_in_other_instance(id: Uuid, game_name: &str) -> Result<(), AppError> {
    let game_name = game_name.to_string();
    if !launch_locked_elsewhere(id) {
        return Err(AppError::GameNotRunning { game_name });
    }
    let requested = match flatpak_id() {
        Some(app_id) => tokio::task::spawn_blocking(move || request_stop(&app_id, id))
            .await
            .unwrap_or(false),
        None => false,
    };
    if requested {
        let deadline = Instant::now() + HANDED_OVER_STOP_WAIT;
        while Instant::now() < deadline {
            if !launch_locked_elsewhere(id) {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }
    Err(AppError::GameRunsInOtherInstance { game_name })
}

#[tauri::command]
pub async fn kill_game(
    running: State<'_, RunningGames>,
    launching: State<'_, LaunchingGames>,
    id: String,
) -> Result<(), AppError> {
    let game_id = Uuid::parse_str(&id).map_err(|e| format!("Invalid game id: {e}"))?;
    end_game(&running, &launching, game_id)
        .await
        .map_err(AppError::from)
}

/// Ends a game, or its launch if it hasn't started yet.
async fn end_game(
    running: &RunningGames,
    launching: &LaunchingGames,
    id: Uuid,
) -> Result<(), String> {
    let started = running.0.locked().contains_key(&id);
    if !started && launching.cancel(id) {
        return Ok(());
    }
    kill_running_game(running, id).await
}

/// Ends every game this process launches or runs, and waits until each one's
/// `launch_game` is through, with its play time recorded. Bounded, so a game
/// that can't be ended doesn't keep Laufzeit from quitting.
pub async fn end_all_games(app: &AppHandle) {
    end_games(&app.state::<RunningGames>(), &app.state::<LaunchingGames>()).await;
}

pub(super) async fn end_games(running: &RunningGames, launching: &LaunchingGames) {
    let ends = launching
        .ids()
        .into_iter()
        .map(|id| end_game(running, launching, id));
    futures_util::future::join_all(ends).await;
    // A cancelled launch takes up to two steps, SIGTERM and SIGKILL.
    let deadline = Instant::now() + STOP_STEP * 3;
    while !launching.ids().is_empty() && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Whether the process was started to outlive its terminal (`nohup`).
fn ignores_hangup() -> bool {
    // SAFETY: only reads the current handler into a zeroed struct of its type.
    unsafe {
        let mut current: libc::sigaction = std::mem::zeroed();
        libc::sigaction(libc::SIGHUP, std::ptr::null(), &mut current) == 0
            && current.sa_sigaction == libc::SIG_IGN
    }
}

/// Ends the games before this process does when it's asked to end: Steam's
/// stop button for a game it runs through `--run`, the end of the desktop
/// session, Ctrl+C or the closed terminal of `laufzeit game launch`. They
/// would otherwise go on with nothing left that knows them, and their play
/// time would be lost.
pub fn end_games_on_signal(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        use tokio::signal::unix::{signal, SignalKind};
        let mut kinds = vec![SignalKind::terminate(), SignalKind::interrupt()];
        if !ignores_hangup() {
            kinds.push(SignalKind::hangup());
        }
        let mut signals: Vec<_> = kinds.into_iter().filter_map(|k| signal(k).ok()).collect();
        if signals.is_empty() {
            return;
        }
        let any = signals.iter_mut().map(|signal| Box::pin(signal.recv()));
        futures_util::future::select_all(any).await;
        let installs = stores::end_all_installs(&app);
        futures_util::future::join(end_all_games(&app), installs).await;
        app.exit(0);
    });
}
