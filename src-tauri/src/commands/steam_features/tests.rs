use super::*;
use serde_json::json;

fn named(name: &str, value: &str) -> Requirement {
    Requirement {
        name: Some(name.into()),
        value: value.into(),
    }
}

#[test]
fn what_a_game_offers_comes_from_its_categories() {
    let categories = |ids: &[u64]| {
        let list: Vec<_> = ids.iter().map(|id| json!({ "id": id })).collect();
        parse_features(&json!({ "categories": list }))
    };
    let game = categories(&[2, 1, 9, 39, 28, 61, 22]);
    assert_eq!(game.controller, Some(ControllerSupport::Full));
    assert_eq!(
        game.modes,
        [
            PlayMode::Single,
            PlayMode::Multi,
            PlayMode::Coop,
            PlayMode::Local
        ]
    );
    assert!(game.hdr);
    let other = categories(&[18]);
    assert_eq!(other.controller, Some(ControllerSupport::Partial));
    assert!(other.modes.is_empty() && !other.hdr);
    assert_eq!(parse_features(&json!({})), Features::default());
}

#[test]
fn notices_are_plain_text() {
    let game = parse_features(&json!({
        "ext_user_account_notice": "EA Account  (for online play)",
        "drm_notice": "Denuvo Anti-tamper<br>5 different PC within a day machine activation limit",
    }));
    assert_eq!(
        game.account.as_deref(),
        Some("EA Account (for online play)")
    );
    assert_eq!(
        game.drm.as_deref(),
        Some("Denuvo Anti-tamper · 5 different PC within a day machine activation limit")
    );
}

#[test]
fn requirements_are_read_by_name() {
    let game = parse_features(&json!({ "pc_requirements": {
        "minimum": "<strong>Mindestanforderungen:</strong><br><ul class=\"bb_ul\"><li>Setzt 64-Bit voraus<br></li>\
            <li><strong>Betriebssystem *:</strong> Windows 10<br></li><li><strong>Grafik:</strong> GTX 970 &amp; up</li></ul>",
    }}));
    let no_name = Requirement {
        name: None,
        value: "Setzt 64-Bit voraus".into(),
    };
    assert_eq!(
        game.minimum,
        [
            no_name,
            named("Betriebssystem", "Windows 10"),
            named("Grafik", "GTX 970 & up")
        ]
    );
    assert!(game.recommended.is_empty());
    // A game without any has an empty list instead.
    assert!(parse_features(&json!({ "pc_requirements": [] }))
        .minimum
        .is_empty());
}

/// As Civilization V, Terraria and BioShock write them.
#[test]
fn odd_requirements_are_still_read_by_name() {
    let game = parse_features(&json!({ "pc_requirements": {
        "minimum": "<strong>Minimum:</strong><br><ul><li><strong>Grafik:</strong>256 MB ATI HD2600 XT</li>\
            <li>See https://example.com/faq</li><li>A 16:9 screen</li></ul>",
        "recommended": "<h2 class=\"bb_tag\" ><strong>RECOMMENDED</strong></h2><ul><li><strong>OS: Windows 7</strong> <br></li></ul>",
    }}));
    let no_name = |value: &str| Requirement {
        name: None,
        value: value.into(),
    };
    assert_eq!(
        game.minimum,
        [
            named("Grafik", "256 MB ATI HD2600 XT"),
            no_name("See https://example.com/faq"),
            no_name("A 16:9 screen")
        ]
    );
    assert_eq!(game.recommended, [named("OS", "Windows 7")]);
}
