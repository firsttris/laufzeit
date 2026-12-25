//! Installing a store game: into a folder and a prefix, and into the library.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use super::amazon_steps::install_amazon;
use super::epic_steps::{epic_installed, Download};
use super::gog_steps::install_gog;
use super::install_defaults::new_prefix_path;
use super::library::{adopt_cover, installed_games, read_library};
use super::partial::{log_install_path, subfolders, PartialInstall};
use super::running::{claim_store_install, StoreInstallProgressPayload, StoreInstalls};
use super::tools::legendary;
use super::uninstall::forget_missing_epic;
use super::{amazon, epic};
use crate::commands::icons::{extract_icon_png, save_exe_icon};
use crate::commands::library::{game_key, now_secs};
use crate::commands::logs::{new_log_file, store_log_dir};
use crate::commands::prefixes::{effective_prefix_path, known_prefix};
use crate::config::{update_config, AppConfig, ConfigState};
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::{Game, PrefixInfo, RunnerChoice, StoreContent, StoreKind, StoreLink};

/// Sizes in bytes, as far as the store tells them.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StoreInstallInfo {
    pub download_size: Option<u64>,
    pub disk_size: Option<u64>,
}

/// The choices of the install dialog.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StoreInstallOptions {
    /// The folder the game's own folder is created in.
    pub install_dir: String,
    /// An existing prefix, or `None` for a new one of its own.
    #[serde(default)]
    pub prefix_path: Option<String>,
    pub runner_id: String,
    #[serde(default)]
    pub runner_choice: RunnerChoice,
    #[serde(default)]
    pub content: StoreContent,
}

#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StoreInstallFinishedPayload {
    pub store: StoreKind,
    pub app_name: String,
}

/// The prefix a store game is installed into: the one picked, or a new one
/// of its own, which is added to the prefix list.
fn install_prefix(
    app: &AppHandle,
    state: &State<'_, ConfigState>,
    store: StoreKind,
    app_name: &str,
    picked: Option<&str>,
) -> Result<PathBuf, AppError> {
    if let Some(path) = picked.filter(|path| !path.trim().is_empty()) {
        return Ok(known_prefix(&state.locked(), path)?);
    }
    let path = effective_prefix_path(&new_prefix_path(app, store, app_name)?);
    fs::create_dir_all(&path).map_err(|e| format!("Could not create prefix directory: {e}"))?;
    if !state
        .locked()
        .prefixes
        .iter()
        .any(|prefix| prefix.path == path)
    {
        // An install takes minutes; the config may have changed meanwhile.
        update_config(app, |config| {
            if !config.prefixes.iter().any(|prefix| prefix.path == path) {
                config.prefixes.push(PrefixInfo { path: path.clone() });
            }
            Ok(())
        })?;
    }
    Ok(path)
}

/// Adds an installed store game to the library, unless a game from the
/// same store entry got there meanwhile (installed by another Laufzeit).
pub(crate) fn add_installed(config: &mut AppConfig, game: &Game) -> Result<(), String> {
    if let Some(link) = &game.store {
        if installed_games(&config.games).contains_key(&(link.store, link.app_name.as_str())) {
            return Err(format!("{} is in the library already", game.name));
        }
    }
    config.games.push(game.clone());
    config.library.record_added(&game_key(game), now_secs());
    Ok(())
}

/// Downloads and installs a store game and adds it to the library. Progress
/// goes out as `store-install-progress` events; the tool's output goes to a
/// log under `logs/stores/`. One install at a time per store: the tools
/// refuse a second while one runs.
#[tauri::command]
pub async fn install_store_game(
    app: AppHandle,
    state: State<'_, ConfigState>,
    installs: State<'_, StoreInstalls>,
    store: StoreKind,
    app_name: String,
    options: StoreInstallOptions,
) -> Result<Game, AppError> {
    let result = install(&app, &state, &installs, store, &app_name, options).await;
    // However it ended: a window that reloaded meanwhile only knows the
    // install from its progress events, and learns of the end from this.
    // Not for one that was refused since another runs: that may be the very
    // same game's.
    if !matches!(result, Err(AppError::StoreInstallRunning { .. })) {
        let _ = app.emit(
            "store-install-finished",
            StoreInstallFinishedPayload {
                store,
                app_name: app_name.clone(),
            },
        );
    }
    result
}

pub(super) async fn install(
    app: &AppHandle,
    state: &State<'_, ConfigState>,
    installs: &State<'_, StoreInstalls>,
    store: StoreKind,
    app_name: &str,
    options: StoreInstallOptions,
) -> Result<Game, AppError> {
    let app_name = app_name.to_string();
    let entry = read_library(app, store)
        .into_iter()
        .find(|entry| entry.app_name == app_name)
        .ok_or_else(|| format!("{app_name} is not in the {} library", store.display_name()))?;
    if installed_games(&state.locked().games).contains_key(&(store, app_name.as_str())) {
        return Err(AppError::StoreGameAlreadyInstalled { title: entry.title });
    }
    if options.runner_id.trim().is_empty() {
        return Err("No runner chosen".to_string().into());
    }

    let key = (store, app_name.clone());
    let _slot = installs.enter(app, &key)?;
    // The window and the command line each only know their own installs;
    // this lock is what keeps them from running two of a store's at once.
    let _store_lock = claim_store_install(app, store, &app_name)?;

    // A picked prefix is checked now; a new one is only made once the game
    // is installed, so a failed or cancelled install leaves no unused
    // prefix behind.
    if let Some(picked) = options
        .prefix_path
        .as_deref()
        .filter(|p| !p.trim().is_empty())
    {
        known_prefix(&state.locked(), picked)?;
    }
    let install_dir = PathBuf::from(options.install_dir.trim());
    if !install_dir.is_absolute() {
        return Err(format!("Not an absolute folder: {}", install_dir.display()).into());
    }
    fs::create_dir_all(&install_dir)
        .map_err(|e| format!("Could not create {}: {e}", install_dir.display()))?;
    if state.locked().stores.install_dirs.get(&store) != Some(&install_dir) {
        // Through the config as it is on disk: the command line's copy is
        // from its start, which looking up the defaults may be a while ago.
        let dir = install_dir.clone();
        tokio::task::block_in_place(|| {
            update_config(app, |config| {
                config.stores.install_dirs.insert(store, dir);
                Ok(())
            })
        })?;
    }

    let emit = |percent: f64| {
        let _ = app.emit(
            "store-install-progress",
            StoreInstallProgressPayload {
                store,
                app_name: app_name.clone(),
                percent,
            },
        );
    };
    emit(0.0);
    let log_path = new_log_file(&store_log_dir(app, store.slug(), &app_name)?)?;
    let _partial = PartialInstall {
        app,
        key: &key,
        install_dir: &install_dir,
        log_path: &log_path,
        before: subfolders(&install_dir),
    };

    let installed = match store {
        StoreKind::Epic => {
            let legendary = legendary(app).await?;
            forget_missing_epic(&legendary, &app_name).await;
            let download = Download {
                legendary: &legendary,
                log_path: &log_path,
                installs,
                key: &key,
            };
            let command = legendary.command(epic::install_args(&app_name, &install_dir));
            download.run(command, &emit).await?;
            // The game is there. What a DLC lacks now, the next update brings.
            let dlc = download.dlc(app, &app_name, &Default::default()).await;
            if matches!(dlc, Err(AppError::StoreInstallCancelled)) {
                return Err(AppError::StoreInstallCancelled);
            }
            epic_installed(&legendary, &app_name, &log_path).await?
        }
        StoreKind::Gog => {
            install_gog(
                app,
                &app_name,
                &install_dir,
                &options.content,
                &log_path,
                installs,
                &key,
                &emit,
            )
            .await?
        }
        StoreKind::Amazon => {
            let folder = install_dir.join(amazon::folder_name(&entry.title));
            log_install_path(&log_path, &folder);
            install_amazon(
                app,
                &app_name,
                &install_dir,
                &log_path,
                installs,
                &key,
                &emit,
            )
            .await?
        }
    };

    let prefix_path = install_prefix(app, state, store, &app_name, options.prefix_path.as_deref())?;
    let id = Uuid::new_v4();
    let exe_path = installed.exe_path.clone();
    let icon = save_exe_icon(app, id, extract_icon_png(&exe_path).as_deref());
    let mut game = Game {
        id,
        name: entry.title.clone(),
        exe_path,
        prefix_path,
        runner_id: options.runner_id,
        runner_choice: options.runner_choice,
        env_vars: Default::default(),
        launch_args: String::new(),
        commands: Default::default(),
        notes: String::new(),
        icon,
        steamgriddb_id: None,
        cover_grid_id: None,
        cover_url: None,
        steamgriddb_icon_grid_id: None,
        steamgriddb_icon_url: None,
        artwork: Default::default(),
        umu_id: None,
        umu_store: None,
        overrides: Default::default(),
        store: Some(StoreLink {
            store,
            app_name: app_name.clone(),
            install_path: Some(installed.install_path.clone()),
            prerequisites: installed
                .prerequisites
                .into_iter()
                .filter(|prereq| !prereq.installed)
                .collect(),
            cloud_saves: false,
            content: options.content,
        }),
    };
    adopt_cover(app, store, &entry, &mut game);

    tokio::task::block_in_place(|| update_config(app, |config| add_installed(config, &game)))?;
    emit(100.0);
    Ok(game)
}

/// Whether an install ended for want of space, by what the tools print then:
/// Legendary, gogdl and Nile check before they start, and any of them can
/// run into it on the way.
pub(super) fn disk_full(log: &str) -> bool {
    [
        "Not enough available disk space",
        "Not enough disk space",
        "Not enough space available",
        "No space left on device",
        "Disk quota exceeded",
    ]
    .iter()
    .any(|text| log.contains(text))
}

/// An install that failed, with the error the tool logged (or `fallback`)
/// and the log to read the rest in.
pub(super) fn install_failed(store: StoreKind, log_path: &Path, fallback: String) -> AppError {
    let log_text = fs::read(log_path).unwrap_or_default();
    let log_text = String::from_utf8_lossy(&log_text);
    if disk_full(&log_text) {
        return AppError::StoreDiskFull {
            path: log_path.display().to_string(),
        };
    }
    // Legendary and gogdl log `[cli] ERROR: …`, Nile `ERROR [CLI]: …`.
    let logged = match store {
        StoreKind::Epic | StoreKind::Gog => epic::error_message(&log_text),
        StoreKind::Amazon => amazon::error_message(&log_text),
    };
    AppError::StoreInstallFailed {
        message: logged.unwrap_or(fallback),
        log_path: log_path.display().to_string(),
    }
}
