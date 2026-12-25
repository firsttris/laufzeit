//! Launching a game: from the click until it has ended.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Listener, Manager, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use uuid::Uuid;

use super::launch_env::set_wayland_monitor;
use super::launch_steps::{
    available_wrappers, prepare_store_game, spawn_game, stay_until_the_end, switch_primary_output,
    working_dir,
};
use super::launching::{run_unless_cancelled, LaunchingGames};
use super::own_commands;
use super::plan::{self, LaunchPlan, PlanInput};
use super::prefix_setup::{prepare_prefix, PreparedPrefix};
use super::stop::end_games_on_signal;
use super::{append_log_note, RunningGame, RunningGames, WineSession};
use crate::commands::github::read_token;
use crate::commands::graphics::ensure_vkbasalt_conf;
use crate::commands::graphics_cards::list_graphics_cards;
use crate::commands::latest_runners::follow_latest;
use crate::commands::launch_problem;
use crate::commands::logs::{game_log_dir, new_log_file};
use crate::commands::mangohud::ensure_mangohud_conf;
use crate::commands::runners::{find_runner, wineserver_binary};
use crate::commands::stores;
use crate::config::ConfigState;
use crate::error::AppError;
use crate::game_control::serve as serve_game_name;
use crate::host_env::{flatpak_id, is_flatpak};
use crate::locale::LocaleState;
use crate::lock::LockExt;
use crate::models::LaunchMonitor;
use crate::portal::Inhibition;
use crate::tray::rebuild_tray_menu;

#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
struct GameInitializingPayload<'a> {
    pub(super) id: &'a str,
}

#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
struct GameStartedPayload<'a> {
    pub(super) id: &'a str,
    pub(super) log_path: String,
}

#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
struct GameExitedPayload<'a> {
    pub(super) id: &'a str,
    pub(super) exit_code: Option<i32>,
}

#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
struct GameLaunchErrorPayload<'a> {
    pub(super) id: &'a str,
    pub(super) message: AppError,
    pub(super) log_path: Option<String>,
}

/// Launches a game's exe under its configured runner and prefix. stdout/stderr
/// are redirected straight into a per-run log file. The frontend is told about
/// the outcome both via the command's own `Result` and via `game-started` /
/// `game-exited` / `game-launch-error` events, so it can show a live "running"
/// state as well as a final error with a link to the log.
#[tauri::command]
pub async fn launch_game(
    app: AppHandle,
    state: State<'_, ConfigState>,
    running: State<'_, RunningGames>,
    launching: State<'_, LaunchingGames>,
    id: String,
) -> Result<(), AppError> {
    let game_id = Uuid::parse_str(&id).map_err(|e| format!("Invalid game id: {e}"))?;
    // Refused without a `game-launch-error`: that would mark the launch
    // already in progress as failed.
    let Some(guard) = launching.claim(game_id) else {
        return Err(AppError::GameAlreadyRunning);
    };

    let log_path = new_log_file(&game_log_dir(&app, &id)?)?;

    // Every failure from here on is reported in this one place — including
    // ones while still preparing, after `game-initializing` already went out
    // (e.g. a failed umu or Steam Runtime download) — so the frontend never
    // gets stuck showing a launch as still in progress.
    let launch = run_game(&app, &state, &running, &id, &log_path);
    let Some(result) = run_unless_cancelled(&running, &guard, launch).await else {
        append_log_note(&log_path, "[laufzeit] Launch cancelled\n");
        let _ = app.emit(
            "game-exited",
            GameExitedPayload {
                id: &id,
                exit_code: None,
            },
        );
        return Ok(());
    };
    if let Err(message) = &result {
        let _ = app.emit(
            "game-launch-error",
            GameLaunchErrorPayload {
                id: &id,
                message: message.clone(),
                log_path: Some(log_path.display().to_string()),
            },
        );
    }
    result
}

/// Runs a game without any window and exits along with it: how Steam
/// starts games exported to it (`--run <game-id>`, see `commands::steam`),
/// so Steam counts the game as running exactly as long as it really runs.
/// With no window to show an error in, a failure before the game got going
/// becomes a dialog. A game that ran and then exited with an error only
/// sets the exit code; its log has the details.
pub fn launch_game_headless(app: &AppHandle, id: String) {
    end_games_on_signal(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let started = Arc::new(AtomicBool::new(false));
        let flag = started.clone();
        app.listen_any("game-started", move |_| flag.store(true, Ordering::SeqCst));

        let logs_dir = game_log_dir(&app, &id).ok();
        let result = launch_game(app.clone(), app.state(), app.state(), app.state(), id).await;
        let code = match result {
            Ok(()) => 0,
            Err(message) => {
                if !started.load(Ordering::SeqCst) {
                    let locale = app.state::<LocaleState>().get();
                    let mut text = message.localized(locale);
                    if let Some(dir) = logs_dir {
                        text.push_str(&format!("\n\nLogs: {}", dir.display()));
                    }
                    let title = crate::locale::text(locale, "native_launch_title", &[]);
                    let dialog = app
                        .dialog()
                        .message(text)
                        .title(title)
                        .kind(MessageDialogKind::Error);
                    let _ =
                        tauri::async_runtime::spawn_blocking(move || dialog.blocking_show()).await;
                }
                1
            }
        };
        crate::exit_with(&app, code);
    });
}

/// Launches a game and stays with it until it ends: gets the prefix and the
/// store ready, works out the command (see `plan`), starts it, and sees to
/// what follows a game that ended.
async fn run_game(
    app: &AppHandle,
    state: &State<'_, ConfigState>,
    running: &State<'_, RunningGames>,
    id: &str,
    log_path: &Path,
) -> Result<(), AppError> {
    let game_id = Uuid::parse_str(id).map_err(|e| format!("Invalid game id: {e}"))?;
    tokio::task::block_in_place(|| follow_latest(app, Some(game_id)));

    let (game, runners_dir, settings) = {
        let config = state.locked();
        let game = config
            .games
            .iter()
            .find(|g| g.id == game_id)
            .cloned()
            .ok_or_else(|| format!("No game with id {id}"))?;
        let settings = game.overrides.resolve(
            &config.performance,
            &config.graphics,
            &config.mangohud,
            &config.proton,
        );
        (game, config.runners_dir.clone(), settings)
    };
    let token = read_token(state);

    if let Some(link) = &game.store {
        stores::ensure_not_changing(app, link)?;
    }
    let runner = find_runner(&runners_dir, &game.runner_id)?;
    let wineserver = wineserver_binary(&runner.path)?;

    let on_initializing = || {
        let _ = app.emit("game-initializing", GameInitializingPayload { id });
    };
    let PreparedPrefix {
        binary: runner_binary,
        mut env,
    } = prepare_prefix(
        app,
        token.as_deref(),
        &runner,
        &game.prefix_path,
        log_path,
        &on_initializing,
    )
    .await?;

    // Once the prefix is there, as the saves go into it.
    if let Some(note) = stores::cloud::sync_around_launch(app, &game).await {
        append_log_note(log_path, &note);
    }
    let store_launch = match &game.store {
        Some(link) => {
            let launch =
                prepare_store_game(app, &game, link, &runner_binary, &env, log_path).await?;
            env.extend(launch.env.iter().cloned());
            Some(launch)
        }
        None => None,
    };

    let LaunchPlan {
        command,
        mut env,
        exe_path,
        game_args,
        notes,
    } = plan::plan(PlanInput {
        game: &game,
        settings: &settings,
        runner_kind: runner.kind,
        runner_binary: &runner_binary,
        env,
        store: store_launch.as_ref(),
        available: available_wrappers(&settings).await,
        mangohud_conf: settings
            .mangohud
            .enabled
            .then(|| ensure_mangohud_conf(app, id, &settings.mangohud.layout))
            .transpose()?,
        vkbasalt_conf: settings
            .graphics
            .vkbasalt
            .enabled
            .then(|| ensure_vkbasalt_conf(app, id, &settings.graphics.vkbasalt))
            .transpose()?,
        gpu: settings.graphics.gpu.as_ref().and_then(|id| {
            let cards = tokio::task::block_in_place(list_graphics_cards);
            cards.into_iter().find(|card| card.id == *id)
        }),
        inherited: &|name| std::env::var(name).ok(),
    })?;
    for note in notes {
        append_log_note(log_path, note);
    }

    let working_dir = store_launch
        .as_ref()
        .map(|launch| launch.working_dir.as_path())
        .filter(|dir| dir.is_dir())
        .or_else(|| working_dir(&exe_path));
    own_commands::run_before(&game.commands.before, &env, working_dir, log_path).await;

    // Before the game starts: Wine reads the primary output once, at start.
    let primary_switch = if settings.graphics.launch_monitor == LaunchMonitor::Laufzeit {
        switch_primary_output(app, log_path).await
    } else {
        None
    };
    if let Some(switch) = &primary_switch {
        set_wayland_monitor(&mut env, &switch.name, &|name| std::env::var(name).ok());
    }

    let child = spawn_game(&command, &env, &exe_path, &game_args, working_dir, log_path);
    let child = match child {
        Ok(child) => child,
        Err(e) => {
            own_commands::run_after(&game.commands.after, &env, working_dir, log_path).await;
            return Err(e.into());
        }
    };
    let env_after = env.clone();

    let killed = Arc::new(AtomicBool::new(false));
    running.0.locked().insert(
        game_id,
        RunningGame {
            name: game.name.clone(),
            pid: child.id(),
            session: WineSession {
                kind: runner.kind,
                umu_run: runner_binary,
                env,
                wineserver,
                // `kill_running_game` needs this exact value to reach the
                // right wineserver session.
                wineprefix: game.prefix_path.to_string_lossy().into_owned(),
            },
            exe_path: exe_path.clone(),
            log_path: log_path.to_path_buf(),
            killed: killed.clone(),
        },
    );
    rebuild_tray_menu(app);
    // In a Flatpak, so `laufzeit game stop` from another instance reaches it.
    let game_name = match flatpak_id() {
        Some(app_id) => {
            let app = app.clone();
            tokio::task::spawn_blocking(move || serve_game_name(&app, &app_id, game_id))
                .await
                .ok()
                .flatten()
        }
        None => None,
    };

    let _ = app.emit(
        "game-started",
        GameStartedPayload {
            id,
            log_path: log_path.display().to_string(),
        },
    );

    let screen_inhibition = if settings.performance.inhibit_sleep_enabled && is_flatpak() {
        tokio::task::spawn_blocking(|| Inhibition::new("A game is running"))
            .await
            .ok()
            .flatten()
    } else {
        None
    };

    let ended = stay_until_the_end(app, &game, runner.kind, child).await;

    if let Some(inhibition) = screen_inhibition {
        let _ = tokio::task::spawn_blocking(move || drop(inhibition)).await;
    }
    if let Some(switch) = primary_switch {
        let _ = tokio::task::spawn_blocking(move || drop(switch)).await;
    }
    if let Some(name) = game_name {
        let _ = tokio::task::spawn_blocking(move || drop(name)).await;
    }
    app.state::<LaunchingGames>().finishing(game_id);
    running.0.locked().remove(&game_id);
    rebuild_tray_menu(app);

    own_commands::run_after(&game.commands.after, &env_after, working_dir, log_path).await;
    // Before the window hears of the end, so the next start can't overtake it.
    if let Some(note) = stores::cloud::sync_around_launch(app, &game).await {
        append_log_note(log_path, &note);
    }
    let status = ended
        .status
        .map_err(|e| format!("Game process failed: {e}"))?;

    let _ = app.emit(
        "game-exited",
        GameExitedPayload {
            id,
            exit_code: status.code(),
        },
    );

    // What a launcher that left the game running exited with says nothing.
    if !status.success() && !ended.outlasted && !killed.load(Ordering::SeqCst) {
        let cause = tokio::task::block_in_place(|| {
            launch_problem::explain(&exe_path, log_path, ended.played)
        });
        return Err(cause.unwrap_or_else(|| format!("Game exited with status {status}").into()));
    }

    Ok(())
}
