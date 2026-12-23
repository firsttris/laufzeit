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
