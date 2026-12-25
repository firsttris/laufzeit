//! Updating and repairing installed store games.
//!
//! Whether a game has an update is asked of the store now and then and kept
//! in `updates.json`, so the library can say so without a connection. The
//! tools do the work itself, as they do an install. All three end with 0 on
//! some failures too, so what they left behind decides whether it worked.

use std::fs;
use std::path::Path;

use serde::Deserialize;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use super::accounts::gog_credentials;
use super::amazon_steps::{amazon_installed, NileRun};
use super::download::run_install;
use super::epic_steps::{epic_installed, Download};
use super::gog_steps::gog_installed;
use super::install::install_failed;
use super::running::claim_store_install;
use super::tools::{gogdl, legendary, nile};
use super::{
    amazon, epic, gog, StoreInstallFinishedPayload, StoreInstallProgressPayload, StoreInstalls,
};
use crate::commands::games::LaunchingGames;
use crate::commands::logs::{new_log_file, store_log_dir};
use crate::config::{update_config, AppConfig, ConfigState};
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::{StoreKind, StoreLink, StorePrerequisites};

mod updates;

pub use updates::check_store_updates;
use updates::{epic_listed_outdated, find_outdated, read_updates, updates_file, write_updates};
pub(super) use updates::{outdated, refuse_dlc};

/// What `maintain_store_game` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum StoreMaintenance {
    /// Brings the game to the store's newest version.
    Update,
    /// Checks every file and downloads the broken and missing ones again.
    Repair,
}

/// Updates or repairs an installed store game. It shows its progress and is
/// cancelled like an install.
#[tauri::command]
pub async fn maintain_store_game(
    app: AppHandle,
    state: State<'_, ConfigState>,
    installs: State<'_, StoreInstalls>,
    launching: State<'_, LaunchingGames>,
    id: String,
    action: StoreMaintenance,
) -> Result<(), AppError> {
    let game_id = Uuid::parse_str(&id).map_err(|e| format!("Invalid game id: {e}"))?;
    let link = state
        .locked()
        .games
        .iter()
        .find(|game| game.id == game_id)
        .ok_or_else(|| format!("No game with id {id}"))?
        .store
        .clone()
        .ok_or_else(|| {
            "Only games installed from a store can be updated or repaired".to_string()
        })?;
    let result = maintain(&app, &installs, &launching, game_id, &link, action).await;
    if !matches!(result, Err(AppError::StoreInstallRunning { .. })) {
        let _ = app.emit(
            "store-install-finished",
            StoreInstallFinishedPayload {
                store: link.store,
                app_name: link.app_name.clone(),
            },
        );
    }
    result
}

async fn maintain(
    app: &AppHandle,
    installs: &StoreInstalls,
    launching: &LaunchingGames,
    game_id: Uuid,
    link: &StoreLink,
    action: StoreMaintenance,
) -> Result<(), AppError> {
    let store = link.store;
    let dir = link
        .install_path
        .clone()
        .ok_or_else(|| format!("No install folder known for {}", link.app_name))?;
    if !dir.is_dir() {
        return Err(AppError::StoreFilesMissing {
            path: dir.display().to_string(),
        });
    }
    let key = (store, link.app_name.clone());
    // Not while it runs. From when the store's lock names the game, no
    // launch gets past `ensure_not_changing`, so the claim can go again.
    let running = launching.claim(game_id).ok_or(AppError::GameRunning)?;
    let _slot = installs.enter(app, &key)?;
    let _lock = claim_store_install(app, store, &link.app_name)?;
    drop(running);

    let emit = |percent: f64| {
        let _ = app.emit(
            "store-install-progress",
            StoreInstallProgressPayload {
                store,
                app_name: link.app_name.clone(),
                percent,
            },
        );
    };
    emit(0.0);
    let log_path = new_log_file(&store_log_dir(app, store.slug(), &link.app_name)?)?;

    let installed = match store {
        StoreKind::Epic => {
            let legendary = legendary(app).await?;
            // Legendary goes by the check of a repair that was cancelled,
            // which may be long ago. It deletes the file once it's done.
            let check = legendary
                .config_dir
                .join("tmp")
                .join(format!("{}.repair", link.app_name));
            let _ = fs::remove_file(&check);
            let args = epic::maintain_args(&link.app_name, action);
            let download = Download {
                legendary: &legendary,
                log_path: &log_path,
                installs,
                key: &key,
            };
            let command = legendary.command(args);
            download.run(command, &link.app_name, &emit).await?;
            if check.exists() {
                return Err(install_failed(
                    store,
                    &log_path,
                    "The repair didn't finish".to_string(),
                ));
            }
            if action == StoreMaintenance::Update {
                let outdated = epic_listed_outdated(&legendary).await?;
                download.dlc(app, &link.app_name, &outdated).await?;
            }
            epic_installed(&legendary, &link.app_name, &log_path).await?
        }
        StoreKind::Gog => {
            let gogdl = gogdl(app).await?;
            // Without one, gogdl keeps asking for minutes before it fails.
            gog_credentials(&gogdl).await?;
            let manifest = gog::manifests_dir(&gogdl.config_dir).join(&link.app_name);
            // Without the manifest there's nothing to check the files
            // against; an update then gets every file anew.
            let action = match action {
                StoreMaintenance::Repair if !manifest.is_file() => StoreMaintenance::Update,
                action => action,
            };
            let args = gog::maintain_args(&link.app_name, &dir, action);
            run_install(
                gogdl.command(args),
                "gogdl",
                &log_path,
                installs,
                &key,
                &emit,
            )
            .await?;
            gog_installed(app, &gogdl, &link.app_name, &dir, &log_path, installs, &key).await?
        }
        StoreKind::Amazon => {
            let nile = nile(app).await?;
            // A check of an outdated game makes Nile take it for up to date
            // (it keeps the newest file list without the files), so the
            // update always comes first.
            let run = NileRun {
                nile: &nile,
                app_name: &link.app_name,
                log_path: &log_path,
                installs,
                key: &key,
            };
            let args = |command| amazon::maintain_args(command, &link.app_name, &dir);
            run.download(args("update"), &emit).await?;
            if action == StoreMaintenance::Repair {
                run.repair(args("verify"), &emit).await?;
            }
            amazon_installed(&nile, &link.app_name, &log_path)?
        }
    };

    tokio::task::block_in_place(|| {
        update_config(app, |config| {
            refresh_game(
                config,
                game_id,
                &installed.exe_path,
                installed.prerequisites,
            );
            Ok(())
        })
    })?;

    // Asked again rather than taken for granted. Without an answer the game
    // counts as updated; the next look tells.
    let path = updates_file(app, store)?;
    let mut updates = read_updates(&path);
    let still_outdated = find_outdated(app, store, std::slice::from_ref(link))
        .await
        .is_ok_and(|found| found.outdated.contains(&link.app_name));
    if !still_outdated {
        updates.outdated.remove(&link.app_name);
        write_updates(&path, &updates)?;
    } else if action == StoreMaintenance::Update {
        return Err(install_failed(
            store,
            &log_path,
            "The store still has a newer version after the update".to_string(),
        ));
    }
    emit(100.0);
    Ok(())
}

/// Takes over what a new version changed: its exe if the one before is
/// gone, and what it wants installed first, less what ran already.
fn refresh_game(
    config: &mut AppConfig,
    game_id: Uuid,
    exe_path: &Path,
    prerequisites: Vec<StorePrerequisites>,
) {
    let Some(game) = config.games.iter_mut().find(|game| game.id == game_id) else {
        return;
    };
    if !game.exe_path.is_file() && exe_path.is_file() {
        game.exe_path = exe_path.to_path_buf();
    }
    let Some(link) = &mut game.store else {
        return;
    };
    let before = std::mem::take(&mut link.prerequisites);
    link.prerequisites = prerequisites
        .into_iter()
        .filter(|prereq| !prereq.installed)
        .map(|prereq| {
            before
                .iter()
                .find(|old| old.path == prereq.path && old.args == prereq.args)
                .cloned()
                .unwrap_or(prereq)
        })
        .collect();
}

#[cfg(test)]
mod tests;
