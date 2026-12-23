//! RAWG, a free game database (https://api.rawg.io/docs). Asked for games
//! neither Steam nor IGDB has; see `commands::game_sources`. Its terms want
//! a link to it wherever its data is shown, which is the page's `page_url`.

use serde_json::Value;

use crate::commands::game_info::{
    get_json, metacritic_url, only_once, search_term, store_url, text_blocks, texts, GameInfo,
    Screenshot, MAX_SCREENSHOTS,
};
use crate::commands::game_sources::{pick, Found, SourceError};
use crate::commands::steam_features::{ControllerSupport, Features, PlayMode};

const GAMES_URL: &str = "https://api.rawg.io/api/games";

pub(super) async fn check(key: &str) -> Result<(), SourceError> {
    get_json(GAMES_URL, &[("key", key), ("page_size", "1")]).await?;
    Ok(())
}

fn items<'a>(value: &'a Value, field: &str) -> impl Iterator<Item = &'a Value> {
    value[field].as_array().into_iter().flatten()
}

fn choose(answer: &Value, name: &str, on_steam: bool) -> Option<u64> {
    let found: Vec<Found> = items(answer, "results")
        .filter_map(|game| {
            Some(Found {
                game,
                name: game["name"].as_str()?,
                other_names: Vec::new(),
                known: game["added"].as_u64().unwrap_or(0),
                on_steam: items(game, "stores").any(|store| store["store"]["slug"] == "steam"),
            })
        })
        .collect();
    pick(&found, name, on_steam)?["id"].as_u64()
}

fn parse_game(game: &Value, shots: &Value) -> Option<GameInfo> {
    game["name"].as_str()?;
    let tagged = |slug: &str| items(game, "tags").any(|tag| tag["slug"] == slug);
    let modes = [
        (PlayMode::Single, "singleplayer"),
        (PlayMode::Multi, "multiplayer"),
        (PlayMode::Coop, "co-op"),
        (PlayMode::Local, "split-screen"),
    ];
    let screenshots: Vec<Screenshot> = items(shots, "results")
        .filter_map(|shot| store_url(&shot["image"]))
        .map(|full| Screenshot {
            thumb: full.clone(),
            full,
        })
        .filter(only_once(|shot: &Screenshot| &shot.full))
        .take(MAX_SCREENSHOTS)
        .collect();
    let mut about = text_blocks(game["description"].as_str().unwrap_or_default());
    // Some have the same text once more in Spanish.
    if let Some(end) = about.iter().position(|block| block.text == "Español") {
        about.truncate(end);
    }
    let critics = game["metacritic_url"].as_str().unwrap_or_default();
    Some(GameInfo {
        source: "RAWG".into(),
        page_url: game["slug"]
            .as_str()
            .map(|slug| format!("https://rawg.io/games/{slug}")),
        about,
        developers: texts(&game["developers"], Some("name")),
        publishers: texts(&game["publishers"], Some("name")),
        genres: texts(&game["genres"], Some("name")),
        release_date: game["released"].as_str().map(String::from),
        metacritic: game["metacritic"]
            .as_u64()
            .and_then(|score| score.try_into().ok()),
        metacritic_url: metacritic_url(&critics.replacen("http://", "https://", 1).into()),
        features: Some(Features {
            controller: if tagged("full-controller-support") {
                Some(ControllerSupport::Full)
            } else {
                tagged("partial-controller-support").then_some(ControllerSupport::Partial)
            },
            modes: modes
                .iter()
                .filter(|(_, slug)| tagged(slug))
                .map(|(mode, _)| *mode)
                .collect(),
            ..Features::default()
        }),
        heroes: ["background_image", "background_image_additional"]
            .iter()
            .filter_map(|field| store_url(&game[*field]))
            .collect(),
        screenshots,
        ..GameInfo::default()
    })
}

pub(super) async fn find(
    key: &str,
    name: &str,
    on_steam: bool,
) -> Result<Option<GameInfo>, SourceError> {
    let term = search_term(name);
    if term.is_empty() {
        return Ok(None);
    }
    let query = [("key", key), ("search", &term), ("page_size", "20")];
    let answer = get_json(GAMES_URL, &query).await?;
    let Some(id) = choose(&answer, name, on_steam) else {
        return Ok(None);
    };
    let (game, shots) = (
        format!("{GAMES_URL}/{id}"),
        format!("{GAMES_URL}/{id}/screenshots"),
    );
    let key = [("key", key)];
    let (game, shots) = futures_util::join!(get_json(&game, &key), get_json(&shots, &key));
    // The pictures are worth less than the rest.
    Ok(parse_game(&game?, &shots.unwrap_or_default()))
}

#[cfg(test)]
mod tests;
