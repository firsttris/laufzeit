//! Updating and repairing installed store games.
//!
//! Whether a game has an update is asked of the store now and then and kept
//! in `updates.json`, so the library can say so without a connection. The
//! tools do the work itself, as they do an install. All three end with 0 on
//! some failures too, so what they left behind decides whether it worked.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use super::{
    amazon, amazon_installed, claim_store_install, command_failed, epic, epic_installed, gog,
    gog_installed, gogdl, install_failed, install_running, legendary, nile, run_install, store_dir,
    write_private, StoreInstallFinishedPayload, StoreInstallProgressPayload, StoreInstalls,
};
use crate::commands::games::LaunchingGames;
use crate::commands::library::now_secs;
use crate::commands::logs::{new_log_file, store_log_dir};
use crate::config::{update_config, AppConfig, ConfigState};
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::{StoreKind, StoreLink, StorePrerequisites};

/// How long the answer to "are there updates?" holds unless asked again.
const CHECK_INTERVAL_SECS: u64 = 20 * 60 * 60;

/// The games with an update, as of the last look.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
struct Updates {
    /// Unix seconds.
    checked: u64,
    outdated: BTreeSet<String>,
}

fn updates_file(app: &AppHandle, store: StoreKind) -> Result<PathBuf, String> {
    Ok(store_dir(app, store)?.join("updates.json"))
}

fn read_updates(path: &Path) -> Updates {
    fs::read(path)
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}

fn write_updates(path: &Path, updates: &Updates) -> Result<(), String> {
    write_private(path, &serde_json::to_vec(updates).unwrap_or_default())
}

/// The store's games that had an update at the last look.
pub(super) fn outdated(app: &AppHandle, store: StoreKind) -> BTreeSet<String> {
    updates_file(app, store)
        .map(|path| read_updates(&path).outdated)
        .unwrap_or_default()
}

/// The library's games installed from `store` whose files are there.
fn installed_links(config: &AppConfig, store: StoreKind) -> Vec<StoreLink> {
    config
        .games
        .iter()
        .filter_map(|game| game.store.clone())
        .filter(|link| link.store == store)
        .filter(|link| link.install_path.as_ref().is_some_and(|dir| dir.is_dir()))
        .collect()
}

/// Asks the store which of `links` have an update.
async fn find_outdated(
    app: &AppHandle,
    store: StoreKind,
    links: &[StoreLink],
) -> Result<BTreeSet<String>, AppError> {
    let listed: BTreeSet<String> = match store {
        StoreKind::Epic => {
            let tsv = legendary(app)
                .await?
                .output(epic::update_check_args())
                .await
                .map_err(|e| command_failed(store, e))?;
            epic::parse_outdated(&tsv)
        }
        StoreKind::Amazon => {
            let nile = nile(app).await?;
            // The list of updates compares with the account's library.
            let (json, stderr) = nile
                .output(["list-updates", "--json"])
                .await
                .map_err(|e| command_failed(store, e))?;
            amazon::parse_outdated(&json)
                .map_err(|e| command_failed(store, amazon::error_message(&stderr).unwrap_or(e)))?
        }
        StoreKind::Gog => {
            let manifests = gog::manifests_dir(&store_dir(app, store)?.join("gogdl"));
            let mut outdated = BTreeSet::new();
            for link in links {
                let Some(build) = gog_installed_build(&manifests, link) else {
                    continue;
                };
                let builds = gog_builds(&link.app_name).await?;
                if gog::is_outdated(&builds, &build) {
                    outdated.insert(link.app_name.clone());
                }
            }
            outdated
        }
    };
    let ours = links.iter().map(|link| link.app_name.clone()).collect();
    Ok(listed.intersection(&ours).cloned().collect())
}

/// The build of an installed GOG game: from the manifest gogdl keeps after
/// each download, or the info file in the game's folder.
fn gog_installed_build(manifests: &Path, link: &StoreLink) -> Option<String> {
    let info = link
        .install_path
        .as_ref()
        .map(|dir| gog::info_file(dir, &link.app_name));
    [Some(manifests.join(&link.app_name)), info]
        .into_iter()
        .flatten()
        .find_map(|path| gog::build_id(&fs::read_to_string(path).ok()?))
}

/// The builds GOG offers of a game. Public, so no login is needed.
async fn gog_builds(app_name: &str) -> Result<String, AppError> {
    let url = format!(
        "https://content-system.gog.com/products/{app_name}/os/windows/builds?generation=2"
    );
    let answer = async {
        crate::http::client()
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await
    };
    answer
        .await
        .map_err(|e| command_failed(StoreKind::Gog, format!("Could not reach GOG: {e}")))
}

/// Looks for updates of a store's installed games: when the last look is a
/// while ago, or now with `force`. Whether it looked.
#[tauri::command]
pub async fn check_store_updates(
    app: AppHandle,
    state: State<'_, ConfigState>,
    store: StoreKind,
    force: bool,
) -> Result<bool, AppError> {
    let path = updates_file(&app, store)?;
    let last = read_updates(&path);
    let links = installed_links(&state.locked(), store);
    // Not beside an install either: the tools keep one login file.
    if !should_check(last.checked, now_secs(), force) || install_running(&app, store).is_some() {
        return Ok(false);
    }
    // Without a game there's nothing to ask, nor a tool to download for it.
    let outdated = if links.is_empty() {
        BTreeSet::new()
    } else {
        find_outdated(&app, store, &links).await?
    };
    write_updates(
        &path,
        &Updates {
            checked: now_secs(),
            outdated,
        },
    )?;
    Ok(true)
}

fn should_check(last: u64, now: u64, force: bool) -> bool {
    // A clock set back would otherwise put it off for as long.
    force || last > now || now - last >= CHECK_INTERVAL_SECS
}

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
    let run = |command, tool| run_install(command, tool, &log_path, installs, &key, &emit);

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
            run(legendary.command(args), "Legendary").await?;
            if check.exists() {
                return Err(install_failed(
                    store,
                    &log_path,
                    "The repair didn't finish".to_string(),
                ));
            }
            epic_installed(&legendary, &link.app_name, &log_path).await?
        }
        StoreKind::Gog => {
            let gogdl = gogdl(app).await?;
            let manifest = gog::manifests_dir(&gogdl.config_dir).join(&link.app_name);
            // Without the manifest there's nothing to check the files
            // against; an update then gets every file anew.
            let action = match action {
                StoreMaintenance::Repair if !manifest.is_file() => StoreMaintenance::Update,
                action => action,
            };
            let args = gog::maintain_args(&link.app_name, &dir, action);
            run(gogdl.command(args), "gogdl").await?;
            gog_installed(app, &gogdl, &link.app_name, &dir, &log_path, installs, &key).await?
        }
        StoreKind::Amazon => {
            let nile = nile(app).await?;
            // A check of an outdated game makes Nile take it for up to date
            // (it keeps the newest file list without the files), so the
            // update always comes first.
            run(
                nile.command(amazon::maintain_args("update", &link.app_name, &dir)),
                "Nile",
            )
            .await?;
            if action == StoreMaintenance::Repair {
                run(
                    nile.command(amazon::maintain_args("verify", &link.app_name, &dir)),
                    "Nile",
                )
                .await?;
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
        .is_ok_and(|outdated| outdated.contains(&link.app_name));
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
