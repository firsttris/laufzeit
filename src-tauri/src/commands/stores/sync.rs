//! Fetching a store account's games: when it's asked for, and by itself once
//! a day.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::stream::{self, StreamExt};
use tauri::{AppHandle, State};

use super::accounts::{gog_credentials, gog_get};
use super::library::{
    cover_cache_path, library_cache_path, read_library, store_games, write_library, StoreGame,
    StoreLibraryEntry,
};
use super::tools::{command_failed, gogdl, legendary, nile, nile_config_dir, store_dir};
use super::{amazon, epic, gog, maintain};
use crate::commands::library::now_secs;
use crate::commands::steamgriddb::{artwork_dir, download_image_unchecked};
use crate::config::ConfigState;
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::StoreKind;

/// How many covers download at once after a sync.
const COVER_DOWNLOADS: usize = 6;

/// Downloads the covers not cached yet. Best-effort: a game without one
/// shows the placeholder.
async fn cache_covers(app: &AppHandle, store: StoreKind, entries: &[StoreLibraryEntry]) {
    let Ok(artwork) = artwork_dir(app) else {
        return;
    };
    if fs::create_dir_all(&artwork).is_err() {
        return;
    }
    let missing: Vec<(String, PathBuf)> = entries
        .iter()
        .filter_map(|entry| {
            let path = cover_cache_path(&artwork, store, entry)?;
            let url = entry.cover_url.clone()?;
            (!path.is_file()).then_some((url, path))
        })
        .collect();
    stream::iter(missing)
        .for_each_concurrent(COVER_DOWNLOADS, |(url, path)| async move {
            if !cover_url_allowed(store, &url) {
                return;
            }
            if let Ok(bytes) = download_image_unchecked(&url).await {
                let tmp = path.with_extension("part");
                if fs::write(&tmp, bytes).is_ok() {
                    let _ = fs::rename(&tmp, &path);
                }
            }
        })
        .await;
}

fn cover_url_allowed(store: StoreKind, url: &str) -> bool {
    match store {
        StoreKind::Epic => epic::is_epic_image_url(url),
        StoreKind::Gog => gog::is_gog_image_url(url),
        StoreKind::Amazon => amazon::is_amazon_image_url(url),
    }
}

/// Fetches the account's game list from the store and caches it, with
/// the covers.
#[tauri::command]
pub async fn sync_store_library(
    app: AppHandle,
    state: State<'_, ConfigState>,
    store: StoreKind,
) -> Result<Vec<StoreGame>, AppError> {
    let entries = fetch_library(&app, store).await?;
    write_library(&app, store, &entries)?;
    cache_covers(&app, store, &entries).await;
    let games = state.locked().games.clone();
    Ok(store_games(
        store,
        &entries,
        &games,
        &maintain::outdated(&app, store),
        artwork_dir(&app).ok().as_deref(),
    ))
}

/// How long a fetched game list is taken as it is. A bit under a day, so
/// that somebody who plays every evening gets it every evening.
const LIBRARY_MAX_AGE: Duration = Duration::from_secs(20 * 60 * 60);

/// Fetches a connected store's game list again when it's due, for the games
/// bought meanwhile. Whether it did.
#[tauri::command]
pub async fn sync_due_store_library(app: AppHandle, store: StoreKind) -> Result<bool, AppError> {
    // There's only a list from a store that was connected.
    if !is_due(&library_cache_path(&store_dir(&app, store)?)) {
        return Ok(false);
    }
    let entries = fetch_library(&app, store).await?;
    // Disconnected meanwhile: its games are gone for good then.
    let connected = library_cache_path(&store_dir(&app, store)?).exists();
    if connected {
        write_library(&app, store, &entries)?;
        cache_covers(&app, store, &entries).await;
    }
    Ok(connected)
}

fn is_due(list: &Path) -> bool {
    let modified = fs::metadata(list).and_then(|metadata| metadata.modified());
    modified.is_ok_and(|at| at.elapsed().is_ok_and(|age| age > LIBRARY_MAX_AGE))
}

/// The account's games as the store has them now.
async fn fetch_library(
    app: &AppHandle,
    store: StoreKind,
) -> Result<Vec<StoreLibraryEntry>, AppError> {
    let entries = ask_library(app, store).await;
    // Nile keeps a login Amazon no longer accepts, which would go on
    // showing as connected.
    if let (Err(AppError::StoreNotConnected { .. }), StoreKind::Amazon) = (&entries, store) {
        if let Ok(dir) = nile_config_dir(app) {
            for file in amazon::login_files(&amazon::files_dir(&dir)) {
                let _ = fs::remove_file(file);
            }
        }
    }
    entries
}

async fn ask_library(
    app: &AppHandle,
    store: StoreKind,
) -> Result<Vec<StoreLibraryEntry>, AppError> {
    Ok(match store {
        StoreKind::Epic => {
            let legendary = legendary(app).await?;
            let json = legendary
                .output(epic::library_args())
                .await
                .map_err(|e| command_failed(store, e))?;
            epic::parse_library(&json)?
        }
        StoreKind::Gog => gog_library(app).await?,
        StoreKind::Amazon => {
            let nile = nile(app).await?;
            let (_, stderr) = nile
                .output(amazon::library_sync_args())
                .await
                .map_err(|e| command_failed(store, e))?;
            // Nile logs a failed login but exits with 0, and leaves the list
            // of the last sync in place.
            if let Some(message) = amazon::error_message(&stderr) {
                if amazon::needs_login(&message) {
                    return Err(command_failed(store, message));
                }
            }
            match fs::read_to_string(nile.files_dir().join("library.json")) {
                Ok(json) => amazon::parse_library(&json)?,
                // Nile logs a failed sync but exits with 0.
                Err(_) => match amazon::error_message(&stderr) {
                    Some(message) => return Err(command_failed(store, message)),
                    None => Vec::new(),
                },
            }
        }
    })
}

/// How many games' details are fetched from GOG at once during a sync.
const GOG_LOOKUPS: usize = 8;

/// The GOG account's games: the ids from Galaxy's library, page by page,
/// then each one's title and cover from GOG's game database. A game known
/// from the last sync isn't looked up again; one whose details can't be had
/// is left out until the next sync.
async fn gog_library(app: &AppHandle) -> Result<Vec<StoreLibraryEntry>, AppError> {
    let gogdl = gogdl(app).await?;
    let credentials = gog_credentials(&gogdl).await?;
    let mut ids = Vec::new();
    let mut page_token: Option<String> = None;
    loop {
        let mut url = reqwest::Url::parse(&format!(
            "https://galaxy-library.gog.com/users/{}/releases",
            credentials.user_id
        ))
        .map_err(|e| e.to_string())?;
        if let Some(token) = &page_token {
            url.query_pairs_mut().append_pair("page_token", token);
        }
        let json = gog_get(url.as_str(), &credentials.access_token).await?;
        let (page_ids, next) = gog::parse_library_page(&json)?;
        ids.extend(page_ids);
        match next {
            // A token that comes back again would loop forever.
            Some(next) if page_token.as_ref() != Some(&next) => page_token = Some(next),
            _ => break,
        }
    }
    ids.sort();
    ids.dedup();
    let token = credentials.access_token.as_str();
    let (mut entries, mut unknown) = split_known(read_library(app, StoreKind::Gog), ids);
    let left_out_file = store_dir(app, StoreKind::Gog)?.join("left-out.json");
    let mut left_out = read_left_out(&left_out_file, now_secs());
    unknown.retain(|id| !left_out.contains_key(id));
    let found: Vec<(String, Option<StoreLibraryEntry>)> = stream::iter(unknown)
        .map(|id| async move {
            let url = format!("https://gamesdb.gog.com/platforms/gog/external_releases/{id}");
            let json = gog_get(&url, token).await.ok()?;
            Some((id, gog::parse_gamesdb(&json)))
        })
        .buffer_unordered(GOG_LOOKUPS)
        .filter_map(|answer| async move { answer })
        .collect()
        .await;
    for (id, entry) in found {
        match entry {
            Some(entry) => entries.push(entry),
            None => drop(left_out.insert(id, now_secs())),
        }
    }
    let _ = fs::write(
        left_out_file,
        serde_json::to_vec(&left_out).unwrap_or_default(),
    );
    entries.sort_by_key(|entry| entry.title.to_lowercase());
    Ok(entries)
}

/// The ids that aren't for the library, with when GOG said so (Unix seconds),
/// less the ones to ask about again.
pub(super) fn read_left_out(path: &Path, now: u64) -> BTreeMap<String, u64> {
    let mut left_out: BTreeMap<String, u64> = fs::read(path)
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default();
    left_out.retain(|_, at| now.saturating_sub(*at) < 30 * 24 * 60 * 60);
    left_out
}

/// The cached entries the account still has, and the ids to look up: those
/// not cached, or cached without a cover.
pub(super) fn split_known(
    cached: Vec<StoreLibraryEntry>,
    mut ids: Vec<String>,
) -> (Vec<StoreLibraryEntry>, Vec<String>) {
    let known: Vec<StoreLibraryEntry> = cached
        .into_iter()
        .filter(|entry| entry.cover_url.is_some() && ids.contains(&entry.app_name))
        .collect();
    ids.retain(|id| !known.iter().any(|entry| &entry.app_name == id));
    (known, ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TestDir;

    #[test]
    fn a_list_is_fetched_again_after_a_day_if_there_is_one() {
        let dir = TestDir::new("due-library");
        let list = dir.join("library.json");
        assert!(!is_due(&list), "never connected");
        fs::write(&list, "[]").unwrap();
        assert!(!is_due(&list));
        let yesterday = std::time::SystemTime::now() - Duration::from_secs(24 * 60 * 60);
        let file = fs::File::options().write(true).open(&list).unwrap();
        file.set_modified(yesterday).unwrap();
        assert!(is_due(&list));
    }
}
