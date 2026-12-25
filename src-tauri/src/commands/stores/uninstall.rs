//! Uninstalling a store game, and only its files.

use std::fs;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, State};
use uuid::Uuid;

use super::amazon::Nile;
use super::epic::Legendary;
use super::library::file_safe;
use super::partial::resolved;
use super::running::{claim_store_install, ensure_not_changing};
use super::tools::{command_failed, legendary, nile, store_dir};
use super::{amazon, epic, gog};
use crate::commands::games::{remove_game, LaunchingGames};
use crate::config::{AppConfig, ConfigState};
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::StoreKind;

/// Makes Legendary forget a game whose files are gone: deleted by hand, or on
/// a drive that isn't connected, and then only removed from the library.
/// It would take it for installed and up to date, and download nothing.
pub(super) async fn forget_missing_epic(legendary: &Legendary, app_name: &str) {
    let installed = legendary
        .output(["list-installed", "--json"])
        .await
        .ok()
        .and_then(|json| epic::parse_installed(&json, app_name).ok().flatten());
    if installed.is_some_and(|game| !game.exe_path.is_file()) {
        let _ = legendary
            .output(["-y", "uninstall", app_name, "--keep-files"])
            .await;
    }
}

/// The same for Nile, whose uninstall skips files that aren't there.
pub(super) async fn forget_missing_amazon(nile: &Nile, app_name: &str) {
    let installed = fs::read_to_string(nile.files_dir().join("installed.json"))
        .ok()
        .and_then(|json| amazon::parse_installed(&json, app_name).ok().flatten());
    if installed.is_some_and(|dir| !dir.is_dir()) {
        let _ = nile.output(["uninstall", app_name]).await;
    }
}

/// Uninstalls a store game: its files through the store's tool, then the
/// game from the library, as `remove_game` removes any other. With
/// `keep_files` it only leaves the library.
#[tauri::command]
pub async fn uninstall_store_game(
    app: AppHandle,
    state: State<'_, ConfigState>,
    launching: State<'_, LaunchingGames>,
    id: String,
    keep_files: Option<bool>,
) -> Result<(), AppError> {
    let game_id = Uuid::parse_str(&id).map_err(|e| format!("Invalid game id: {e}"))?;
    let link = state
        .locked()
        .games
        .iter()
        .find(|game| game.id == game_id)
        .ok_or_else(|| format!("No game with id {id}"))?
        .store
        .clone();
    let link = link.filter(|_| keep_files != Some(true));
    let Some(link) = link else {
        return tokio::task::block_in_place(|| remove_game(app.clone(), launching, id));
    };
    // On a drive that isn't connected, the tools would forget the game and
    // leave its files behind.
    if let Some(dir) = link.install_path.as_ref().filter(|dir| !dir.is_dir()) {
        return Err(AppError::StoreFilesMissing {
            path: dir.display().to_string(),
        });
    }
    {
        // Not while it runs; released again before `remove_game` claims it.
        let Some(_guard) = launching.claim(game_id) else {
            return Err(AppError::GameRunning);
        };
        // Nor during its update or repair, which only briefly claim it.
        ensure_not_changing(&app, &link)?;
        // Each tool has one list of its installed games, which two at once
        // would write over each other. gogdl isn't needed here.
        let _alone = (link.store != StoreKind::Gog)
            .then(|| claim_store_install(&app, link.store, &link.app_name))
            .transpose()?;
        match link.store {
            StoreKind::Epic => {
                let legendary = legendary(&app).await?;
                let output = legendary
                    .command([
                        "-y",
                        "uninstall",
                        link.app_name.as_str(),
                        "--skip-uninstaller",
                    ])
                    .output()
                    .await
                    .map_err(|e| format!("Could not run Legendary: {e}"))?;
                // Legendary exits with 0 whether it uninstalled or not (it
                // can't while another of its commands holds its lock), so
                // its list of installed games tells. A game it no longer
                // lists (deleted by hand, say) leaves the library all the
                // same.
                let installed = legendary
                    .output(["list-installed", "--json"])
                    .await
                    .map_err(|e| command_failed(link.store, e))?;
                if epic::parse_installed(&installed, &link.app_name)?.is_some() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    let message = epic::error_message(&stderr).unwrap_or_else(|| {
                        format!("{} is still installed after the uninstall", link.app_name)
                    });
                    return Err(command_failed(link.store, message));
                }
            }
            StoreKind::Gog => {
                // gogdl has no uninstall: the game's folder goes, once it's
                // certain to be that game's (its info file is in it).
                if let Some(dir) = &link.install_path {
                    let info = gog::info_file(dir, &link.app_name);
                    if !info.is_file() {
                        return Err(AppError::StoreFilesMissing {
                            path: info.display().to_string(),
                        });
                    }
                    let prefixes = known_prefixes(&state.locked());
                    delete_game_dir(dir, &info, &prefixes)
                        .map_err(|e| format!("Could not delete {}: {e}", dir.display()))?;
                }
                if let Ok(dir) = store_dir(&app, StoreKind::Gog) {
                    let manifests = gog::manifests_dir(&dir.join("gogdl"));
                    let _ = fs::remove_file(manifests.join(file_safe(&link.app_name)));
                }
            }
            StoreKind::Amazon => {
                let nile = nile(&app).await?;
                // Nile deletes the files its manifest lists. A game it no
                // longer knows (removed by hand) just leaves the library.
                let known = fs::read_to_string(nile.files_dir().join("installed.json"))
                    .ok()
                    .and_then(|json| amazon::parse_installed(&json, &link.app_name).ok())
                    .flatten()
                    .is_some();
                if known {
                    let (_, stderr) = nile
                        .output(["uninstall", link.app_name.as_str()])
                        .await
                        .map_err(|e| command_failed(link.store, e))?;
                    if let Some(message) = amazon::error_message(&stderr) {
                        return Err(command_failed(link.store, message));
                    }
                }
            }
        }
    }
    // Taken only now: deleting the files can take minutes, and the window
    // doesn't wait for the lock. The game leaves the config as it is now.
    tokio::task::block_in_place(|| remove_game(app.clone(), launching, id))
}

/// Every prefix of the list or of a game.
pub(super) fn known_prefixes(config: &AppConfig) -> Vec<PathBuf> {
    let listed = config.prefixes.iter().map(|prefix| &prefix.path);
    let used = config.games.iter().map(|game| &game.prefix_path);
    listed.chain(used).cloned().collect()
}

/// Deletes a game's folder, the file that tells whose it is last: if
/// something can't be deleted, uninstalling again still knows the folder.
/// What has one of `prefixes` in it stays: an uninstall keeps prefixes.
pub(super) fn delete_game_dir(
    dir: &Path,
    info: &Path,
    prefixes: &[PathBuf],
) -> std::io::Result<()> {
    let prefixes: Vec<PathBuf> = prefixes.iter().map(|path| resolved(path)).collect();
    if prefixes.contains(&resolved(dir)) {
        return Err(std::io::Error::other("it's a prefix as well"));
    }
    let mut kept = false;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path == info {
            continue;
        }
        if entry.file_type()?.is_dir() {
            let real = resolved(&path);
            if prefixes.iter().any(|prefix| prefix.starts_with(&real)) {
                kept = true;
                continue;
            }
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
    }
    if kept {
        return fs::remove_file(info);
    }
    fs::remove_dir_all(dir)
}
