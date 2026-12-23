use super::*;

const HOVER: &str = r#"<div class="hover_review_summary">
        <div class="title">Rezensionen (Deutsch):</div>
        <span class="game_review_summary positive">Sehr positiv</span>
                    (5.711 Rezensionen)
    </div>
    <span class="tags_title">Nutzertags:</span><div class="hover_tag_row">
        <div class="app_tag">Rollenspiel</div><div class="app_tag">Hack &amp; Slash</div><div class="app_tag"> </div>
        <div class="app_tag">Rollenspiel</div></div>"#;

#[test]
fn reviews_are_told_in_steams_words() {
    assert_eq!(
        parse_reviews(HOVER),
        Some(Reviews {
            grade: ReviewGrade::Positive,
            verdict: "Sehr positiv".into(),
            count: "5.711 Rezensionen".into(),
            scope: "Rezensionen (Deutsch)".into(),
        })
    );
    let mixed = HOVER.replace("summary positive", "summary mixed");
    assert_eq!(parse_reviews(&mixed).unwrap().grade, ReviewGrade::Mixed);
}

#[test]
fn a_game_with_too_few_reviews_has_none() {
    let few = HOVER.replace("summary positive", "summary not_enough_reviews");
    assert_eq!(parse_reviews(&few), None);
    assert_eq!(parse_reviews("<html>Welcome to Steam</html>"), None);
}

#[test]
fn tags_are_read_as_text_in_their_order() {
    assert_eq!(parse_tags(HOVER), ["Rollenspiel", "Hack & Slash"]);
    assert!(parse_tags("<html>Welcome to Steam</html>").is_empty());
    let many: String = (0..20)
        .map(|n| format!("<div class=\"app_tag\">{n}</div>"))
        .collect();
    assert_eq!(parse_tags(&many).len(), MAX_TAGS);
}
