//! Which game on Steam a game of the library is, for when Laufzeit has the
//! wrong one: names aren't unique, and a wrong app id brings another game's
//! description, pictures, trailers, ProtonDB rating and protonfixes.
//!
//! The user picks the right one from the games Steam finds, told apart by
//! picture, developer and release. That's kept in `LibraryConfig::steam_apps`,
//! so it holds for a store's games before they're installed too.

use std::collections::BTreeMap;
use std::sync::Mutex;

use futures_util::stream::{self, StreamExt};
use serde::Serialize;
use serde_json::Value;
use tauri::AppHandle;

use crate::commands::compatibility::steam_app_id;
use crate::commands::game_info::{
    get_json, search_term, steam_language, store_url, texts, DETAILS_URL, SEARCH_URL,
};
use crate::commands::library::{game_key, LibraryConfig};
use crate::config::{edit_config, AppConfig};
use crate::error::AppError;
use crate::locale::Locale;
use crate::lock::LockExt;

/// Each one found is asked about, and Steam only answers so many requests.
const MAX_RESULTS: usize = 10;
const PARALLEL_REQUESTS: usize = 5;

/// A game on Steam, with what tells it from others of its name.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct SteamGame {
    pub app_id: u32,
    pub name: String,
    pub image: Option<String>,
    pub developers: Vec<String>,
    /// As Steam writes it, in the asked language.
    pub release_date: Option<String>,
}

/// The app id in a store page's address.
fn id_in_address(query: &str) -> Option<u32> {
    let (_, path) = query.split_once("store.steampowered.com/")?;
    // Where the store asks for one's age first.
    let path = path.strip_prefix("agecheck/").unwrap_or(path);
    let rest = path.strip_prefix("app/")?;
    let end = rest.find(|c: char| !c.is_ascii_digit());
    rest[..end.unwrap_or(rest.len())].parse().ok()
}

/// What to search the store for, one after the other until something is
/// found: the name as it is, then as `search_term` has it.
fn search_terms(query: &str) -> Vec<String> {
    let mut terms = vec![query.to_string(), search_term(query)];
    terms.dedup();
    terms.retain(|term| !term.is_empty());
    terms
}

/// The apps a store search found.
fn parse_search(answer: &Value) -> Vec<SteamGame> {
    answer["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["type"] == "app")
        .filter_map(|item| {
            Some(SteamGame {
                app_id: item["id"].as_u64()?.try_into().ok()?,
                name: item["name"].as_str()?.trim().to_string(),
                image: store_url(&item["tiny_image"]),
                developers: Vec::new(),
                release_date: None,
            })
        })
        .take(MAX_RESULTS)
        .collect()
}

/// What `appdetails` says about an app; `None` for one that is no game (a
/// soundtrack, an add-on, a demo) or not in the store.
fn parse_game(answer: &Value, app_id: u32) -> Option<SteamGame> {
    let app = &answer[app_id.to_string()];
    let data = &app["data"];
    if app["success"] != true || data["type"] != "game" {
        return None;
    }
    let released = data["release_date"]["date"].as_str().map(str::trim);
    Some(SteamGame {
        app_id,
        name: data["name"].as_str()?.trim().to_string(),
        image: store_url(&data["capsule_image"]).or_else(|| store_url(&data["header_image"])),
        developers: texts(&data["developers"], None),
        release_date: released.filter(|date| !date.is_empty()).map(String::from),
    })
}

/// What was looked up since the start, so searching again doesn't ask Steam
/// about the same games once more.
static LOOKED_UP: Mutex<BTreeMap<(u32, &str), Option<SteamGame>>> = Mutex::new(BTreeMap::new());

async fn look_up(app_id: u32, locale: Locale) -> Result<Option<SteamGame>, reqwest::Error> {
    let language = steam_language(locale);
    if let Some(known) = LOOKED_UP.locked().get(&(app_id, language)) {
        return Ok(known.clone());
    }
    let id = app_id.to_string();
    let query = [("appids", id.as_str()), ("l", language)];
    let game = parse_game(&get_json(DETAILS_URL, &query).await?, app_id);
    LOOKED_UP.locked().insert((app_id, language), game.clone());
    Ok(game)
}

fn unreachable(error: reqwest::Error) -> AppError {
    format!("Could not reach Steam: {error}").into()
}

/// The games on Steam of this name, Steam's best match first. An app id or
/// the address of a store page finds that game.
#[tauri::command]
pub async fn search_steam_games(query: String, locale: String) -> Result<Vec<SteamGame>, AppError> {
    let query = query.trim();
    let locale = Locale::from_code(&locale);
    if let Some(id) = id_in_address(query) {
        let found = look_up(id, locale).await.map_err(unreachable)?;
        return Ok(found.into_iter().collect());
    }
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let mut apps = Vec::new();
    for term in search_terms(query) {
        let search = [("term", term.as_str()), ("l", "english"), ("cc", "US")];
        let answer = get_json(SEARCH_URL, &search).await.map_err(unreachable)?;
        apps = parse_search(&answer);
        if !apps.is_empty() {
            break;
        }
    }
    let mut games: Vec<SteamGame> = stream::iter(apps)
        .map(|found| async move {
            // With no answer it's still one to pick, by its name and picture.
            look_up(found.app_id, locale).await.unwrap_or(Some(found))
        })
        .buffered(PARALLEL_REQUESTS)
        .filter_map(std::future::ready)
        .collect()
        .await;
    // Last, as a number can be a game's name as well ("2048").
    if let Ok(id) = query.parse() {
        if !games.iter().any(|game| game.app_id == id) {
            games.extend(look_up(id, locale).await.ok().flatten());
        }
    }
    Ok(games)
}

/// Notes which Steam app the game with this library key is; `None`: it isn't
/// on Steam. A UMU id made of another game's app id goes along, as it brings
/// that game's fixes; one that isn't from Steam stays, and none is added.
fn choose(config: &mut AppConfig, key: &str, app_id: Option<u32>) {
    config.library.steam_apps.insert(key.to_string(), app_id);
    for game in config.games.iter_mut().filter(|game| game_key(game) == key) {
        let current = game.umu_id.as_deref().and_then(steam_app_id);
        if current.is_some() && current != app_id {
            game.umu_id = app_id.map(|id| format!("umu-{id}"));
            game.umu_store = None;
        }
    }
}

#[tauri::command(async)]
pub fn set_steam_game(
    app: AppHandle,
    key: String,
    app_id: Option<u32>,
) -> Result<LibraryConfig, AppError> {
    edit_config(&app, |config| {
        choose(config, &key, app_id);
        Ok(config.library.clone())
    })
}

#[cfg(test)]
mod tests;
