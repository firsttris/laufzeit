//! The library's games: listing, adding, changing and removing them.

use std::fs;

use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

use super::desktop_entry::{applications_directory, desktop_directory};
use super::launching::LaunchingGames;
use super::shortcuts::game_shortcuts;
use crate::commands::graphics::vkbasalt_conf_path;
use crate::commands::icons::{exe_icon_path, extract_icon_png, save_exe_icon};
use crate::commands::library::{game_key, now_secs};
use crate::commands::logs::game_log_dir;
use crate::commands::mangohud::mangohud_conf_path;
use crate::commands::steamgriddb::{artwork_dir, listed, remove_game_artwork_files, ListedGame};
use crate::config::{edit_config, ConfigState};
use crate::env;
use crate::error::AppError;
use crate::host_env::host_std_command;
use crate::lock::LockExt;
use crate::models::{normalize_umu_id, normalize_umu_store, split_launch_args, Game, GameInput};

#[tauri::command(async)]
pub fn list_games(app: AppHandle, state: State<ConfigState>) -> Result<Vec<ListedGame>, AppError> {
    let games = state.locked().games.clone();
    Ok(listed(games, &artwork_dir(&app)?))
}

/// A store only means something alongside an id.
pub(super) fn umu_fields(
    id: Option<String>,
    store: Option<String>,
) -> (Option<String>, Option<String>) {
    let id = normalize_umu_id(id);
    let store = id.as_ref().and(normalize_umu_store(store));
    (id, store)
}

#[tauri::command(async)]
pub fn add_game(app: AppHandle, game: GameInput) -> Result<Game, AppError> {
    // Checked here too, so a typo shows up when saving rather than as a
    // failed launch.
    split_launch_args(&game.launch_args)?;
    split_launch_args(&game.commands.wrapper)?;
    let icon = extract_icon_png(&game.exe_path);
    let (umu_id, umu_store) = umu_fields(game.umu_id, game.umu_store);
    let id = Uuid::new_v4();
    let icon = save_exe_icon(&app, id, icon.as_deref());
    let new_game = Game {
        id,
        name: game.name,
        exe_path: game.exe_path,
        prefix_path: game.prefix_path,
        runner_id: game.runner_id,
        runner_choice: game.runner_choice,
        env_vars: game.env_vars,
        launch_args: game.launch_args,
        commands: game.commands,
        notes: game.notes,
        icon,
        steamgriddb_id: None,
        cover_grid_id: None,
        cover_url: None,
        steamgriddb_icon_grid_id: None,
        steamgriddb_icon_url: None,
        artwork: Default::default(),
        umu_id,
        umu_store,
        overrides: game.overrides,
        store: None,
    };

    edit_config(&app, |config| {
        config.games.push(new_game.clone());
        config
            .library
            .record_added(&game_key(&new_game), now_secs());
        Ok(new_game)
    })
}

#[tauri::command(async)]
pub fn update_game(
    app: AppHandle,
    state: State<ConfigState>,
    id: String,
    game: GameInput,
) -> Result<Game, AppError> {
    let game_id = Uuid::parse_str(&id).map_err(|e| format!("Invalid game id: {e}"))?;
    split_launch_args(&game.launch_args)?;
    split_launch_args(&game.commands.wrapper)?;
    let find = |games: &[Game]| -> Result<usize, String> {
        games
            .iter()
            .position(|g| g.id == game_id)
            .ok_or_else(|| format!("No game with id {id}"))
    };

    // Parsing the exe for its icon means reading all of it, so that only
    // happens when there's something new to find — and outside the lock.
    let needs_icon = {
        let config = state.locked();
        let existing = &config.games[find(&config.games)?];
        existing.exe_path != game.exe_path || existing.icon.is_none()
    };
    let icon = needs_icon
        .then(|| save_exe_icon(&app, game_id, extract_icon_png(&game.exe_path).as_deref()));

    edit_config(&app, |config| {
        let index = find(&config.games)?;
        let existing = &mut config.games[index];

        if let Some(icon) = icon {
            existing.icon = icon;
        }
        existing.name = game.name;
        existing.exe_path = game.exe_path;
        existing.prefix_path = game.prefix_path;
        existing.runner_id = game.runner_id;
        existing.runner_choice = game.runner_choice;
        existing.env_vars = game.env_vars;
        existing.launch_args = game.launch_args;
        existing.commands = game.commands;
        existing.notes = game.notes;
        let (umu_id, umu_store) = umu_fields(game.umu_id, game.umu_store);
        // Another id says anew which game it is.
        if existing.umu_id != umu_id {
            config.library.steam_apps.remove(&game_key(existing));
        }
        (existing.umu_id, existing.umu_store) = (umu_id, umu_store);
        existing.overrides = game.overrides;
        Ok(existing.clone())
    })
}

/// Removes a game from the library along with everything Laufzeit made for
/// it: its configs, icon and artwork, logs, and its desktop and menu
/// shortcuts, which would otherwise launch a game that no longer exists.
/// Its prefix stays, which other games may share. Best-effort past the
/// config itself: a leftover file is no reason to keep the game.
///
/// Refused while the game is launching or running (here or in a Laufzeit
/// Steam started), which still writes to its logs; the claim also keeps it
/// from being started while it's removed.
#[tauri::command(async)]
pub fn remove_game(
    app: AppHandle,
    launching: State<LaunchingGames>,
    id: String,
) -> Result<(), AppError> {
    let game_id = Uuid::parse_str(&id).map_err(|e| format!("Invalid game id: {e}"))?;
    let Some(_guard) = launching.claim(game_id) else {
        return Err(AppError::GameRunning);
    };
    edit_config(&app, |config| {
        let Some(game) = config.games.iter().find(|g| g.id == game_id) else {
            return Err(format!("No game with id {id}").into());
        };
        let game = game.clone();
        config.library.game_removed(&game);
        config.games.retain(|g| g.id != game_id);
        Ok(())
    })?;

    let legacy_shortcut_icon = app
        .path()
        .app_data_dir()
        .map(|dir| dir.join("shortcut-icons").join(format!("{id}.png")))
        .map_err(|e| e.to_string());
    for path in [
        vkbasalt_conf_path(&app, &id),
        mangohud_conf_path(&app, &id),
        exe_icon_path(&app, game_id),
        legacy_shortcut_icon,
    ]
    .into_iter()
    .flatten()
    {
        let _ = fs::remove_file(path);
    }
    remove_game_artwork_files(&app, game_id);
    if let Ok(logs) = game_log_dir(&app, &id) {
        let _ = fs::remove_dir_all(logs);
    }

    let desktop_shortcuts = desktop_directory(&env::process)
        .map(|dir| game_shortcuts(&dir, game_id))
        .unwrap_or_default();
    for shortcut in desktop_shortcuts {
        let _ = fs::remove_file(shortcut);
    }
    if let Ok(applications_dir) = applications_directory(&env::process) {
        let menu_entries = game_shortcuts(&applications_dir, game_id);
        for entry in &menu_entries {
            let _ = fs::remove_file(entry);
        }
        if !menu_entries.is_empty() {
            let _ = host_std_command("update-desktop-database")
                .arg(&applications_dir)
                .status();
        }
    }
    Ok(())
}
