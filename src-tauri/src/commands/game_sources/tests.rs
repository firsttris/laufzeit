use super::*;
use serde_json::json;

fn found(game: &Value) -> Found<'_> {
    Found {
        game,
        name: game["name"].as_str().unwrap(),
        other_names: game["other"].as_str().into_iter().collect(),
        known: game["known"].as_u64().unwrap_or(0),
        on_steam: game["steam"] == true,
    }
}

fn picked(games: &Value, name: &str, on_steam: bool) -> Option<u64> {
    let found: Vec<Found> = games.as_array().unwrap().iter().map(found).collect();
    pick(&found, name, on_steam).map(|game| game["id"].as_u64().unwrap())
}

#[test]
fn only_a_game_of_the_same_name_is_picked() {
    let games = json!([
        { "id": 1, "name": "Grand Theft Auto V", "known": 900 },
        { "id": 2, "name": "Grand Theft Auto VI", "other": "GTA 6" },
        { "id": 3, "name": "Grand Theft Auto VI: Fan Trailer" },
    ]);
    for name in [
        "Grand Theft Auto VI",
        "grand theft auto 6",
        "GTA VI",
        "gta 6",
    ] {
        assert_eq!(picked(&games, name, true), Some(2), "{name}");
    }
    for name in ["Grand Theft Auto", "Grand Theft Auto IV", "GTA", "", "!"] {
        assert_eq!(picked(&games, name, true), None, "{name}");
    }
}

#[test]
fn of_namesakes_the_better_known_one_is_picked() {
    let games = json!([
        { "id": 1, "name": "Prey", "known": 3 },
        { "id": 2, "name": "Prey", "known": 800 },
        { "id": 3, "name": "Prey", "known": 40 },
    ]);
    assert_eq!(picked(&games, "Prey", true), Some(2));
    // Nothing tells them apart: the source's own order.
    let games = json!([{ "id": 1, "name": "Prey" }, { "id": 2, "name": "Prey" }]);
    assert_eq!(picked(&games, "Prey", true), Some(1));
}

#[test]
fn the_game_itself_goes_before_another_name_or_edition() {
    let games = json!([
        { "id": 1, "name": "Control Ultimate Edition", "known": 900 },
        { "id": 2, "name": "Other", "other": "Control", "known": 900 },
        { "id": 3, "name": "Control" },
    ]);
    assert_eq!(picked(&games, "Control", true), Some(3));
    assert_eq!(picked(&json!([games[0]]), "Control", true), Some(1));
}

#[test]
fn a_game_said_not_to_be_on_steam_is_not_steams_namesake() {
    let games = json!([
        { "id": 1, "name": "Dispatch", "known": 900, "steam": true },
        { "id": 2, "name": "Dispatch" },
    ]);
    assert_eq!(picked(&games, "Dispatch", true), Some(1));
    assert_eq!(picked(&games, "Dispatch", false), Some(2));
    assert_eq!(picked(&json!([games[0]]), "Dispatch", false), None);
}

fn config(id: &str, secret: &str, rawg: &str) -> GameSourcesConfig {
    GameSourcesConfig {
        igdb_client_id: Some(id.into()),
        igdb_client_secret: Some(secret.into()),
        rawg_api_key: Some(rawg.into()),
    }
}

#[test]
fn a_source_is_asked_only_with_its_whole_key() {
    let marked = |id, secret, rawg| Keys::of(&config(id, secret, rawg)).sources();
    let sources = |id, secret, rawg| -> Vec<String> {
        let marked = marked(id, secret, rawg).into_iter();
        marked
            .map(|source| source.split(':').next().unwrap().to_string())
            .collect()
    };
    assert!(Keys::of(&GameSourcesConfig::default()).sources().is_empty());
    assert!(sources("id", " ", "").is_empty());
    assert!(sources("", "secret", "").is_empty());
    assert_eq!(sources(" id ", "secret", ""), ["igdb"]);
    assert_eq!(sources("", "", "key"), ["rawg"]);
    assert_eq!(sources("id", "secret", "key"), ["igdb", "rawg"]);
    // Another key is another try, and the kept mark doesn't give it away.
    assert_ne!(marked("", "", "key"), marked("", "", "new"));
    assert!(!marked("id", "secret", "key").concat().contains("key"));
}

#[test]
fn without_a_key_nothing_is_asked() {
    let keys = Keys::default();
    let looked_up = look_up(&keys, "Prey", true);
    assert_eq!(tauri::async_runtime::block_on(looked_up), (None, false));
}

#[test]
fn a_letter_that_is_also_a_number_is_a_letter_first() {
    let games = json!([
        { "id": 1, "name": "Mega Man X", "known": 900 },
        { "id": 2, "name": "Mega Man 10", "known": 5 },
    ]);
    assert_eq!(picked(&games, "Mega Man 10", true), Some(2));
    assert_eq!(picked(&games, "mega man x", true), Some(1));
}

#[test]
fn a_bare_entry_doesnt_hide_a_told_one() {
    let info = |source: &str, summary: &str| {
        Some(GameInfo {
            source: source.into(),
            summary: summary.into(),
            ..GameInfo::default()
        })
    };
    let of = |first, second| fuller(first, second).map(|info| info.source);
    assert_eq!(of(info("a", "!"), info("b", "!")).as_deref(), Some("a"));
    assert_eq!(of(info("a", ""), info("b", "!")).as_deref(), Some("b"));
    assert_eq!(of(info("a", ""), info("b", "")).as_deref(), Some("a"));
    assert_eq!(of(info("a", ""), None).as_deref(), Some("a"));
    assert_eq!(of(None, info("b", "")).as_deref(), Some("b"));
}
