//! The games of a store's account: the list kept from the last sync, its
//! covers, and which of them are installed.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use super::maintain;
use super::tools::store_dir;
use crate::commands::steamgriddb::{
    artwork_dir, asset_cache_path, image_extension, remove_stale_asset_files,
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

/// The titles of all store games, by library key.
pub(crate) fn store_titles(app: &AppHandle) -> HashMap<String, String> {
    let of_store = |store: StoreKind| {
        let entries = read_library(app, store).into_iter();
        entries.map(move |entry| (format!("{}:{}", store.slug(), entry.app_name), entry.title))
    };
    StoreKind::ALL.into_iter().flat_map(of_store).collect()
}

/// A store game's title, or its id if the library doesn't know it.
pub(super) fn title_of(app: &AppHandle, store: StoreKind, app_name: String) -> String {
    read_library(app, store)
        .into_iter()
        .find(|entry| entry.app_name == app_name)
        .map_or(app_name, |entry| entry.title)
}

pub(super) fn write_library(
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
