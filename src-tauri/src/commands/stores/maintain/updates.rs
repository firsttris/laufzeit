//! Whether installed store games have updates: asked of the stores now and
//! then, and kept.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use futures_util::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::commands::library::now_secs;
use crate::commands::stores::epic::Legendary;
use crate::commands::stores::epic_steps::epic_dlc;
use crate::commands::stores::tools::{command_failed, legendary, nile, store_dir, write_private};
use crate::commands::stores::{amazon, epic, gog, install_running};
use crate::config::{AppConfig, ConfigState};
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::{StoreKind, StoreLink};

/// How long the answer to "are there updates?" holds unless asked again.
const CHECK_INTERVAL_SECS: u64 = 20 * 60 * 60;

/// The games with an update, as of the last look.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Updates {
    /// Unix seconds.
    pub(super) checked: u64,
    pub(super) outdated: BTreeSet<String>,
    /// DLC that Legendary wouldn't install, so nobody is asked to update for
    /// it again and again.
    #[serde(default)]
    pub(super) refused_dlc: BTreeSet<String>,
}

fn refused_dlc(app: &AppHandle) -> BTreeSet<String> {
    updates_file(app, StoreKind::Epic)
        .map(|path| read_updates(&path).refused_dlc)
        .unwrap_or_default()
}

pub(in crate::commands::stores) fn refuse_dlc(app: &AppHandle, app_name: &str) {
    if let Ok(path) = updates_file(app, StoreKind::Epic) {
        let mut updates = read_updates(&path);
        updates.refused_dlc.insert(app_name.to_string());
        let _ = write_updates(&path, &updates);
    }
}

pub(super) fn updates_file(app: &AppHandle, store: StoreKind) -> Result<PathBuf, String> {
    Ok(store_dir(app, store)?.join("updates.json"))
}

pub(super) fn read_updates(path: &Path) -> Updates {
    fs::read(path)
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}

pub(super) fn write_updates(path: &Path, updates: &Updates) -> Result<(), String> {
    write_private(path, &serde_json::to_vec(updates).unwrap_or_default())
}

/// The store's games that had an update at the last look.
pub(in crate::commands::stores) fn outdated(app: &AppHandle, store: StoreKind) -> BTreeSet<String> {
    updates_file(app, store)
        .map(|path| read_updates(&path).outdated)
        .unwrap_or_default()
}

/// The library's games installed from `store` whose files are there.
pub(super) fn installed_links(config: &AppConfig, store: StoreKind) -> Vec<StoreLink> {
    config
        .games
        .iter()
        .filter_map(|game| game.store.clone())
        .filter(|link| link.store == store)
        .filter(|link| link.install_path.as_ref().is_some_and(|dir| dir.is_dir()))
        .collect()
}

/// What the stores said about updates.
#[derive(Default)]
pub(super) struct Found {
    pub(super) outdated: BTreeSet<String>,
    /// The games there was no answer for.
    unknown: BTreeSet<String>,
}

/// Asks the store which of `links` have an update.
pub(super) async fn find_outdated(
    app: &AppHandle,
    store: StoreKind,
    links: &[StoreLink],
) -> Result<Found, AppError> {
    let listed: BTreeSet<String> = match store {
        StoreKind::Epic => {
            let legendary = legendary(app).await?;
            let listed = epic_listed_outdated(&legendary).await?;
            let refused = refused_dlc(app);
            let outdated = links.iter().filter(|link| {
                let dlc = epic_dlc(app, &legendary, &link.app_name);
                listed.contains(&link.app_name)
                    || dlc.installed.intersection(&listed).next().is_some()
                    || dlc.missing.difference(&refused).next().is_some()
            });
            outdated.map(|link| link.app_name.clone()).collect()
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
        StoreKind::Gog => return gog_outdated(app, links).await,
    };
    let ours = links.iter().map(|link| link.app_name.clone()).collect();
    Ok(Found {
        outdated: listed.intersection(&ours).cloned().collect(),
        unknown: BTreeSet::new(),
    })
}

/// The apps Legendary lists as outdated, DLC among them.
pub(super) async fn epic_listed_outdated(
    legendary: &Legendary,
) -> Result<BTreeSet<String>, AppError> {
    let output = legendary
        .command(epic::update_check_args())
        .output()
        .await
        .map_err(|e| format!("Could not run Legendary: {e}"))?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    // Without a login it compares with what it knew before, and ends with 0.
    if !output.status.success() || stderr.contains("Login failed!") {
        let message = epic::error_message(&stderr)
            .unwrap_or_else(|| format!("Legendary exited with {}", output.status));
        return Err(command_failed(StoreKind::Epic, message));
    }
    Ok(epic::parse_outdated(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

/// How many games GOG is asked about at once.
const GOG_LOOKUPS: usize = 6;

async fn gog_outdated(app: &AppHandle, links: &[StoreLink]) -> Result<Found, AppError> {
    let manifests = gog::manifests_dir(&store_dir(app, StoreKind::Gog)?.join("gogdl"));
    let installed: Vec<(String, String)> = links
        .iter()
        .filter_map(|link| {
            let build = gog_installed_build(&manifests, link)?;
            Some((link.app_name.clone(), build))
        })
        .collect();
    let answers: Vec<(String, Result<bool, AppError>)> = stream::iter(installed)
        .map(|(app_name, build)| async move {
            let builds = gog_builds(&app_name).await;
            let outdated = builds.map(|builds| gog::is_outdated(&builds, &build));
            (app_name, outdated)
        })
        .buffer_unordered(GOG_LOOKUPS)
        .collect()
        .await;
    sort_answers(answers)
}

/// One game GOG has no answer for (it no longer sells it, say) doesn't keep
/// the others from theirs; without any, there's no connection.
fn sort_answers(answers: Vec<(String, Result<bool, AppError>)>) -> Result<Found, AppError> {
    let mut found = Found::default();
    let mut failure = None;
    let mut answered = false;
    for (app_name, answer) in answers {
        match answer {
            Ok(outdated) => {
                answered = true;
                if outdated {
                    found.outdated.insert(app_name);
                }
            }
            Err(error) => {
                found.unknown.insert(app_name);
                failure = Some(error);
            }
        }
    }
    match failure {
        Some(error) if !answered => Err(error),
        _ => Ok(found),
    }
}

/// The build of an installed GOG game: from the manifest gogdl keeps after
/// each download, or the info file in the game's folder.
pub(super) fn gog_installed_build(manifests: &Path, link: &StoreLink) -> Option<String> {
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
    let found = if links.is_empty() {
        Found::default()
    } else {
        find_outdated(&app, store, &links).await?
    };
    // As it is now: asking takes a while.
    let mut updates = read_updates(&path);
    updates.checked = now_secs();
    updates.outdated = after_look(&updates.outdated, found);
    write_updates(&path, &updates)?;
    Ok(true)
}

pub(super) fn should_check(last: u64, now: u64, force: bool) -> bool {
    // A clock set back would otherwise put it off for as long.
    force || last > now || now - last >= CHECK_INTERVAL_SECS
}

/// The outdated games after a look: one without an answer stays as it was.
fn after_look(before: &BTreeSet<String>, found: Found) -> BTreeSet<String> {
    let kept = before.intersection(&found.unknown).cloned();
    kept.chain(found.outdated.iter().cloned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn one_failed_answer_doesnt_hide_the_others() {
        let error = || Err(command_failed(StoreKind::Gog, "404".to_string()));
        let found = sort_answers(vec![
            ("1".to_string(), error()),
            ("2".to_string(), Ok(true)),
            ("3".to_string(), Ok(false)),
        ])
        .unwrap();
        assert_eq!(found.outdated, set(&["2"]));
        assert_eq!(after_look(&set(&["1", "3"]), found), set(&["1", "2"]));
        assert!(sort_answers(vec![("1".to_string(), error())]).is_err());
        assert!(sort_answers(Vec::new()).unwrap().outdated.is_empty());
    }

    #[test]
    fn reads_the_updates_of_earlier_versions() {
        let updates: Updates = serde_json::from_str(r#"{"checked":5,"outdated":["1"]}"#).unwrap();
        assert_eq!((updates.checked, updates.refused_dlc.len()), (5, 0));
    }
}
