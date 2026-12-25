//! The DLC of an installed Epic game. Each is an app of its own to Legendary,
//! which only installs them right after their game, in the same run: one cut
//! off there or bought later never comes by itself.

use std::collections::BTreeSet;

use serde_json::Value;

/// The apps of the DLC the account owns of a game: those of Epic's list of
/// the account's apps (Legendary's `assets.json`) that the game's metadata
/// names as its DLC.
pub fn owned_dlc(assets: &str, metadata: &str) -> BTreeSet<String> {
    let read = |json: &str| serde_json::from_str::<Value>(json).unwrap_or_default();
    let (assets, metadata) = (read(assets), read(metadata));
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let items: BTreeSet<String> = list(&metadata["metadata"]["dlcItemList"])
        .iter()
        .filter_map(|item| Some(item["id"].as_str()?.to_string()))
        .collect();
    list(&assets["Windows"])
        .iter()
        .filter(|asset| {
            let item = asset["catalog_item_id"].as_str();
            item.is_some_and(|id| items.contains(id))
        })
        .filter_map(|asset| Some(asset["app_name"].as_str()?.to_string()))
        .collect()
}

/// The apps in Legendary's `installed.json`.
pub fn installed_apps(installed: &str) -> BTreeSet<String> {
    serde_json::from_str::<serde_json::Map<String, Value>>(installed)
        .map(|apps| apps.into_iter().map(|(app_name, _)| app_name).collect())
        .unwrap_or_default()
}

/// The command line installing a DLC, or updating it.
pub fn dlc_args(app_name: &str) -> [&str; 6] {
    [
        "-y",
        "install",
        app_name,
        "--platform",
        "Windows",
        "--skip-sdl",
    ]
}

/// Legendary's note of the files it's done with, without the `unwritten`
/// ones: it notes those too, and wouldn't download them again.
pub fn without_unwritten(resume: &str, unwritten: &BTreeSet<String>) -> String {
    resume
        .lines()
        .filter(|line| {
            let file = line.split_once(':').map_or(*line, |(_, file)| file);
            !unwritten
                .iter()
                .any(|name| name.strip_suffix(".tmp").unwrap_or(name) == file)
        })
        .map(|line| format!("{line}\n"))
        .collect()
}

/// `installed.json` with a game that Legendary must check before it takes its
/// files for complete.
pub fn to_be_verified(installed: &str, app_name: &str) -> Option<String> {
    let mut apps: Value = serde_json::from_str(installed).ok()?;
    let game = apps.get_mut(app_name)?.as_object_mut()?;
    game.insert("needs_verification".to_string(), true.into());
    serde_json::to_string_pretty(&apps).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn finds_the_dlc_the_account_owns() {
        let assets = r#"{"Windows": [
            {"app_name": "Lantern", "catalog_item_id": "base"},
            {"app_name": "LanternDlc", "catalog_item_id": "one"},
            {"app_name": "Other", "catalog_item_id": "x"}
        ], "Mac": [{"app_name": "LanternMac", "catalog_item_id": "two"}]}"#;
        let metadata = r#"{"metadata": {"dlcItemList": [{"id": "one"}, {"id": "two"}]}}"#;
        assert_eq!(owned_dlc(assets, metadata), set(&["LanternDlc"]));
        assert_eq!(owned_dlc("", metadata), set(&[]));
        assert_eq!(owned_dlc(assets, "{}"), set(&[]));
        assert_eq!(installed_apps(r#"{"Lantern": {}}"#), set(&["Lantern"]));
    }

    #[test]
    fn files_that_couldnt_be_written_arent_done() {
        let resume = "aa:Data/one.pak\nbb:Data/two.pak\ncc:Data/three.pak\n";
        let unwritten = set(&["Data/two.pak", "Data/three.pak.tmp"]);
        assert_eq!(without_unwritten(resume, &unwritten), "aa:Data/one.pak\n");
    }

    #[test]
    fn a_game_can_be_marked_for_a_check() {
        let json = to_be_verified(r#"{"A": {"needs_verification": false}}"#, "A").unwrap();
        assert!(json.contains(r#""needs_verification": true"#));
        assert_eq!(to_be_verified("{}", "A"), None);
    }
}
