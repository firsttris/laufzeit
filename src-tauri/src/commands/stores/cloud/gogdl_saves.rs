//! GOG's side of `cloud`: gogdl's `save-sync`, a run per save folder.

use std::fs;

use tauri::AppHandle;

use super::super::gog::Gogdl;
use super::super::tools::tool_output;
use super::super::{command_failed, gog, gogdl};
use super::{finished, gog_paths, synced, write_synced, BackUp, CloudKeep, CloudSync, Found};
use crate::commands::library::now_secs;
use crate::error::AppError;
use crate::models::{Game, StoreLink};

/// How a run of gogdl's `save-sync` went, from its log. It ends with 0 and
/// a new time even after a conflict or a file that failed.
pub(super) fn gog_outcome(log: &str) -> Result<(Found, CloudSync), String> {
    let says = |text: &str| log.contains(text);
    if says("There was an error uploading a file") || says("Downloading file failed") {
        return Err("Not all of the saves could be transferred".to_string());
    }
    Ok(if says("Files in conflict") {
        (Found::Both, CloudSync::Conflict)
    } else if says("newer files in the cloud") {
        (Found::CloudNewer, CloudSync::UpToDate)
    } else if says("newer files locally") {
        (Found::LocalNewer, CloudSync::UpToDate)
    } else if says("Uploading files") || says("No files in cloud, uploading") {
        (Found::Nothing, CloudSync::Uploaded)
    } else if says("Downloading files") || says("No files locally, downloading") {
        (Found::Nothing, CloudSync::Downloaded)
    } else if says("Nothing to do") {
        (Found::Nothing, CloudSync::UpToDate)
    } else {
        return Err("gogdl didn't say how the saves are".to_string());
    })
}

async fn run_gog(
    gogdl: &Gogdl,
    link: &StoreLink,
    folder: &gog_paths::SaveFolder,
    since: f64,
    option: &str,
) -> Result<(Found, CloudSync), AppError> {
    let mut command = gogdl.command(["save-sync"]);
    command
        .arg(&folder.path)
        .arg(&link.app_name)
        .args(["--os", "windows", "--ts"])
        .arg(since.to_string())
        .arg(format!("--name={}", folder.name))
        .arg(option);
    let output = tool_output(&mut command)
        .await
        .map_err(|e| format!("Could not run gogdl: {e}"))?;
    let log = finished(link.store, output)?;
    gog_outcome(&log).map_err(|e| command_failed(link.store, e))
}

pub(super) async fn sync_gog(
    app: &AppHandle,
    game: &Game,
    link: &StoreLink,
    keep: Option<CloudKeep>,
    back_up: BackUp<'_>,
) -> Result<CloudSync, AppError> {
    let install_dir = link
        .install_path
        .as_ref()
        .ok_or_else(|| format!("No install folder known for {}", link.app_name))?;
    let info = fs::read_to_string(gog::info_file(install_dir, &link.app_name))
        .map_err(|e| format!("Could not read the game's goggame info: {e}"))?;
    let client = gog_paths::client_id(&info).ok_or(AppError::CloudSavesUnsupported)?;
    let config = gog_paths::remote_config(&client)
        .await
        .map_err(|e| command_failed(link.store, e))?;
    let folders = gog_paths::save_folders(&config, &client, &game.prefix_path, install_dir)
        .map_err(|e| command_failed(link.store, e))?;
    if folders.is_empty() {
        return Err(AppError::CloudSavesUnsupported);
    }
    let gogdl = gogdl(app).await?;

    let mut times = synced(&game.prefix_path, link);
    let mut result = CloudSync::UpToDate;
    for folder in folders {
        let since = times.get(&folder.name).copied().unwrap_or(0.0);
        let outcome = match keep {
            Some(CloudKeep::Local) => {
                run_gog(&gogdl, link, &folder, since, "--force-upload")
                    .await?
                    .1
            }
            Some(CloudKeep::Cloud) => {
                back_up(&folder.path)?;
                run_gog(&gogdl, link, &folder, since, "--force-download")
                    .await?
                    .1
            }
            None => match run_gog(&gogdl, link, &folder, since, "--skip-download").await? {
                (Found::CloudNewer, _) => {
                    back_up(&folder.path)?;
                    run_gog(&gogdl, link, &folder, since, "--skip-upload")
                        .await?
                        .1
                }
                (_, outcome) => outcome,
            },
        };
        if outcome != CloudSync::Conflict {
            times.insert(folder.name, now_secs() as f64);
            // Kept folder by folder: one that fails doesn't undo the others.
            write_synced(&game.prefix_path, link, times.clone())?;
        }
        result = result.max(outcome);
    }
    Ok(result)
}
