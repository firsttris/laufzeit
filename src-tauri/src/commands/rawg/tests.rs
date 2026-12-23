use super::*;
use serde_json::json;

fn game() -> Value {
    json!({
        "id": 1,
        "slug": "a-game",
        "name": "A Game",
        "description": "<p>First.</p>\n<h3>Plot</h3><p>Second.<br />Third.</p><p>Español</p><p>Primero.</p>",
        "metacritic": 81,
        "metacritic_url": "http://www.metacritic.com/game/pc/a-game",
        "released": "2026-11-19",
        "background_image": "https://media.rawg.io/media/games/a.jpg",
        "background_image_additional": null,
        "developers": [{ "name": "Dev" }],
        "publishers": [{ "name": "Pub" }],
        "genres": [{ "name": "Action" }],
        "tags": [{ "slug": "singleplayer" }, { "slug": "co-op" }, { "slug": "full-controller-support" }],
    })
}

#[test]
fn reads_a_games_description_and_pictures() {
    let shots = json!({ "results": [
        { "image": "https://media.rawg.io/media/screenshots/1.jpg" },
        { "image": "https://elsewhere.example/2.jpg" },
    ]});
    let info = parse_game(&game(), &shots).unwrap();
    assert_eq!(info.source, "RAWG");
    assert_eq!(
        info.page_url.as_deref(),
        Some("https://rawg.io/games/a-game")
    );
    let about: Vec<&str> = info.about.iter().map(|block| block.text.as_str()).collect();
    assert_eq!(about[..2], ["First.", "Plot"]);
    assert!(about.last().unwrap().contains("Third."));
    assert_eq!(
        (info.developers, info.publishers),
        (vec!["Dev".into()], vec!["Pub".into()])
    );
    assert_eq!(info.genres, ["Action"]);
    assert_eq!(info.release_date.as_deref(), Some("2026-11-19"));
    assert_eq!(info.metacritic, Some(81));
    assert!(info
        .metacritic_url
        .unwrap()
        .starts_with("https://www.metacritic.com/"));
    let features = info.features.unwrap();
    assert_eq!(features.modes, [PlayMode::Single, PlayMode::Coop]);
    assert_eq!(features.controller, Some(ControllerSupport::Full));
    assert_eq!(info.heroes, ["https://media.rawg.io/media/games/a.jpg"]);
    assert_eq!(info.screenshots.len(), 1);
}

#[test]
fn a_game_without_pictures_is_still_told_about() {
    let info = parse_game(&game(), &Value::Null).unwrap();
    assert!(info.screenshots.is_empty());
    assert!(!info.about.is_empty());
    assert!(parse_game(&json!({ "detail": "Not found." }), &Value::Null).is_none());
}

#[test]
fn chooses_by_name_and_tells_steams_games_apart() {
    let answer = json!({ "results": [
        { "id": 1, "name": "Dispatch", "added": 90, "stores": [{ "store": { "slug": "steam" } }] },
        { "id": 2, "name": "Dispatch", "added": 2, "stores": null },
    ]});
    assert_eq!(choose(&answer, "Dispatch", true), Some(1));
    assert_eq!(choose(&answer, "Dispatch", false), Some(2));
    assert_eq!(choose(&answer, "Dispatch 2", true), None);
}
