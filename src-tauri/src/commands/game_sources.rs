//! Where a game's page gets its description and pictures when neither Steam
//! nor the game's own store has them: IGDB, then RAWG. Each needs a free key
//! of the user's own, so they're asked only once one is entered, and never
//! about a game that Steam knows.

use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, State};

use crate::commands::game_info::{is_thin, plain_name, without_edition, GameInfo};
use crate::commands::{igdb, rawg};
use crate::config::{edit_config, ConfigState};
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::GameSourcesConfig;

/// Why a source gave no answer.
#[derive(Debug, PartialEq)]
pub(super) enum SourceError {
    /// It doesn't know the key.
    KeyRefused,
    Unreachable,
}

impl From<reqwest::Error> for SourceError {
    /// The error itself is dropped: it can hold the address, and that the key.
    fn from(e: reqwest::Error) -> Self {
        use reqwest::StatusCode;
        match e.status() {
            Some(StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) => Self::KeyRefused,
            _ => Self::Unreachable,
        }
    }
}

/// A game a source found for a name.
pub(super) struct Found<'a> {
    pub game: &'a Value,
    pub name: &'a str,
    pub other_names: Vec<&'a str>,
    /// How many people care about it there: tells namesakes apart.
    pub known: u64,
    pub on_steam: bool,
}

/// "VI" and "6" are the same to who types a name.
fn arabic(word: &str) -> String {
    const ROMAN: [&str; 19] = [
        "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii", "xiii", "xiv", "xv",
        "xvi", "xvii", "xviii", "xix", "xx",
    ];
    let word = word.to_lowercase();
    match ROMAN.iter().position(|roman| *roman == word) {
        Some(i) => (i + 2).to_string(),
        None => word,
    }
}

fn comparable(name: &str) -> String {
    let words: Vec<String> = name
        .replace('&', " and ")
        .split(|c: char| !c.is_alphanumeric())
        .map(arabic)
        .collect();
    plain_name(&words.concat())
}

/// The game of this name, or of this name but for its edition; no other is
/// better than none. `on_steam` is false once the user said Steam's game of
/// that name is another one, so it's not that one here either.
pub(super) fn pick<'a>(found: &[Found<'a>], name: &str, on_steam: bool) -> Option<&'a Value> {
    let wanted = comparable(name);
    if wanted.is_empty() {
        return None;
    }
    let best = |matches: &dyn Fn(&Found) -> bool| {
        let games = found.iter().rev();
        games
            .filter(|game| (on_steam || !game.on_steam) && matches(game))
            .max_by_key(|game| game.known)
            .map(|game| game.game)
    };
    // Mega Man X isn't Mega Man 10, where both are there.
    best(&|game| plain_name(game.name) == plain_name(name))
        .or_else(|| best(&|game| comparable(game.name) == wanted))
        .or_else(|| {
            best(&|game| {
                let mut names = game.other_names.iter();
                names.any(|name| comparable(name) == wanted)
            })
        })
        .or_else(|| {
            best(&|game| without_edition(&comparable(game.name)) == without_edition(&wanted))
        })
}

/// The entered keys, without what's empty or only half there.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Keys {
    igdb: Option<igdb::Key>,
    rawg: Option<String>,
}

fn entered(value: &Option<String>) -> Option<String> {
    let value = value.as_deref()?.trim();
    (!value.is_empty()).then(|| value.to_string())
}

impl Keys {
    fn of(config: &GameSourcesConfig) -> Self {
        let id = entered(&config.igdb_client_id);
        Self {
            igdb: id
                .zip(entered(&config.igdb_client_secret))
                .map(|(client_id, secret)| igdb::Key { client_id, secret }),
            rawg: entered(&config.rawg_api_key),
        }
    }

    pub fn read(state: &State<ConfigState>) -> Self {
        Self::of(&state.locked().game_sources)
    }

    /// Which sources there are to ask, and a mark of each key: with another
    /// one, what was missing is looked for again.
    pub fn sources(&self) -> Vec<String> {
        let igdb = self.igdb.as_ref();
        let igdb = igdb.map(|key| ("igdb", format!("{}:{}", key.client_id, key.secret)));
        let rawg = self.rawg.clone().map(|key| ("rawg", key));
        igdb.into_iter()
            .chain(rawg)
            .map(|(source, key)| {
                let mark = hex::encode(&Sha256::digest(key)[..4]);
                format!("{source}:{mark}")
            })
            .collect()
    }
}

/// The first of two answers, unless only the other one has something to show:
/// the databases hold games with nothing but a name.
pub(super) fn fuller(first: Option<GameInfo>, second: Option<GameInfo>) -> Option<GameInfo> {
    let told = |info: &Option<GameInfo>| info.as_ref().is_some_and(|info| !is_thin(info));
    if told(&second) && !told(&first) {
        return second;
    }
    first.or(second)
}

/// What the sources tell about a game, and whether one of them didn't answer.
pub(super) async fn look_up(keys: &Keys, name: &str, on_steam: bool) -> (Option<GameInfo>, bool) {
    let mut failed = false;
    let mut found = None;
    if let Some(key) = &keys.igdb {
        match igdb::find(key, name, on_steam).await {
            Ok(info) => found = info,
            Err(_) => failed = true,
        }
    }
    if let Some(key) = keys
        .rawg
        .as_ref()
        .filter(|_| found.as_ref().is_none_or(is_thin))
    {
        match rawg::find(key, name, on_steam).await {
            Ok(info) => found = fuller(found, info),
            Err(_) => failed = true,
        }
    }
    (found, failed)
}

#[tauri::command]
pub fn get_game_sources_config(state: State<ConfigState>) -> GameSourcesConfig {
    state.locked().game_sources.clone()
}

/// Saves the keys. A new one is tried first, as a wrong one would show
/// nowhere else; one that can't be tried now is saved all the same.
#[tauri::command]
pub async fn save_game_sources_config(
    app: AppHandle,
    state: State<'_, ConfigState>,
    config: GameSourcesConfig,
) -> Result<GameSourcesConfig, AppError> {
    let before = Keys::read(&state);
    let keys = Keys::of(&config);
    let refused = |source: &str| AppError::SourceKeyRefused {
        source_name: source.into(),
    };
    if let Some(key) = keys.igdb.as_ref().filter(|_| keys.igdb != before.igdb) {
        if igdb::check(key).await == Err(SourceError::KeyRefused) {
            return Err(refused("IGDB"));
        }
    }
    if let Some(key) = keys.rawg.as_ref().filter(|_| keys.rawg != before.rawg) {
        if rawg::check(key).await == Err(SourceError::KeyRefused) {
            return Err(refused("RAWG"));
        }
    }
    edit_config(&app, |app_config| {
        app_config.game_sources = GameSourcesConfig {
            igdb_client_id: entered(&config.igdb_client_id),
            igdb_client_secret: entered(&config.igdb_client_secret),
            rawg_api_key: entered(&config.rawg_api_key),
        };
        Ok(app_config.game_sources.clone())
    })
}

#[cfg(test)]
mod tests;
