//! What Steam's users think of a game: how they rate it, and the tags they
//! give it. Neither is in `appdetails`; both are in the little window the
//! store opens over a game, one small request without a key. A nice extra: a
//! game's page does without where it's missing.

use serde::{Deserialize, Serialize};

use crate::commands::game_info::{get_text, steam_language, text_blocks};
use crate::locale::Locale;

const HOVER_URL: &str = "https://store.steampowered.com/apphoverpublic/";
const MAX_TAGS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ReviewGrade {
    Positive,
    Mixed,
    Negative,
}

/// How a game's reviews are, all in Steam's words and the asked language.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Reviews {
    pub grade: ReviewGrade,
    /// "Very Positive"
    pub verdict: String,
    /// "5,711 reviews"
    pub count: String,
    /// Whose they are: "English Reviews", or all of them.
    pub scope: String,
}

#[derive(Default)]
pub(super) struct Opinion {
    pub reviews: Option<Reviews>,
    pub tags: Vec<String>,
}

fn plain(html: &str) -> String {
    let lines: Vec<_> = text_blocks(html).into_iter().map(|b| b.text).collect();
    lines.join(" ")
}

/// What's between `start` and `end`, and what comes after.
fn between<'a>(html: &'a str, start: &str, end: &str) -> Option<(&'a str, &'a str)> {
    html.split_once(start)?.1.split_once(end)
}

fn parse_reviews(html: &str) -> Option<Reviews> {
    let (_, html) = html.split_once("\"hover_review_summary\"")?;
    let (scope, html) = between(html, "<div class=\"title\">", "</div>")?;
    let (class, html) = between(html, "<span class=\"game_review_summary", "\">")?;
    let (verdict, html) = html.split_once("</span>")?;
    let (count, _) = between(html, "(", ")")?;
    let grade = match class.trim() {
        "positive" => ReviewGrade::Positive,
        "mixed" => ReviewGrade::Mixed,
        "negative" => ReviewGrade::Negative,
        // Too few to say.
        _ => return None,
    };
    Some(Reviews {
        grade,
        verdict: plain(verdict),
        count: plain(count),
        scope: plain(scope).trim_end_matches(':').to_string(),
    })
}

fn parse_tags(html: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in html.split("<div class=\"app_tag\">").skip(1) {
        let tag = tag.split_once("</div>").map(|(tag, _)| plain(tag));
        if let Some(tag) = tag.filter(|tag| !tag.is_empty() && !tags.contains(tag)) {
            tags.push(tag);
        }
    }
    tags.truncate(MAX_TAGS);
    tags
}

pub(super) async fn opinion(app_id: u32, locale: Locale) -> Result<Opinion, reqwest::Error> {
    let query = [("l", steam_language(locale))];
    let html = get_text(&format!("{HOVER_URL}{app_id}"), &query).await?;
    Ok(Opinion {
        reviews: parse_reviews(&html),
        tags: parse_tags(&html),
    })
}

#[cfg(test)]
mod tests;
