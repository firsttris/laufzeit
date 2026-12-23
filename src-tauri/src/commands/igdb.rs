//! IGDB, Twitch's game database (https://api-docs.igdb.com). Asked for games
//! Steam doesn't have; see `commands::game_sources`. One request tells all
//! about a game, with a token that a client id and secret give for 60 days.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::commands::backup::civil;
use crate::commands::game_info::{
    only_once, search_term, text_blocks, texts, GameInfo, Screenshot, VideoLink, MAX_SCREENSHOTS,
    MAX_TRAILERS, TIMEOUT,
};
use crate::commands::game_sources::{pick, Found, SourceError};
use crate::commands::steam_features::{Features, PlayMode};
use crate::lock::LockExt;

const TOKEN_URL: &str = "https://id.twitch.tv/oauth2/token";
const GAMES_URL: &str = "https://api.igdb.com/v4/games";
const FIELDS: &str = "name,url,summary,storyline,hypes,total_rating_count,first_release_date,\
    alternative_names.name,release_dates.date,release_dates.human,genres.name,game_modes.slug,\
    involved_companies.developer,involved_companies.publisher,involved_companies.company.name,\
    artworks.image_id,screenshots.image_id,videos.name,videos.video_id,websites.url";

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Key {
    pub client_id: String,
    pub secret: String,
}

struct Token {
    key: Key,
    value: String,
    until: Instant,
}

/// Kept until it runs out: Twitch allows only 25 at a time.
static TOKEN: Mutex<Option<Token>> = Mutex::new(None);

async fn new_token(url: &str, key: &Key) -> Result<String, SourceError> {
    // In the body, as addresses end up in logs.
    let form = [
        ("client_id", key.client_id.as_str()),
        ("client_secret", key.secret.as_str()),
        ("grant_type", "client_credentials"),
    ];
    let request = crate::http::client().post(url).timeout(TIMEOUT);
    let form = reqwest::Url::parse_with_params(url, &form).map_err(|_| SourceError::Unreachable)?;
    let response = request
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form.query().unwrap_or_default().to_string())
        .send()
        .await?;
    // An unknown client id is a 400 here, a wrong secret a 403.
    if response.status() == reqwest::StatusCode::BAD_REQUEST {
        return Err(SourceError::KeyRefused);
    }
    let answer: Value = response.error_for_status()?.json().await?;
    let value = answer["access_token"]
        .as_str()
        .ok_or(SourceError::Unreachable)?;
    let seconds = answer["expires_in"].as_u64().unwrap_or(0);
    *TOKEN.locked() = Some(Token {
        key: key.clone(),
        value: value.into(),
        until: Instant::now() + Duration::from_secs(seconds.saturating_sub(60)),
    });
    Ok(value.into())
}

pub(super) async fn check(key: &Key) -> Result<(), SourceError> {
    new_token(TOKEN_URL, key).await.map(|_| ())
}

async fn ask(urls: (&str, &str), key: &Key, query: &str) -> Result<Value, SourceError> {
    let (token_url, games_url) = urls;
    let send = |token: String| async move {
        let request = crate::http::client().post(games_url).timeout(TIMEOUT);
        let request = request.header("Client-ID", &key.client_id);
        let request = request.bearer_auth(token).body(query.to_string());
        let answer = request.send().await?.error_for_status()?.json().await?;
        Ok::<Value, SourceError>(answer)
    };
    let kept = TOKEN
        .locked()
        .as_ref()
        .filter(|token| token.key == *key && token.until > Instant::now())
        .map(|token| token.value.clone());
    if let Some(token) = kept {
        // It can be taken back before its time.
        match send(token).await {
            Err(SourceError::KeyRefused) => {}
            answer => return answer,
        }
    }
    send(new_token(token_url, key).await?).await
}

fn items<'a>(value: &'a Value, field: &str) -> impl Iterator<Item = &'a Value> {
    value[field].as_array().into_iter().flatten()
}

fn image(value: &Value, size: &str) -> Option<String> {
    let id = value["image_id"].as_str()?;
    let plain = !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    plain.then(|| format!("https://images.igdb.com/igdb/image/upload/t_{size}/{id}.jpg"))
}

/// The day as `2026-11-19`, or what's known of it: "Q4 2026".
fn release_date(game: &Value) -> Option<String> {
    let first = game["first_release_date"].as_u64()?;
    let human = items(game, "release_dates")
        .find(|date| date["date"].as_u64() == Some(first))
        .and_then(|date| date["human"].as_str());
    match human {
        // Only a whole date has a comma: "Nov 19, 2026".
        Some(human) if !human.contains(',') => Some(human.into()),
        _ => {
            let (year, month, day, ..) = civil(first);
            Some(format!("{year:04}-{month:02}-{day:02}"))
        }
    }
}

fn parse_game(game: &Value) -> Option<GameInfo> {
    let companies = |role: &str| -> Vec<String> {
        items(game, "involved_companies")
            .filter(|company| company[role] == true)
            .filter_map(|company| company["company"]["name"].as_str())
            .map(String::from)
            .collect()
    };
    let has_mode = |slugs: &[&str]| {
        items(game, "game_modes").any(|mode| slugs.iter().any(|slug| mode["slug"] == *slug))
    };
    let modes = [
        (PlayMode::Single, &["single-player"][..]),
        (
            PlayMode::Multi,
            &[
                "multiplayer",
                "massively-multiplayer-online-mmo",
                "battle-royale",
            ][..],
        ),
        (PlayMode::Coop, &["co-operative"][..]),
        (PlayMode::Local, &["split-screen"][..]),
    ];
    let screenshots: Vec<Screenshot> = items(game, "screenshots")
        .filter_map(|shot| {
            Some(Screenshot {
                thumb: image(shot, "screenshot_med")?,
                full: image(shot, "1080p")?,
            })
        })
        .filter(only_once(|shot: &Screenshot| &shot.full))
        .take(MAX_SCREENSHOTS)
        .collect();
    Some(GameInfo {
        source: "IGDB".into(),
        page_url: game["url"]
            .as_str()
            .filter(|url| url.starts_with("https://www.igdb.com/"))
            .map(String::from),
        summary: game["summary"].as_str().unwrap_or_default().trim().into(),
        about: game["storyline"]
            .as_str()
            .into_iter()
            .flat_map(str::lines)
            .flat_map(text_blocks)
            .collect(),
        developers: companies("developer"),
        publishers: companies("publisher"),
        genres: texts(&game["genres"], Some("name")),
        release_date: release_date(game),
        features: Some(Features {
            modes: modes
                .iter()
                .filter(|(_, slugs)| has_mode(slugs))
                .map(|(mode, _)| *mode)
                .collect(),
            ..Features::default()
        }),
        heroes: items(game, "artworks")
            .filter_map(|art| image(art, "1080p"))
            .take(3)
            .chain(screenshots.first().map(|shot| shot.full.clone()))
            .collect(),
        videos: items(game, "videos")
            .filter_map(|video| {
                VideoLink::youtube(video["name"].as_str(), video["video_id"].as_str()?)
            })
            .filter(only_once(|video: &VideoLink| &video.url))
            .take(MAX_TRAILERS)
            .collect(),
        screenshots,
        ..GameInfo::default()
    })
}

fn choose<'a>(answer: &'a Value, name: &str, on_steam: bool) -> Option<&'a Value> {
    let found: Vec<Found> = answer
        .as_array()?
        .iter()
        .filter_map(|game| {
            let count = |field: &str| game[field].as_u64().unwrap_or(0);
            Some(Found {
                game,
                name: game["name"].as_str()?,
                other_names: items(game, "alternative_names")
                    .filter_map(|name| name["name"].as_str())
                    .collect(),
                known: count("hypes") + count("total_rating_count"),
                on_steam: items(game, "websites").any(|site| {
                    let url = site["url"].as_str().unwrap_or_default();
                    url.contains("store.steampowered.com/app/")
                }),
            })
        })
        .collect();
    pick(&found, name, on_steam)
}

pub(super) async fn find(
    key: &Key,
    name: &str,
    on_steam: bool,
) -> Result<Option<GameInfo>, SourceError> {
    // Letters, digits, spaces and `'` only, so nothing ends the quotes early.
    let term = search_term(name);
    if term.is_empty() {
        return Ok(None);
    }
    let query =
        format!("search \"{term}\"; fields {FIELDS}; where version_parent = null; limit 20;");
    let answer = ask((TOKEN_URL, GAMES_URL), key, &query).await?;
    Ok(choose(&answer, name, on_steam).and_then(parse_game))
}

#[cfg(test)]
mod tests;
