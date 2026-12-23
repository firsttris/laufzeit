//! What a game is about, for its page: description, pictures, developer,
//! genres and so on. Steam's store tells the most and is asked first; for a
//! game it doesn't have, the store it was bought from is: GOG by its public
//! address, Epic by the metadata Legendary keeps of the library. None of
//! this needs a key. What none of them has is looked for in IGDB and RAWG,
//! once the user entered a key there (`commands::game_sources`).
//!
//! The Steam app id comes from the game's UMU id where there is one.
//! What the user said it is there comes before both (`commands::steam_match`).
//! Otherwise the store is searched for the name, and only a game of exactly
//! that name counts, or of that name but for its edition: no description is
//! better than another game's.
//!
//! Answers are cached under the cache dir (`game-info/`), so a page opens
//! at once the next time and offline too.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};

use crate::commands::game_sources::{self, Keys};
use crate::commands::library::now_secs;
use crate::commands::steam_features::{parse_features, Features};
use crate::commands::steam_opinion::{opinion, Opinion, Reviews};
use crate::commands::stores::epic_metadata_file;
use crate::error::AppError;
use crate::locale::Locale;
use crate::models::StoreKind;

pub(super) const SEARCH_URL: &str = "https://store.steampowered.com/api/storesearch/";
pub(super) const DETAILS_URL: &str = "https://store.steampowered.com/api/appdetails";
const GOG_URL: &str = "https://api.gog.com/v2/games/";
const CACHE_MAX_AGE_SECS: u64 = 30 * 24 * 60 * 60;
/// Raised when `GameInfo` tells more: what was kept before is asked for again,
/// and still shown offline.
const CACHE_VERSION: u8 = 3;
/// A game no store told about is looked for again after a few days.
const MISSING_MAX_AGE_SECS: u64 = 3 * 24 * 60 * 60;
/// While IGDB or RAWG doesn't answer, the stores aren't asked again on every
/// visit either.
const UNANSWERED_MAX_AGE_SECS: u64 = 60 * 60;
/// The page shows what's there meanwhile; a slow answer isn't worth more.
pub(super) const TIMEOUT: Duration = Duration::from_secs(20);
pub(super) const MAX_SCREENSHOTS: usize = 12;
pub(super) const MAX_TRAILERS: usize = 4;

/// One picture of a game, small for the strip and large for the page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Screenshot {
    pub thumb: String,
    pub full: String,
}

/// A trailer on YouTube, which opens in the browser.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct VideoLink {
    pub name: String,
    pub thumb: String,
    pub url: String,
}

impl VideoLink {
    pub(super) fn youtube(name: Option<&str>, id: &str) -> Option<Self> {
        let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
        (!id.is_empty() && id.bytes().all(plain)).then(|| Self {
            name: name.unwrap_or("Trailer").into(),
            thumb: format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"),
            url: format!("https://www.youtube.com/watch?v={id}"),
        })
    }
}

/// One of a game's trailers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Trailer {
    pub name: String,
    pub thumb: String,
    /// Its DASH manifest, for AV1 video (see `commands::trailer`).
    pub manifest: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TextKind {
    Heading,
    Paragraph,
    Item,
    /// A picture or clip between the texts.
    Media,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Media {
    /// The picture, or what a clip shows until it plays.
    pub image: Option<String>,
    /// A short clip without sound.
    pub video: Option<String>,
    /// Its size, so the text around it doesn't move once it's there.
    pub size: Option<(u32, u32)>,
}

/// A piece of the long description, as plain text, or what's shown between.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct TextBlock {
    pub kind: TextKind,
    pub text: String,
    #[serde(default)]
    pub media: Option<Media>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct GameInfo {
    /// The store this is from, as it's called.
    pub source: String,
    /// The game's page there.
    pub page_url: Option<String>,
    pub summary: String,
    pub about: Vec<TextBlock>,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub genres: Vec<String>,
    /// As Steam writes it, in the page's language.
    pub release_date: Option<String>,
    pub metacritic: Option<u32>,
    /// The game's page on Metacritic.
    #[serde(default)]
    pub metacritic_url: Option<String>,
    /// What Steam's users think of it.
    #[serde(default)]
    pub reviews: Option<Reviews>,
    /// What Steam's users call it, the most used first; finer than `genres`.
    #[serde(default)]
    pub tags: Vec<String>,
    /// What it offers and needs, as far as Steam says.
    #[serde(default)]
    pub features: Option<Features>,
    /// Wide pictures for the top of the page, best first. The first one is
    /// missing for some games, so the page tries them in turn.
    pub heroes: Vec<String>,
    pub trailers: Vec<Trailer>,
    /// Trailers that only play elsewhere.
    #[serde(default)]
    pub videos: Vec<VideoLink>,
    pub screenshots: Vec<Screenshot>,
}

#[derive(Serialize, Deserialize)]
struct Cached {
    info: Option<GameInfo>,
    fetched_at: u64,
    /// `CACHE_VERSION` when it was kept.
    #[serde(default)]
    version: u8,
    /// Something was out of reach, so it's looked for again soon.
    #[serde(default)]
    partial: bool,
    /// The keys there were to ask with (`Keys::sources`).
    #[serde(default)]
    sources: Vec<String>,
    /// One of those didn't answer.
    #[serde(default)]
    unanswered: bool,
}

/// Which game to tell about.
struct Wanted {
    name: String,
    steam_app_id: Option<u32>,
    /// False once the user said that Steam doesn't have it.
    on_steam: bool,
    /// The store it's from and what it's called there.
    store: Option<(StoreKind, String)>,
}

/// Nothing to read or look at: another source may have more.
pub(super) fn is_thin(info: &GameInfo) -> bool {
    info.summary.is_empty() && info.about.is_empty() && info.screenshots.is_empty()
}

fn fresh(cached: &Cached, sources: &[String], now: u64) -> bool {
    let max_age = if cached.unanswered {
        UNANSWERED_MAX_AGE_SECS
    } else if cached.info.is_some() && !cached.partial {
        CACHE_MAX_AGE_SECS
    } else {
        MISSING_MAX_AGE_SECS
    };
    cached.version == CACHE_VERSION
        && (cached.sources == sources || cached.info.as_ref().is_some_and(|info| !is_thin(info)))
        && now.saturating_sub(cached.fetched_at) < max_age
}

fn cache_file(dir: &Path, game: &Wanted, locale: Locale) -> PathBuf {
    let store = game.store.as_ref();
    let store = store.map(|(kind, app)| format!("{kind:?}:{app}"));
    let wanted = format!(
        "{}|{:?}|{}{}",
        plain_name(&game.name),
        game.steam_app_id,
        store.unwrap_or_default(),
        if game.on_steam { "" } else { "|not on Steam" }
    );
    let game = hex::encode(&Sha256::digest(wanted.as_bytes())[..12]);
    dir.join(format!("{game}-{}.json", steam_language(locale)))
}

fn read_cache(path: &Path) -> Option<Cached> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn write_cache(path: &Path, cached: &Cached) {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_vec(cached) {
        let _ = fs::write(path, json);
    }
}

pub(super) fn steam_language(locale: Locale) -> &'static str {
    match locale {
        Locale::De => "german",
        Locale::En => "english",
    }
}

/// A name without case, signs and spaces: "NieR:Automata™" is
/// "nierautomata", however a store writes it.
pub(super) fn plain_name(name: &str) -> String {
    name.replace('&', " and ")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Endings a store adds to the same game's name.
const EDITIONS: [&str; 11] = [
    "gameoftheyearedition",
    "gotyedition",
    "goty",
    "definitiveedition",
    "enhancededition",
    "completeedition",
    "deluxeedition",
    "standardedition",
    "ultimateedition",
    "directorscut",
    "remastered",
];

pub(super) fn without_edition(plain: &str) -> &str {
    EDITIONS
        .iter()
        .find_map(|edition| plain.strip_suffix(edition))
        .filter(|rest| !rest.is_empty())
        .unwrap_or(plain)
}

/// What to search for: the store finds nothing for a name with signs or an
/// edition it doesn't write the same way.
pub(super) fn search_term(name: &str) -> String {
    let words: Vec<&str> = name
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|word| !word.is_empty())
        .collect();
    // The fewest words that still are the name without its edition.
    let plain = plain_name(&words.concat());
    let bare = without_edition(&plain);
    (1..=words.len())
        .map(|count| &words[..count])
        .find(|words| plain_name(&words.concat()) == bare)
        .unwrap_or(&words)
        .join(" ")
}

/// The app in a store search's answer that is this game: of the same name,
/// or else of the same name but for the edition.
fn matching_app(answer: &Value, name: &str) -> Option<u32> {
    let wanted = plain_name(name);
    if wanted.is_empty() {
        return None;
    }
    let apps: Vec<(u32, String)> = answer["items"]
        .as_array()?
        .iter()
        .filter(|item| item["type"] == "app")
        .filter_map(|item| {
            let id = item["id"].as_u64()?.try_into().ok()?;
            Some((id, plain_name(item["name"].as_str()?)))
        })
        .collect();
    apps.iter()
        .find(|(_, found)| *found == wanted)
        .or_else(|| {
            apps.iter()
                .find(|(_, found)| without_edition(found) == without_edition(&wanted))
        })
        .map(|(id, _)| *id)
}

/// Whether the app found for this name is the game itself, and not perhaps
/// a remake under its name: "Mafia: Definitive Edition" is another game than
/// "Mafia", and the only one of the two on Steam.
fn is_sure_match(answer: &Value, app_id: u32, name: &str) -> bool {
    let wanted = plain_name(name);
    answer["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["id"] == app_id)
        .filter_map(|item| item["name"].as_str())
        .map(plain_name)
        .any(|found| found == wanted || without_edition(&found) == found)
}

/// Steam tells the most, but where it only may have the game, the store the
/// game is from knows which one it is.
fn best(steam: Option<(GameInfo, bool)>, own: Option<GameInfo>) -> Option<GameInfo> {
    match steam {
        Some((info, true)) => Some(info),
        Some((info, false)) => own.or(Some(info)),
        None => own,
    }
}

/// The page tells pictures and trailers apart by their address, so each
/// counts once.
pub(super) fn only_once<T>(url: impl Fn(&T) -> &str) -> impl FnMut(&T) -> bool {
    let mut seen = HashSet::new();
    move |item| seen.insert(url(item).to_string())
}

/// Only pictures and videos from the stores' own servers: the window loads no others
/// (`csp` in tauri.conf.json).
pub(super) fn store_url(value: &Value) -> Option<String> {
    let url = reqwest::Url::parse(value.as_str()?).ok()?;
    let host = url.host_str()?;
    (url.scheme() == "https"
        && (host.ends_with(".steamstatic.com")
            || ["images.gog-statics.com", "media.rawg.io"].contains(&host)))
    .then(|| url.to_string())
}

pub(super) fn texts(value: &Value, field: Option<&str>) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| field.map_or(entry, |field| &entry[field]).as_str())
        .map(|text| decode_entities(text).trim().to_string())
        .filter(|text| !text.is_empty())
        .collect()
}

/// The game's page on Metacritic, without what Steam adds to count clicks.
pub(super) fn metacritic_url(value: &Value) -> Option<String> {
    let mut url = reqwest::Url::parse(value.as_str()?).ok()?;
    url.set_query(None);
    (url.scheme() == "https" && url.host_str() == Some("www.metacritic.com"))
        .then(|| url.to_string())
}

/// What `appdetails` says about an app; `None` for one that isn't in the
/// store (any more) or isn't a game.
fn parse_details(answer: &Value, app_id: u32) -> Option<GameInfo> {
    let app = &answer[app_id.to_string()];
    if app["success"] != true {
        return None;
    }
    let data = &app["data"];
    let screenshots: Vec<Screenshot> = data["screenshots"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|shot| {
            Some(Screenshot {
                thumb: store_url(&shot["path_thumbnail"])?,
                full: store_url(&shot["path_full"])?,
            })
        })
        .filter(only_once(|shot: &Screenshot| &shot.full))
        .take(MAX_SCREENSHOTS)
        .collect();
    let trailers = data["movies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|movie| {
            Some(Trailer {
                name: movie["name"].as_str().unwrap_or_default().trim().into(),
                thumb: store_url(&movie["thumbnail"])?,
                manifest: store_url(&movie["dash_av1"])?,
            })
        })
        .filter(only_once(|trailer: &Trailer| &trailer.manifest))
        .take(MAX_TRAILERS)
        .collect();
    let hero = format!(
        "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{app_id}/library_hero.jpg"
    );
    let heroes = std::iter::once(hero)
        .chain(screenshots.first().map(|shot| shot.full.clone()))
        .chain(store_url(&data["header_image"]))
        .collect();
    let summary = data["short_description"].as_str().unwrap_or_default();
    Some(GameInfo {
        source: "Steam".into(),
        page_url: Some(format!("https://store.steampowered.com/app/{app_id}")),
        summary: decode_entities(summary).trim().to_string(),
        about: blocks(data["about_the_game"].as_str().unwrap_or_default()),
        developers: texts(&data["developers"], None),
        publishers: texts(&data["publishers"], None),
        genres: texts(&data["genres"], Some("description")),
        release_date: data["release_date"]["date"]
            .as_str()
            .map(str::trim)
            .filter(|date| !date.is_empty())
            .map(String::from),
        metacritic: data["metacritic"]["score"]
            .as_u64()
            .and_then(|score| score.try_into().ok()),
        metacritic_url: metacritic_url(&data["metacritic"]["url"]),
        reviews: None,
        tags: Vec::new(),
        features: Some(parse_features(data)),
        heroes,
        trailers,
        videos: Vec::new(),
        screenshots,
    })
}

/// What GOG says about a game it sells or sold.
fn parse_gog(answer: &Value) -> Option<GameInfo> {
    let more = &answer["_embedded"];
    more["product"]["title"].as_str()?;
    let picture = |link: &Value, format: &str| {
        let url = link["href"].as_str()?.replace("{formatter}", format);
        store_url(&Value::String(url))
    };
    let screenshots: Vec<Screenshot> = more["screenshots"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|shot| {
            let link = &shot["_links"]["self"];
            Some(Screenshot {
                thumb: picture(link, "product_card_screenshot_748")?,
                full: picture(link, "1600")?,
            })
        })
        .filter(only_once(|shot: &Screenshot| &shot.full))
        .take(MAX_SCREENSHOTS)
        .collect();
    let links = &answer["_links"];
    let heroes = [&links["galaxyBackgroundImage"], &links["backgroundImage"]]
        .into_iter()
        .filter_map(|link| picture(link, ""))
        .chain(screenshots.first().map(|shot| shot.full.clone()))
        .collect();
    Some(GameInfo {
        source: "GOG".into(),
        page_url: links["store"]["href"]
            .as_str()
            .filter(|url| url.starts_with("https://www.gog.com/"))
            .map(String::from),
        summary: String::new(),
        about: text_blocks(answer["description"].as_str().unwrap_or_default()),
        developers: texts(&more["developers"], Some("name")),
        publishers: texts(&more["publishers"], Some("name")),
        genres: texts(&more["tags"], Some("name"))
            .into_iter()
            .take(4)
            .collect(),
        release_date: more["product"]["globalReleaseDate"]
            .as_str()
            .and_then(|date| date.get(..10))
            .map(String::from),
        metacritic: None,
        metacritic_url: None,
        reviews: None,
        tags: Vec::new(),
        features: None,
        heroes,
        trailers: Vec::new(),
        videos: Vec::new(),
        screenshots,
    })
}

/// What Legendary knows about an Epic game; many have only a few words.
fn parse_epic(file: &Value) -> Option<GameInfo> {
    let data = &file["metadata"];
    let title = data["title"].as_str().unwrap_or_default();
    // Some publishers put just the name, or nothing, as the description.
    let about: Vec<TextBlock> = ["longDescription", "description"]
        .iter()
        .filter_map(|field| data[*field].as_str())
        .map(text_blocks)
        .find(|blocks| {
            blocks
                .iter()
                .any(|block| plain_name(&block.text) != plain_name(title))
        })
        .unwrap_or_default();
    let developer = data["developer"].as_str().map(str::trim);
    let developers: Vec<String> = developer
        .filter(|name| !name.is_empty())
        .map(String::from)
        .into_iter()
        .collect();
    (!about.is_empty() || !developers.is_empty()).then(|| GameInfo {
        source: "Epic Games".into(),
        page_url: None,
        summary: String::new(),
        about,
        developers,
        publishers: Vec::new(),
        genres: Vec::new(),
        release_date: None,
        metacritic: None,
        metacritic_url: None,
        reviews: None,
        tags: Vec::new(),
        features: None,
        heroes: Vec::new(),
        trailers: Vec::new(),
        videos: Vec::new(),
        screenshots: Vec::new(),
    })
}

/// The characters HTML writes as `&…;`, as far as descriptions use them.
fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let decoded = rest.find(';').filter(|end| *end <= 10).and_then(|end| {
            let name = &rest[1..end];
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                "reg" => '®',
                "trade" => '™',
                "copy" => '©',
                "ndash" => '–',
                "mdash" => '—',
                "hellip" => '…',
                "bull" => '•',
                _ => {
                    let number = name.strip_prefix('#')?;
                    let code = match number.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => number.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((c, end + 1))
        });
        let (c, length) = decoded.unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[length..];
    }
    out.push_str(rest);
    out
}

/// The store's HTML as plain text in pieces. The window never gets to see
/// the HTML itself: it comes from whoever sells the game.
pub(super) fn text_blocks(html: &str) -> Vec<TextBlock> {
    let mut blocks = blocks(html);
    blocks.retain(|block| block.media.is_none());
    blocks
}

/// An attribute's value: `width=600` or `src="…"`.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let (_, value) = tag.split_once(&format!(" {name}="))?;
    let value = match value.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next(),
        None => value.split([' ', '/']).next(),
    };
    value.map(decode_entities)
}

/// What an `img` or `video` tag shows; a clip's `source` comes after it.
fn media(tag: &str, image: &str) -> Media {
    let url = |name| store_url(&Value::from(attribute(tag, name)?));
    let side = |name| attribute(tag, name)?.parse().ok().filter(|n| *n > 0);
    Media {
        image: url(image),
        video: None,
        size: side("width").zip(side("height")),
    }
}

/// Like `text_blocks`, with the pictures and clips from the store's own servers
/// where they stand.
fn blocks(html: &str) -> Vec<TextBlock> {
    let mut blocks = Vec::new();
    let mut kind = TextKind::Paragraph;
    // Steam writes some lists' items as paragraphs: they stay items.
    let mut in_item = false;
    let mut text = String::new();
    let end_block = |blocks: &mut Vec<TextBlock>, kind: TextKind, text: &mut String| {
        let decoded = decode_entities(text);
        let line = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
        text.clear();
        if !line.is_empty() {
            blocks.push(TextBlock {
                kind,
                text: line,
                media: None,
            });
        }
    };
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        let Some(length) = rest[start..].find('>') else {
            // A `<` that is no tag.
            text.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let tag = &rest[start + 1..start + length];
        rest = &rest[start + length + 1..];
        let closing = tag.starts_with('/');
        let name = tag
            .trim_start_matches('/')
            .split(|c: char| !c.is_ascii_alphanumeric())
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        in_item = match name.as_str() {
            "li" => !closing,
            "ul" | "ol" => false,
            _ => in_item,
        };
        let plain = if in_item {
            TextKind::Item
        } else {
            TextKind::Paragraph
        };
        let next = match name.as_str() {
            "h1" | "h2" | "h3" | "h4" => Some(TextKind::Heading),
            "li" => Some(TextKind::Item),
            "br" => Some(kind),
            "p" | "div" | "ul" | "ol" | "table" | "tr" | "video" | "img" => Some(plain),
            // Bold, italic, links and the like are just text.
            _ => None,
        };
        if let Some(next) = next {
            end_block(&mut blocks, kind, &mut text);
            kind = if closing { plain } else { next };
        }
        let shown = match name.as_str() {
            "img" => Some(media(tag, "src")),
            "video" if !closing => Some(media(tag, "poster")),
            _ => None,
        };
        if let Some(media) = shown {
            blocks.push(TextBlock {
                kind: TextKind::Media,
                text: String::new(),
                media: Some(media),
            });
        } else if name == "source" && tag.contains("video/webm") {
            // The other one is MP4, which the window can't play.
            if let Some(media) = blocks.last_mut().and_then(|block| block.media.as_mut()) {
                media.video = attribute(tag, "src").and_then(|url| store_url(&url.into()));
            }
        }
    }
    text.push_str(rest);
    end_block(&mut blocks, kind, &mut text);
    blocks.retain(|block| {
        let media = block.media.as_ref();
        media.is_none_or(|media| media.image.is_some() || media.video.is_some())
    });
    blocks
}

async fn get(url: &str, query: &[(&str, &str)]) -> Result<reqwest::Response, reqwest::Error> {
    let url = reqwest::Url::parse_with_params(url, query).expect("a fixed address");
    crate::http::client()
        .get(url)
        .timeout(TIMEOUT)
        .send()
        .await?
        .error_for_status()
}

pub(super) async fn get_json(url: &str, query: &[(&str, &str)]) -> Result<Value, reqwest::Error> {
    get(url, query).await?.json().await
}

pub(super) async fn get_text(url: &str, query: &[(&str, &str)]) -> Result<String, reqwest::Error> {
    get(url, query).await?.text().await
}

/// What Steam says, and whether it's surely this game (`is_sure_match`).
/// `Ok(None)`: Steam answered, and doesn't have the game.
/// With it, what its users think of it (see `opinion`).
async fn from_steam(
    game: &Wanted,
    locale: Locale,
) -> Result<Option<(GameInfo, bool, bool)>, reqwest::Error> {
    if !game.on_steam {
        return Ok(None);
    }
    let (app_id, sure) = match game.steam_app_id {
        Some(id) => (id, true),
        None => {
            // The English names, as the other stores have them.
            let term = search_term(&game.name);
            let query = [("term", term.as_str()), ("l", "english"), ("cc", "US")];
            let answer = get_json(SEARCH_URL, &query).await?;
            let Some(id) = matching_app(&answer, &game.name) else {
                return Ok(None);
            };
            (id, is_sure_match(&answer, id, &game.name))
        }
    };
    let id = app_id.to_string();
    let query = [("appids", id.as_str()), ("l", steam_language(locale))];
    let (details, opinion) =
        futures_util::join!(get_json(DETAILS_URL, &query), opinion(app_id, locale));
    let partial = opinion.is_err();
    let Opinion { reviews, tags } = opinion.unwrap_or_default();
    Ok(parse_details(&details?, app_id).map(|info| {
        let info = GameInfo {
            reviews,
            tags,
            ..info
        };
        (info, sure, partial)
    }))
}

async fn from_gog(id: &str, locale: Locale) -> Result<Option<GameInfo>, reqwest::Error> {
    // Its ids are numbers; nothing else belongs in the address.
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(None);
    }
    let language = match locale {
        Locale::De => "de-DE",
        Locale::En => "en-US",
    };
    match get_json(&format!("{GOG_URL}{id}"), &[("locale", language)]).await {
        Ok(answer) => Ok(parse_gog(&answer)),
        Err(e) if e.status() == Some(reqwest::StatusCode::NOT_FOUND) => Ok(None),
        Err(e) => Err(e),
    }
}

/// A game's description and pictures, or `None` if nobody has it or can
/// be reached: its page then goes without.
#[tauri::command]
pub async fn get_game_info(
    app: AppHandle,
    name: String,
    steam_app_id: Option<u32>,
    on_steam: bool,
    store: Option<StoreKind>,
    app_name: Option<String>,
    locale: String,
) -> Result<Option<GameInfo>, AppError> {
    let locale = Locale::from_code(&locale);
    let game = Wanted {
        name,
        steam_app_id,
        on_steam,
        store: store.zip(app_name),
    };
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| format!("Could not resolve cache directory: {e}"))?
        .join("game-info");
    let path = cache_file(&dir, &game, locale);
    let cached = read_cache(&path);
    let keys = Keys::read(&app.state());
    let sources = keys.sources();
    let now = now_secs();
    if let Some(cached) = cached
        .as_ref()
        .filter(|cached| fresh(cached, &sources, now))
    {
        return Ok(cached.info.clone());
    }

    let steam = from_steam(&game, locale).await;
    // Only an answer from every store asked is worth keeping: with Steam
    // out of reach, the next look should try it again.
    let mut answered = steam.is_ok();
    let steam = steam.ok().flatten();
    let mut partial = matches!(steam, Some((_, _, true)));
    let steam = steam.map(|(info, sure, _)| (info, sure));
    let own = match &game.store {
        _ if matches!(steam, Some((_, true))) => None,
        Some((StoreKind::Gog, id)) => {
            let gog = from_gog(id, locale).await;
            answered &= gog.is_ok();
            gog.ok().flatten()
        }
        Some((StoreKind::Epic, id)) => epic_metadata_file(&app, id)
            .and_then(|file| serde_json::from_slice(&fs::read(file).ok()?).ok())
            .and_then(|file: Value| parse_epic(&file)),
        _ => None,
    };
    let mut info = best(steam, own);
    let mut unanswered = false;
    // With a store out of reach, it may well be the one that has it.
    if answered && info.as_ref().is_none_or(is_thin) {
        let (found, failed) = game_sources::look_up(&keys, &game.name, game.on_steam).await;
        // Steam may have it soon, and tells more.
        partial |= found.is_some();
        info = game_sources::fuller(info, found);
        if failed && info.as_ref().is_none_or(is_thin) {
            unanswered = true;
            // An old description is as good as a new one.
            info = game_sources::fuller(info, cached.as_ref().and_then(|old| old.info.clone()));
        }
    }
    if answered {
        let cached = Cached {
            info,
            fetched_at: now,
            version: CACHE_VERSION,
            partial,
            sources,
            unanswered,
        };
        write_cache(&path, &cached);
        return Ok(cached.info);
    }
    Ok(cached.and_then(|cached| cached.info).or(info))
}

#[cfg(test)]
mod tests;
