//! What AreWeAntiCheatYet knows about the games with an anti-cheat: whether
//! it lets them run on Linux. The whole list is one file, kept for a week as
//! `anticheat.json` under the cache dir.

use std::fs;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::commands::library::now_secs;

const LIST_URL: &str =
    "https://raw.githubusercontent.com/AreWeAntiCheatYet/AreWeAntiCheatYet/master/games.json";
const MAX_AGE_SECS: u64 = 7 * 24 * 60 * 60;

static CACHE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Whether a game's anti-cheat lets it run on Linux; the list writes them
/// with a capital.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AntiCheatStatus {
    /// By its makers' own word.
    #[serde(alias = "Supported")]
    Supported,
    /// It does, but nobody promises that it stays so.
    #[serde(alias = "Running")]
    Running,
    #[serde(alias = "Planned")]
    Planned,
    #[serde(alias = "Broken")]
    Broken,
    /// Its makers said they won't.
    #[serde(alias = "Denied")]
    Denied,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct AntiCheat {
    pub status: AntiCheatStatus,
    /// The anti-cheats' names, e.g. `Easy Anti-Cheat`.
    pub names: Vec<String>,
    /// Its page there.
    pub url: String,
}

/// A game as the list has it. Read leniently: an entry that's written in
/// another way is skipped rather than the list lost.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    name: String,
    slug: String,
    status: AntiCheatStatus,
    #[serde(default)]
    anticheats: Vec<String>,
    #[serde(default)]
    store_ids: StoreIds,
}

#[derive(Debug, Default, Deserialize)]
struct StoreIds {
    steam: Option<String>,
}

#[derive(Default)]
pub(super) struct AntiCheats(Vec<Listed>);

impl AntiCheats {
    fn parse(json: &[u8]) -> Option<Self> {
        let games: Vec<serde_json::Value> = serde_json::from_slice(json).ok()?;
        let games = games
            .into_iter()
            .filter_map(|game| serde_json::from_value(game).ok());
        Some(Self(games.collect()))
    }

    /// The list as it was last fetched, however old.
    pub(super) fn cached(path: &Path) -> Self {
        let raw = fs::read(path).ok();
        raw.and_then(|raw| Self::parse(&raw)).unwrap_or_default()
    }

    /// The list, fetched when it's due. Offline, the last one stays.
    pub(super) async fn current(path: &Path) -> Self {
        let _cache = CACHE.lock().await;
        if !is_fresh(path) {
            if let Some(json) = fetch(LIST_URL).await {
                if Self::parse(&json).is_some_and(|list| !list.0.is_empty()) {
                    if let Some(dir) = path.parent() {
                        let _ = fs::create_dir_all(dir);
                    }
                    let _ = fs::write(path, json);
                }
            }
        }
        Self::cached(path)
    }

    /// By its Steam app, or by its name for one that isn't on Steam or not
    /// known to be.
    pub(super) fn of(&self, steam_app_id: Option<u32>, title: &str) -> Option<AntiCheat> {
        let app_id = steam_app_id.map(|id| id.to_string());
        let title = plain(title);
        // A game that was renamed is there under both names.
        let by_app = || {
            let app_id = app_id.as_ref()?;
            let of_app = |g: &&Listed| g.store_ids.steam.as_ref() == Some(app_id);
            let mut games = self.0.iter().filter(of_app);
            let named = games.clone().find(|game| plain(&game.name) == title);
            named.or_else(|| games.next())
        };
        let by_name = || {
            self.0.iter().find(|game| {
                let other_app = app_id.is_some() && game.store_ids.steam.is_some();
                !other_app && !title.is_empty() && plain(&game.name) == title
            })
        };
        let game = by_app().or_else(by_name)?;
        Some(AntiCheat {
            status: game.status,
            names: game.anticheats.clone(),
            url: format!("https://areweanticheatyet.com/game/{}", game.slug),
        })
    }
}

/// A title without what stores write differently: case, `™`, `:`, spaces.
fn plain(title: &str) -> String {
    let letters = title.chars().filter(|c| c.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

fn is_fresh(path: &Path) -> bool {
    let modified = fs::metadata(path).and_then(|metadata| metadata.modified());
    let modified = modified.ok().and_then(|time| {
        let since = time.duration_since(std::time::UNIX_EPOCH).ok()?;
        Some(since.as_secs())
    });
    modified.is_some_and(|modified| now_secs().saturating_sub(modified) < MAX_AGE_SECS)
}

async fn fetch(url: &str) -> Option<Vec<u8>> {
    let request = crate::http::client().get(url);
    let response = request.timeout(Duration::from_secs(60)).send().await.ok()?;
    let response = response.error_for_status().ok()?;
    Some(response.bytes().await.ok()?.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> AntiCheats {
        AntiCheats::parse(
            r#"[
            {"name": "Battlefield™ 2042", "slug": "battlefield-2042", "status": "Denied",
             "anticheats": ["EA anticheat"], "storeIds": {"steam": "1517290", "epic": {"slug": "x"}}},
            {"name": "Riftline", "slug": "riftline", "status": "Running", "anticheats": [], "storeIds": {}},
            {"name": "Odd", "slug": "odd", "status": "Something new"}
        ]"#
            .as_bytes(),
        )
        .unwrap()
    }

    #[test]
    fn finds_a_game_by_its_steam_app_or_its_name() {
        let status = |app, title: &str| list().of(app, title).map(|found| found.status);
        assert_eq!(status(Some(1517290), "BF"), Some(AntiCheatStatus::Denied));
        assert_eq!(
            status(None, "Battlefield 2042"),
            Some(AntiCheatStatus::Denied)
        );
        assert_eq!(status(Some(5), "Riftline"), Some(AntiCheatStatus::Running));
        assert_eq!(status(None, "Quake"), None);
        assert_eq!(status(None, "™"), None);
        let found = list().of(None, "RIFTLINE").unwrap();
        assert_eq!(found.url, "https://areweanticheatyet.com/game/riftline");
    }

    /// As with Squad 44, once Post Scriptum, which the list has both.
    #[test]
    fn of_two_with_the_same_steam_app_the_name_decides() {
        let list = AntiCheats::parse(
            br#"[
            {"name": "Post Scriptum", "slug": "post-scriptum", "status": "Denied", "storeIds": {"steam": "736220"}},
            {"name": "Squad 44", "slug": "squad-44", "status": "Running", "storeIds": {"steam": "736220"}}
        ]"#,
        )
        .unwrap();
        let status = |title| list.of(Some(736220), title).map(|found| found.status);
        assert_eq!(status("Squad 44"), Some(AntiCheatStatus::Running));
        assert_eq!(status("Post Scriptum"), Some(AntiCheatStatus::Denied));
        assert!(status("My shooter").is_some());
    }

    #[test]
    fn another_steam_game_of_the_same_name_is_another_game() {
        assert_eq!(list().of(Some(7), "Battlefield 2042"), None);
    }
}
