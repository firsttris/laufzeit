//! The games of a store's account: the list kept from the last sync, its
//! covers, and which of them are installed.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use futures_util::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use super::accounts::{gog_credentials, gog_get};
use super::tools::{command_failed, gogdl, legendary, nile, nile_config_dir, store_dir};
use super::{amazon, epic, gog, maintain};
use crate::commands::library::now_secs;
use crate::commands::steamgriddb::{
    artwork_dir, asset_cache_path, download_image_unchecked, image_extension,
    remove_stale_asset_files,
};
use crate::config::ConfigState;
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::{Game, StoreKind};

/// A game of a store account, as listed by the store's tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoreLibraryEntry {
    /// The store's id for it.
    pub app_name: String,
    pub title: String,
    /// The store's cover image, if it has one Laufzeit can use.
    #[serde(default)]
    pub cover_url: Option<String>,
}

/// A game of a connected store account, for the library.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StoreGame {
    pub store: StoreKind,
    pub app_name: String,
    pub title: String,
    /// The cached cover file, loaded through the asset protocol.
    pub cover_path: Option<String>,
    /// The library game it was installed as; `None` while not installed.
    pub game_id: Option<String>,
    /// Installed, and the store had a newer version at the last look.
    pub update_available: bool,
}

pub(super) fn library_cache_path(dir: &Path) -> PathBuf {
    dir.join("library.json")
}

/// A name usable in a file name, for a store id that may hold anything.
pub fn file_safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// The cache path of a store game's cover in the artwork folder (which the
/// asset protocol may read), e.g. `store-epic-Fortnite.jpg`.
pub(super) fn cover_cache_path(
    artwork: &Path,
    store: StoreKind,
    entry: &StoreLibraryEntry,
) -> Option<PathBuf> {
    let url = entry.cover_url.as_ref()?;
    Some(artwork.join(format!(
        "store-{}-{}.{}",
        store.slug(),
        file_safe(&entry.app_name),
        image_extension(url)
    )))
}

pub(super) fn read_library(app: &AppHandle, store: StoreKind) -> Vec<StoreLibraryEntry> {
    store_dir(app, store)
        .ok()
        .and_then(|dir| fs::read(library_cache_path(&dir)).ok())
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}

/// A store game's title, or its id if the library doesn't know it.
pub(super) fn title_of(app: &AppHandle, store: StoreKind, app_name: String) -> String {
    read_library(app, store)
        .into_iter()
        .find(|entry| entry.app_name == app_name)
        .map_or(app_name, |entry| entry.title)
}

fn write_library(
    app: &AppHandle,
    store: StoreKind,
    entries: &[StoreLibraryEntry],
) -> Result<(), String> {
    let dir = store_dir(app, store)?;
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let raw = serde_json::to_vec_pretty(entries)
        .map_err(|e| format!("Could not serialize the game list: {e}"))?;
    let path = library_cache_path(&dir);
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, raw)
        .and_then(|()| fs::rename(&tmp, &path))
        .map_err(|e| format!("Could not save the game list: {e}"))
}

/// The library games installed from each store game, by store and id.
pub(super) fn installed_games(games: &[Game]) -> HashMap<(StoreKind, &str), &Game> {
    games
        .iter()
        .filter_map(|game| {
            let link = game.store.as_ref()?;
            Some(((link.store, link.app_name.as_str()), game))
        })
        .collect()
}

/// A store's games for the library: its cached list, joined with the games
/// installed from it.
pub fn store_games(
    store: StoreKind,
    entries: &[StoreLibraryEntry],
    games: &[Game],
    outdated: &BTreeSet<String>,
    artwork: Option<&Path>,
) -> Vec<StoreGame> {
    let installed = installed_games(games);
    entries
        .iter()
        .map(|entry| StoreGame {
            update_available: outdated.contains(&entry.app_name)
                && installed.contains_key(&(store, entry.app_name.as_str())),
            store,
            app_name: entry.app_name.clone(),
            title: entry.title.clone(),
            cover_path: artwork
                .and_then(|dir| cover_cache_path(dir, store, entry))
                .filter(|path| path.is_file())
                .map(|path| path.to_string_lossy().into_owned()),
            game_id: installed
                .get(&(store, entry.app_name.as_str()))
                .map(|game| game.id.to_string()),
        })
        .collect()
}

#[tauri::command(async)]
pub fn list_store_games(
    app: AppHandle,
    state: State<ConfigState>,
) -> Result<Vec<StoreGame>, AppError> {
    let games = state.locked().games.clone();
    let artwork = artwork_dir(&app).ok();
    Ok(StoreKind::ALL
        .iter()
        .flat_map(|&store| {
            store_games(
                store,
                &read_library(&app, store),
                &games,
                &maintain::outdated(&app, store),
                artwork.as_deref(),
            )
        })
        .collect())
}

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
    let entries = fetch_library(&app, store).await.inspect_err(|error| {
        // Nile keeps a login Amazon no longer accepts, which would go on
        // showing as connected.
        if matches!(error, AppError::StoreNotConnected { .. }) && store == StoreKind::Amazon {
            if let Ok(dir) = nile_config_dir(&app) {
                for file in amazon::login_files(&amazon::files_dir(&dir)) {
                    let _ = fs::remove_file(file);
                }
            }
        }
    })?;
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

/// The account's games as the store has them now.
async fn fetch_library(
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

/// Puts the store's cover in place as the game's own (see
/// `steamgriddb::Slot::Cover`), so the card keeps it after the install.
pub(super) fn adopt_cover(
    app: &AppHandle,
    store: StoreKind,
    entry: &StoreLibraryEntry,
    game: &mut Game,
) {
    let Ok(artwork) = artwork_dir(app) else {
        return;
    };
    let (Some(url), Some(cached)) = (&entry.cover_url, cover_cache_path(&artwork, store, entry))
    else {
        return;
    };
    if !cached.is_file() || remove_stale_asset_files(&artwork, game.id, "").is_err() {
        return;
    }
    let target = asset_cache_path(&artwork, game.id, "", image_extension(url));
    if fs::copy(&cached, &target).is_ok() {
        game.cover_url = Some(url.clone());
    }
}
