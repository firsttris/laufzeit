//! What a game offers and needs, from Steam's `appdetails`: only what matters
//! before playing it here, out of the dozens of things Steam lists.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::commands::game_info::{text_blocks, TextKind};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum ControllerSupport {
    Full,
    /// Menus or a launcher still want a mouse, for example.
    Partial,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum PlayMode {
    Single,
    Multi,
    Coop,
    /// Together at one screen.
    Local,
}

/// "Graphics", "GeForce GTX 970". Some have no name: "Requires a 64-bit processor".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Requirement {
    pub name: Option<String>,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Features {
    pub controller: Option<ControllerSupport>,
    pub modes: Vec<PlayMode>,
    pub hdr: bool,
    /// Another account than Steam's it asks for, in Steam's words.
    pub account: Option<String>,
    /// Its copy protection, in Steam's words. Some count every Proton version
    /// as another computer.
    pub drm: Option<String>,
    /// For Windows, which is what Proton runs.
    pub minimum: Vec<Requirement>,
    pub recommended: Vec<Requirement>,
}

/// Steam's numbers for its categories (`categories` in `appdetails`).
const FULL_CONTROLLER: u64 = 28;
const PARTIAL_CONTROLLER: u64 = 18;
const HDR: u64 = 61;
const MODES: [(PlayMode, &[u64]); 4] = [
    (PlayMode::Single, &[2]),
    // Multiplayer, MMO, PvP online
    (PlayMode::Multi, &[1, 20, 36]),
    // Co-op, online co-op
    (PlayMode::Coop, &[9, 38]),
    // Shared screen, PvP and co-op at one
    (PlayMode::Local, &[24, 37, 39]),
];

fn text(value: &Value) -> Option<String> {
    let lines: Vec<_> = text_blocks(value.as_str()?)
        .into_iter()
        .map(|block| block.text)
        .collect();
    (!lines.is_empty()).then(|| lines.join(" · "))
}

/// "Graphics: GTX 970", or without the space; not an address or "16:9".
fn split_name(line: &str) -> Option<(&str, &str)> {
    line.split_once(": ").or_else(|| {
        line.split_once(':').filter(|(name, value)| {
            !value.is_empty()
                && !value.starts_with('/')
                && !name.ends_with(|c: char| c.is_numeric())
        })
    })
}

/// The list Steam writes as HTML, without its title ("Minimum:"). What the
/// publisher typed in freely is a line without a name.
fn parse_requirements(value: &Value) -> Vec<Requirement> {
    text_blocks(value.as_str().unwrap_or_default())
        .into_iter()
        .enumerate()
        .filter(|(i, block)| {
            *i > 0 || !(block.kind == TextKind::Heading || block.text.ends_with(':'))
        })
        .map(|(_, block)| block.text)
        .map(|line| match split_name(&line) {
            // The star's footnote is about Steam itself on old Windows.
            Some((name, value)) if name.chars().count() <= 30 => Requirement {
                name: Some(name.trim_end_matches([' ', '*']).to_string()),
                value: value.trim().to_string(),
            },
            _ => Requirement {
                name: None,
                value: line,
            },
        })
        .collect()
}

pub(super) fn parse_features(data: &Value) -> Features {
    let categories: Vec<u64> = data["categories"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|category| category["id"].as_u64())
        .collect();
    let any = |ids: &[u64]| ids.iter().any(|id| categories.contains(id));
    let requirements = &data["pc_requirements"];
    Features {
        controller: if any(&[FULL_CONTROLLER]) {
            Some(ControllerSupport::Full)
        } else if any(&[PARTIAL_CONTROLLER]) {
            Some(ControllerSupport::Partial)
        } else {
            None
        },
        modes: MODES
            .iter()
            .filter(|(_, ids)| any(ids))
            .map(|(mode, _)| *mode)
            .collect(),
        hdr: any(&[HDR]),
        account: text(&data["ext_user_account_notice"]),
        drm: text(&data["drm_notice"]),
        minimum: parse_requirements(&requirements["minimum"]),
        recommended: parse_requirements(&requirements["recommended"]),
    }
}

#[cfg(test)]
mod tests;
