//! Epic's side of `cloud`: Legendary's `sync-saves`.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tauri::AppHandle;

use super::super::epic::Legendary;
use super::super::tools::tool_output;
use super::super::{command_failed, epic, epic_metadata_file, legendary, write_private};
use super::{
    finished, synced, too_wide, write_synced, BackUp, CloudKeep, CloudSync, Found, Synced,
};
use crate::commands::import::heroic::seconds;
use crate::commands::library::now_secs;
use crate::error::AppError;
use crate::models::{Game, StoreLink};

fn epic_args(app_name: &str, options: &[&str]) -> Vec<String> {
    ["-y", "sync-saves", app_name, "--accept-path"]
        .iter()
        .chain(options)
        .map(|arg| arg.to_string())
        .collect()
}

/// What Legendary says it found, and whether saves are on both sides. It
/// only logs that; there's no other answer. It goes by which is newer; that
/// both changed after `last_sync` is told here.
pub(super) fn epic_found(log: &str, last_sync: Option<f64>) -> Result<(Found, bool), String> {
    if log.contains("Path contains unprocessed variables") {
        return Err("Legendary doesn't know where the game keeps its saves".to_string());
    }
    let dates: Vec<u64> = log
        .lines()
        .filter_map(|line| seconds(line.split_once(" save date: ")?.1))
        .collect();
    let both = dates.len() == 2;
    // Less than a minute counts as the same, as in Legendary.
    let changed = |sync: f64| dates.iter().all(|date| *date as f64 - sync > 60.0);
    let found = if both && last_sync.is_some_and(changed) {
        Found::Both
    } else if log.contains("Cloud save for ") && log.contains(" is newer") {
        Found::CloudNewer
    } else if log.contains("Local save for ") && log.contains(" is newer") {
        Found::LocalNewer
    } else if log.contains("is up to date, skipping") || log.contains("savegame found.") {
        Found::Nothing
    } else {
        return Err("Legendary didn't say how the saves are".to_string());
    };
    Ok((found, both))
}

/// Makes Legendary go by this prefix: it keeps the save folder from the first
/// time, whichever prefix that was in. The folder is worked out again.
pub(super) fn reset_epic_saves(installed_json: &str, app_name: &str) -> Option<String> {
    let mut installed: serde_json::Value = serde_json::from_str(installed_json).ok()?;
    let game = installed.get_mut(app_name)?.as_object_mut()?;
    game.insert("save_path".to_string(), serde_json::Value::Null);
    serde_json::to_string_pretty(&installed).ok()
}

/// The save folder Legendary worked out, once it has looked at the game.
pub(super) fn epic_save_folder(installed_json: &str, app_name: &str) -> Option<PathBuf> {
    let installed: serde_json::Value = serde_json::from_str(installed_json).ok()?;
    let path = installed.get(app_name)?.get("save_path")?.as_str()?;
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// Whether a transfer went through. Legendary ends with 0 on most failures.
pub(super) fn epic_transferred(log: &str) -> Result<(), String> {
    let done = [
        "Successfully completed savegame download",
        "Finished uploading savegame",
        // None that Epic wants of the game.
        "No files to upload",
    ]
    .iter()
    .any(|text| log.contains(text));
    if done && !log.contains("ERROR:") && !log.contains("Save may be incomplete") {
        return Ok(());
    }
    Err(epic::error_message(log)
        .unwrap_or_else(|| "Not all of the saves could be transferred".to_string()))
}

async fn run_epic(
    legendary: &Legendary,
    game: &Game,
    link: &StoreLink,
    options: &[&str],
) -> Result<String, AppError> {
    let mut command = legendary.command(epic_args(&link.app_name, options));
    // Where Legendary looks for the folders it's told by name.
    command.env("WINEPREFIX", &game.prefix_path);
    // It takes today's offset for every save: one from before the clocks
    // changed would seem an hour newer or older.
    command.env("TZ", "UTC");
    let output = tool_output(&mut command)
        .await
        .map_err(|e| format!("Could not run Legendary: {e}"))?;
    finished(link.store, output)
}

/// Whether Epic keeps saves of a game, from what Legendary keeps about it.
pub(super) fn epic_has_cloud_saves(metadata: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(metadata)
        .ok()
        .and_then(|game| {
            let folder = &game["metadata"]["customAttributes"]["CloudSaveFolder"]["value"];
            Some(!folder.as_str()?.trim().is_empty())
        })
        .unwrap_or(false)
}

pub(super) async fn sync_epic(
    app: &AppHandle,
    game: &Game,
    link: &StoreLink,
    keep: Option<CloudKeep>,
    back_up: BackUp<'_>,
) -> Result<CloudSync, AppError> {
    let supported = epic_metadata_file(app, &link.app_name)
        .and_then(|path| fs::read_to_string(path).ok())
        .is_some_and(|metadata| epic_has_cloud_saves(&metadata));
    if !supported {
        return Err(AppError::CloudSavesUnsupported);
    }
    let legendary = legendary(app).await?;
    let last_sync = synced(&game.prefix_path, link).get("").copied();
    let first = last_sync.is_none();
    let installed = legendary.config_dir.join("installed.json");
    let json = fs::read_to_string(&installed).unwrap_or_default();
    let json = reset_epic_saves(&json, &link.app_name)
        .ok_or_else(|| format!("Legendary doesn't list {} as installed", link.app_name))?;
    // Renamed into place: cut off halfway, Legendary would know of no game.
    let new = installed.with_extension("json.new");
    write_private(&new, json.as_bytes())?;
    fs::rename(&new, &installed)
        .map_err(|e| format!("Could not save {}: {e}", installed.display()))?;
    // Changes nothing, only says how things are, and works out the folder.
    let look = ["--skip-upload", "--skip-download"];
    let log = run_epic(&legendary, game, link, &look).await?;
    let (found, both) = epic_found(&log, last_sync).map_err(|e| command_failed(link.store, e))?;
    let action = match (keep, found) {
        (Some(CloudKeep::Local), _) => Some("--force-upload"),
        (Some(CloudKeep::Cloud), _) => Some("--force-download"),
        (None, Found::Both) => return Ok(CloudSync::Conflict),
        // Which is newer says little before they were ever the same.
        (None, _) if first && both => return Ok(CloudSync::Conflict),
        (None, Found::LocalNewer) => Some("--skip-download"),
        (None, Found::CloudNewer) => Some("--skip-upload"),
        (None, Found::Nothing) => None,
    };
    let mut result = CloudSync::UpToDate;
    if let Some(action) = action {
        let folder = fs::read_to_string(&installed)
            .ok()
            .and_then(|json| epic_save_folder(&json, &link.app_name))
            .ok_or_else(|| "Legendary doesn't know where the game keeps its saves".to_string())?;
        if too_wide(&folder, &game.prefix_path, link.install_path.as_deref()) {
            let message = format!("The game's saves aren't in a folder of their own: {folder:?}");
            return Err(command_failed(link.store, message));
        }
        result = CloudSync::Uploaded;
        if matches!(action, "--force-download" | "--skip-upload") {
            back_up(&folder)?;
            result = CloudSync::Downloaded;
        }
        // Cut off or failed, half of it may be missing: the next sync asks
        // then rather than going by the time.
        let before = synced(&game.prefix_path, link);
        write_synced(&game.prefix_path, link, Synced::new())?;
        let log = match run_epic(&legendary, game, link, &[action]).await {
            Ok(log) => log,
            Err(e) => {
                // A download may have got to the saves here. The ones here
                // are as they were otherwise, so the time still holds.
                if result != CloudSync::Downloaded {
                    write_synced(&game.prefix_path, link, before)?;
                }
                return Err(e);
            }
        };
        epic_transferred(&log).map_err(|e| command_failed(link.store, e))?;
    }
    let now = BTreeMap::from([(String::new(), now_secs() as f64)]);
    write_synced(&game.prefix_path, link, now)?;
    Ok(result)
}
