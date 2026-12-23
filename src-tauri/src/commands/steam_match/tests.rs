use super::*;
use crate::models::Game;
use serde_json::json;

const ID: &str = "3f1c2a52-9a43-4f53-9a8e-1b2c3d4e5f60";

fn config(umu_id: Option<&str>, umu_store: Option<&str>) -> AppConfig {
    let mut config: AppConfig =
        serde_json::from_value(json!({ "runners_dir": "/runners" })).unwrap();
    let game: Game = serde_json::from_value(json!({
        "id": ID,
        "name": "Dispatch",
        "exe_path": "/g/game.exe",
        "prefix_path": "/p",
        "runner_id": "r",
        "umu_id": umu_id,
        "umu_store": umu_store,
    }))
    .unwrap();
    config.games.push(game);
    config
}

fn umu(config: &AppConfig) -> (Option<&str>, Option<&str>) {
    let game = &config.games[0];
    (game.umu_id.as_deref(), game.umu_store.as_deref())
}

#[test]
fn the_right_game_replaces_the_wrong_ones_fixes() {
    let mut config = config(Some("umu-1208740"), Some("gog"));
    choose(&mut config, ID, Some(2592160));
    assert_eq!(config.library.steam_apps[ID], Some(2592160));
    assert_eq!(umu(&config), (Some("umu-2592160"), None));

    choose(&mut config, ID, None);
    assert_eq!(config.library.steam_apps[ID], None);
    assert_eq!(umu(&config), (None, None));
}

#[test]
fn a_umu_id_that_is_right_or_not_from_steam_stays() {
    let mut same = config(Some("umu-2592160"), Some("gog"));
    choose(&mut same, ID, Some(2592160));
    assert_eq!(umu(&same), (Some("umu-2592160"), Some("gog")));

    let mut other = config(Some("umu-starcitizen"), None);
    choose(&mut other, ID, Some(2592160));
    assert_eq!(umu(&other), (Some("umu-starcitizen"), None));

    // Describing a game is no reason to start it differently.
    let mut none = config(None, None);
    choose(&mut none, ID, Some(2592160));
    assert_eq!(umu(&none), (None, None));
}

#[test]
fn only_the_game_meant_changes() {
    let mut config = config(Some("umu-1208740"), None);
    choose(&mut config, "gog:1207658924", Some(2592160));
    assert_eq!(umu(&config), (Some("umu-1208740"), None));
    assert_eq!(config.library.steam_apps["gog:1207658924"], Some(2592160));
}

#[test]
fn a_store_pages_address_gives_its_app() {
    let id = |query| id_in_address(query);
    assert_eq!(
        id("https://store.steampowered.com/app/2592160/Dispatch/?l=german"),
        Some(2592160)
    );
    assert_eq!(id("store.steampowered.com/app/2592160"), Some(2592160));
    assert_eq!(id("Dispatch"), None);
    assert_eq!(id("https://store.steampowered.com/app/"), None);
}

#[test]
fn a_search_finds_apps_with_their_picture() {
    let found = parse_search(&json!({ "items": [
        { "type": "app", "id": 2592160, "name": "Dispatch",
          "tiny_image": "https://shared.akamai.steamstatic.com/a.jpg" },
        { "type": "sub", "id": 7, "name": "Dispatch Bundle" },
        { "type": "app", "id": 8, "name": "Dispatch Nord", "tiny_image": "https://evil.example/a.jpg" },
    ]}));
    let short: Vec<_> = found
        .iter()
        .map(|g| (g.app_id, g.image.is_some()))
        .collect();
    assert_eq!(short, [(2592160, true), (8, false)]);
}

#[test]
fn only_games_are_offered() {
    let answer = |kind: &str| {
        json!({ "2592160": { "success": true, "data": {
            "type": kind,
            "name": "Dispatch",
            "developers": ["AdHoc Studio"],
            "capsule_image": "https://shared.akamai.steamstatic.com/a.jpg",
            "release_date": { "coming_soon": false, "date": "22. Okt. 2025" },
        }}})
    };
    let game = parse_game(&answer("game"), 2592160).unwrap();
    assert_eq!(game.developers, ["AdHoc Studio"]);
    assert_eq!(game.release_date.as_deref(), Some("22. Okt. 2025"));
    assert_eq!(parse_game(&answer("dlc"), 2592160), None);
    assert_eq!(
        parse_game(&json!({ "2592160": { "success": false } }), 2592160),
        None
    );
}

#[test]
fn the_address_of_a_games_age_check_gives_its_app_too() {
    assert_eq!(
        id_in_address("https://store.steampowered.com/agecheck/app/1091500/"),
        Some(1091500)
    );
}

#[test]
fn a_name_steam_writes_differently_is_searched_without_signs_and_edition() {
    // Steam finds nothing for these as the other stores write them.
    assert_eq!(
        search_terms("Dishonored - Definitive Edition"),
        ["Dishonored - Definitive Edition", "Dishonored"]
    );
    // Once is enough, and there's nothing to look for in signs alone.
    assert_eq!(search_terms("Dispatch"), ["Dispatch"]);
    assert_eq!(search_terms("™"), ["™"]);
}
