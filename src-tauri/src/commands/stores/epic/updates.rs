//! Updates and repairs through Legendary.

use std::collections::BTreeSet;

use crate::commands::stores::maintain::StoreMaintenance;

/// The command line updating or repairing an installed game where it is. A
/// repair keeps the installed version: `repair` checks the files against it.
pub fn maintain_args(app_name: &str, action: StoreMaintenance) -> Vec<&str> {
    match action {
        StoreMaintenance::Update => vec![
            "-y",
            "update",
            app_name,
            "--update-only",
            "--skip-sdl",
            // Legendary takes `--update-only` for the DLC too and fails on one
            // that isn't installed. `Download::dlc` sees to them afterwards.
            "--skip-dlcs",
        ],
        StoreMaintenance::Repair => vec!["-y", "repair", app_name, "--skip-sdl"],
    }
}

/// The arguments listing the installed games with the version the store has.
/// The JSON of the same list leaves that out.
pub fn update_check_args() -> [&'static str; 3] {
    ["list-installed", "--check-updates", "--tsv"]
}

/// The app names whose available version isn't the installed one, from the
/// table `update_check_args` prints.
pub fn parse_outdated(tsv: &str) -> BTreeSet<String> {
    let mut lines = tsv.lines().map(|line| line.trim_end_matches('\r'));
    let header: Vec<&str> = lines.next().unwrap_or_default().split('\t').collect();
    let column = |name: &str| header.iter().position(|title| *title == name);
    let (Some(app_name), Some(outdated)) = (column("App name"), column("Update available")) else {
        return BTreeSet::new();
    };
    lines
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .filter(|row| row.get(outdated) == Some(&"True"))
        .filter_map(|row| row.get(app_name).map(|name| name.to_string()))
        .collect()
}
