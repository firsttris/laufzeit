use serde_json::json;

use super::*;

fn block(kind: TextKind, text: &str) -> TextBlock {
    TextBlock {
        kind,
        text: text.into(),
        media: None,
    }
}

#[test]
fn turns_the_stores_html_into_plain_pieces() {
    let html = r#"<h2 class="bb_tag">About &amp; more</h2>Drive <strong>fast</strong>.<br><br>
        Eat &lt;b&gt;.<ul class="bb_ul"><li>One<br></li><li>Two</li></ul>
        <img src="https://evil.example/x.png" /><script>alert(1)</script>"#;
    assert_eq!(
        text_blocks(html),
        [
            block(TextKind::Heading, "About & more"),
            block(TextKind::Paragraph, "Drive fast."),
            block(TextKind::Paragraph, "Eat <b>."),
            block(TextKind::Item, "One"),
            block(TextKind::Item, "Two"),
            block(TextKind::Paragraph, "alert(1)"),
        ]
    );
    assert_eq!(text_blocks(""), []);
    assert_eq!(text_blocks("1 < 2"), [block(TextKind::Paragraph, "1 < 2")]);
}

#[test]
fn decodes_entities_and_leaves_what_is_none() {
    assert_eq!(
        decode_entities("R&amp;D &#39;x&#x27; &quot;ü&quot; &foo; a & b &"),
        "R&D 'x' \"ü\" &foo; a & b &"
    );
}

#[test]
fn only_a_game_of_the_same_name_matches() {
    let answer = json!({ "items": [
        { "type": "app", "id": 1, "name": "The Witcher 3: Wild Hunt - Blood and Wine" },
        { "type": "bundle", "id": 2, "name": "The Witcher 3: Wild Hunt" },
        { "type": "app", "id": 292030, "name": "The Witcher® 3: Wild Hunt" },
        { "type": "app", "id": 3, "name": "Portal 2" },
        { "type": "app", "id": 4, "name": "Dishonored - Definitive Edition" },
    ]});
    assert_eq!(
        matching_app(&answer, "The Witcher 3 Wild Hunt"),
        Some(292030)
    );
    assert_eq!(
        matching_app(
            &answer,
            "The Witcher 3: Wild Hunt - Game of the Year Edition"
        ),
        Some(292030)
    );
    assert_eq!(matching_app(&answer, "Dishonored"), Some(4));
    assert_eq!(matching_app(&answer, "Portal"), None);
    assert_eq!(matching_app(&answer, "™"), None);
    assert_eq!(matching_app(&json!({}), "Dishonored"), None);
}

#[test]
fn reads_the_details_and_only_steams_own_pictures() {
    let shot = |host: &str| {
        json!({ "id": 0,
            "path_thumbnail": format!("https://{host}/a.600x338.jpg?t=1"),
            "path_full": format!("https://{host}/a.1920x1080.jpg?t=1") })
    };
    let answer = json!({ "620": { "success": true, "data": {
        "short_description": "Think &quot;with&quot; portals.",
        "about_the_game": "<p>Hello</p>",
        "developers": ["Valve"],
        "publishers": ["Valve", ""],
        "genres": [{ "id": "1", "description": "Action" }],
        "release_date": { "coming_soon": false, "date": "18 Apr, 2011" },
        "metacritic": { "score": 95, "url": "https://www.metacritic.com/game/pc/portal-2?ftag=MCD" },
        "header_image": "https://shared.akamai.steamstatic.com/header.jpg",
        "movies": [
            { "name": "Old", "thumbnail": "https://shared.akamai.steamstatic.com/o.jpg", "webm": {} },
            { "name": " Launch ", "thumbnail": "https://shared.akamai.steamstatic.com/t.jpg",
              "dash_av1": "https://video.akamai.steamstatic.com/1/dash_av1.mpd?t=1" },
        ],
        "screenshots": [shot("evil.example"), shot("shared.fastly.steamstatic.com")],
    }}});
    let info = parse_details(&answer, 620).unwrap();
    assert_eq!(info.summary, "Think \"with\" portals.");
    assert_eq!(info.about, [block(TextKind::Paragraph, "Hello")]);
    assert_eq!(info.publishers, ["Valve"]);
    assert_eq!(info.genres, ["Action"]);
    assert_eq!(info.release_date.as_deref(), Some("18 Apr, 2011"));
    assert_eq!(info.metacritic, Some(95));
    assert_eq!(
        info.metacritic_url.as_deref(),
        Some("https://www.metacritic.com/game/pc/portal-2")
    );
    assert_eq!(info.screenshots.len(), 1);
    assert_eq!(info.trailers.len(), 1);
    assert_eq!(info.trailers[0].name, "Launch");
    assert_eq!(info.heroes.len(), 3);
    assert!(info
        .heroes
        .iter()
        .all(|url| url.contains(".steamstatic.com/")));

    assert_eq!(
        parse_details(&json!({ "620": { "success": false } }), 620),
        None
    );
    assert_eq!(parse_details(&json!(null), 620), None);
}

#[test]
fn a_games_file_depends_on_what_is_asked_and_the_language() {
    let dir = Path::new("/c");
    let file = |name: &str, steam_app_id, store, locale| {
        let game = Wanted {
            name: name.into(),
            steam_app_id,
            on_steam: true,
            store,
        };
        cache_file(dir, &game, locale)
    };
    let nier = file("NieR:Automata™", None, None, Locale::En);
    assert_eq!(nier, file("nier automata", None, None, Locale::En));
    assert_eq!(nier.parent(), Some(dir));
    assert_ne!(nier, file("nier automata", None, None, Locale::De));
    assert_ne!(nier, file("nier automata", Some(1), None, Locale::En));
    let gog = Some((StoreKind::Gog, "../7".to_string()));
    let from_gog = file("nier automata", None, gog, Locale::En);
    assert_ne!(nier, from_gog);
    assert_eq!(from_gog.parent(), Some(dir));
}

#[test]
fn searches_without_signs_and_edition() {
    for (name, term) in [
        ("Dishonored - Definitive Edition", "Dishonored"),
        ("NieR:Automata™", "NieR Automata"),
        ("Assassin's Creed® II", "Assassin's Creed II"),
        ("Definitive Edition", "Definitive Edition"),
        ("Fallout 3: Game of the Year Edition", "Fallout 3"),
        ("™", ""),
    ] {
        assert_eq!(search_term(name), term, "{name}");
    }
}

#[test]
fn reads_gogs_answer() {
    let answer = json!({
        "description": "<b>Old</b> but gold.<br><hr>More",
        "_links": {
            "store": { "href": "https://www.gog.com/de/game/x" },
            "backgroundImage": { "href": "https://images.gog-statics.com/bg.jpg" },
            "galaxyBackgroundImage": { "href": "https://evil.example/bg.jpg" },
        },
        "_embedded": {
            "product": { "title": "X", "globalReleaseDate": "2004-09-21T00:00:00+02:00" },
            "developers": [{ "name": "Dev" }],
            "publishers": [{ "name": "Pub" }],
            "tags": [{ "name": "Shooter" }],
            "screenshots": [{ "_links": { "self": {
                "href": "https://images.gog-statics.com/a_{formatter}.jpg", "templated": true } } }],
        },
    });
    let info = parse_gog(&answer).unwrap();
    assert_eq!(info.source, "GOG");
    assert_eq!(info.about[0], block(TextKind::Paragraph, "Old but gold."));
    assert_eq!(info.release_date.as_deref(), Some("2004-09-21"));
    assert_eq!(info.developers, ["Dev"]);
    assert_eq!(
        info.screenshots[0].full,
        "https://images.gog-statics.com/a_1600.jpg"
    );
    assert_eq!(info.heroes[0], "https://images.gog-statics.com/bg.jpg");
    assert_eq!(parse_gog(&json!({ "message": "not found" })), None);
}

#[test]
fn an_epic_description_that_only_repeats_the_name_is_none() {
    let info = |description: &str, developer: &str| {
        parse_epic(&json!({ "metadata": {
            "title": "Some Game", "description": description, "developer": developer } }))
    };
    assert_eq!(info("Some Game", ""), None);
    assert_eq!(info("Some Game", "Dev").unwrap().about, []);
    assert_eq!(
        info("A game.", "Dev").unwrap().about,
        [block(TextKind::Paragraph, "A game.")]
    );
    assert_eq!(parse_epic(&json!({})), None);
}

#[test]
fn a_missing_game_is_asked_about_again_sooner() {
    let cached = |info| Cached {
        info,
        fetched_at: 0,
        version: CACHE_VERSION,
        partial: false,
        sources: Vec::new(),
        unanswered: false,
    };
    let week = 7 * 24 * 60 * 60;
    let info = parse_details(&json!({ "1": { "success": true, "data": {} } }), 1);
    assert!(info.is_some());
    let old = Cached {
        version: 0,
        ..cached(info.clone())
    };
    let partial = Cached {
        partial: true,
        ..cached(info.clone())
    };
    assert!(!fresh(&old, &[], 0));
    assert!(fresh(&partial, &[], 0) && !fresh(&partial, &[], week));
    assert!(fresh(&cached(info), &[], week));
    assert!(!fresh(&cached(None), &[], week));
}

#[test]
fn another_source_is_asked_at_once_about_what_was_missing() {
    let cached = |info| Cached {
        info,
        fetched_at: 0,
        version: CACHE_VERSION,
        partial: false,
        sources: vec!["igdb".into()],
        unanswered: false,
    };
    let told = GameInfo {
        summary: "A game.".into(),
        ..GameInfo::default()
    };
    let known = ["igdb".to_string()];
    let more = ["igdb".to_string(), "rawg".to_string()];
    assert!(fresh(&cached(None), &known, 0) && !fresh(&cached(None), &more, 0));
    // Just who made it, as Epic may tell: that's not much either.
    let thin = cached(Some(GameInfo::default()));
    assert!(fresh(&thin, &known, 0) && !fresh(&thin, &more, 0));
    assert!(fresh(&cached(Some(told.clone())), &more, 0));
    // One that didn't answer is asked again soon, but not on every visit.
    let unanswered = Cached {
        unanswered: true,
        ..cached(Some(told))
    };
    assert!(fresh(&unanswered, &known, 60) && !fresh(&unanswered, &known, 2 * 60 * 60));
}

#[test]
fn a_list_written_in_paragraphs_stays_a_list() {
    // As Steam writes it for Hollow Knight and Counter-Strike 2.
    let html = r#"<ul class="bb_ul"><li><p class="bb_paragraph">One</p></li><li><p class="bb_paragraph">Two</p></li></ul><p>After</p>"#;
    assert_eq!(
        text_blocks(html),
        [
            block(TextKind::Item, "One"),
            block(TextKind::Item, "Two"),
            block(TextKind::Paragraph, "After"),
        ]
    );
}

#[test]
fn a_remake_is_no_sure_match_for_the_original() {
    // What the store finds for "Mafia", the game of 2002: only its remake.
    let answer = json!({ "items": [
        { "type": "app", "id": 1941540, "name": "Mafia: The Old Country" },
        { "type": "app", "id": 1030840, "name": "Mafia: Definitive Edition" },
        { "type": "app", "id": 620, "name": "Portal 2" },
        { "type": "app", "id": 292030, "name": "The Witcher® 3: Wild Hunt" },
    ]});
    let sure = |name: &str| {
        let id = matching_app(&answer, name).unwrap();
        is_sure_match(&answer, id, name)
    };
    assert!(!sure("Mafia"));
    assert!(sure("Mafia: Definitive Edition"));
    assert!(sure("Portal 2"));
    // The game itself, for an edition of it.
    assert!(sure("The Witcher 3: Wild Hunt - Game of the Year Edition"));

    // The store it was bought from knows better then, if it knows it.
    let from = |source: &str| GameInfo {
        source: source.into(),
        ..parse_details(&json!({ "1": { "success": true, "data": {} } }), 1).unwrap()
    };
    let steam = |sure| Some((from("Steam"), sure));
    let source = |info: Option<GameInfo>| info.unwrap().source;
    assert_eq!(source(best(steam(false), Some(from("GOG")))), "GOG");
    assert_eq!(source(best(steam(true), Some(from("GOG")))), "Steam");
    assert_eq!(source(best(steam(false), None)), "Steam");
    assert_eq!(source(best(None, Some(from("GOG")))), "GOG");
    assert_eq!(best(None, None), None);
}

#[test]
fn a_picture_listed_twice_counts_once() {
    // The page can't show two of the same address.
    let shot = |n: u32| {
        json!({ "path_thumbnail": format!("https://a.steamstatic.com/{n}.jpg"),
            "path_full": format!("https://a.steamstatic.com/{n}.jpg") })
    };
    let movie = json!({ "name": "Launch", "thumbnail": "https://a.steamstatic.com/t.jpg",
        "dash_av1": "https://video.akamai.steamstatic.com/1/dash_av1.mpd" });
    let answer = json!({ "1": { "success": true, "data": {
        "screenshots": [shot(1), shot(2), shot(1)], "movies": [movie, movie] } } });
    let info = parse_details(&answer, 1).unwrap();
    assert_eq!(info.screenshots.len(), 2);
    assert_eq!(info.trailers.len(), 1);

    let shot = json!({ "_links": { "self": {
        "href": "https://images.gog-statics.com/a_{formatter}.jpg" } } });
    let answer = json!({ "_embedded": {
        "product": { "title": "Old Game" }, "screenshots": [shot, shot] } });
    assert_eq!(parse_gog(&answer).unwrap().screenshots.len(), 1);
}

#[test]
fn a_game_said_not_to_be_on_steam_has_an_answer_of_its_own() {
    let file = |on_steam| {
        let game = Wanted {
            name: "Dispatch".into(),
            steam_app_id: None,
            on_steam,
            store: None,
        };
        cache_file(Path::new("/c"), &game, Locale::De)
    };
    assert_ne!(file(true), file(false));
}

#[test]
fn pictures_and_clips_stay_where_they_stand() {
    const AT: &str = "https://shared.akamai.steamstatic.com/extras";
    let html = format!(
        r#"<h2>One</h2><p><span><video class="bb_img" autoplay poster="{AT}/a.avif?t=1&amp;x=2" width=676 height=226 ><source src="{AT}/a.webm" type="video/webm; codecs=vp9"><source src="{AT}/a.mp4" type="video/mp4"></video></span></p>Two<img class="bb_img" src="{AT}/b.avif" width=600 height=105 /><img src="https://evil.example/c.png"><img src="{AT}/d.png">"#
    );
    let shown = |image: &str, video: Option<&str>, size| TextBlock {
        kind: TextKind::Media,
        text: String::new(),
        media: Some(Media {
            image: Some(format!("{AT}/{image}")),
            video: video.map(|video| format!("{AT}/{video}")),
            size,
        }),
    };
    assert_eq!(
        blocks(&html),
        [
            block(TextKind::Heading, "One"),
            shown("a.avif?t=1&x=2", Some("a.webm"), Some((676, 226))),
            block(TextKind::Paragraph, "Two"),
            shown("b.avif", None, Some((600, 105))),
            shown("d.png", None, None),
        ]
    );
    assert_eq!(text_blocks(&html).len(), 2);
}
