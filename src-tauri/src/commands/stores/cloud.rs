//! Cloud saves of Epic and GOG games: the saves in the prefix and the ones
//! at the store kept the same, by Legendary and gogdl.
//!
//! Either side can lose somebody's progress, so this is careful: only for
//! games the user turned it on for, never when both sides changed since the
//! last time (the user picks one then), and with a backup of the saves
//! before the cloud's replace them (see `commands::saves`).
//!
//! When a game was last synced is kept in its prefix. The tools go by that
//! time to tell what's new, and one from another prefix would make the
//! empty folders of a new prefix look like deleted saves.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Output;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use super::{command_failed, epic, install_running, title_of, write_private};
use crate::commands::games::LaunchingGames;
use crate::commands::saves::{back_up_before_change, prefix_is_set_up, user_profile};
use crate::config::{edit_config, ConfigState};
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::{Game, StoreKind, StoreLink};

mod gog_paths;
mod gogdl_saves;
mod legendary_saves;

use gogdl_saves::sync_gog;
use legendary_saves::sync_epic;

const MARKER: &str = "laufzeit-cloud-saves.json";

/// How a sync ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CloudSync {
    UpToDate,
    Uploaded,
    Downloaded,
    /// Both sides changed. Nothing was touched; the user has to pick one.
    Conflict,
}

/// The side whose saves replace the other's, for a conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, clap::ValueEnum)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CloudKeep {
    /// The saves on this computer.
    Local,
    /// The saves at the store.
    Cloud,
}

/// What the window hears of a sync around a launch.
#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
struct CloudSyncPayload {
    id: String,
    result: Option<CloudSync>,
    error: Option<AppError>,
}

/// What a tool found, before anything is overwritten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Found {
    Nothing,
    LocalNewer,
    CloudNewer,
    Both,
}

/// When each of a game's save folders was last synced, by the store's name
/// for the folder (Epic has one, without a name).
type Synced = BTreeMap<String, f64>;

fn read_marker(prefix: &Path) -> BTreeMap<String, Synced> {
    fs::read(prefix.join(MARKER))
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}

fn synced(prefix: &Path, link: &StoreLink) -> Synced {
    read_marker(prefix)
        .remove(&link.app_name)
        .unwrap_or_default()
}

fn write_synced(prefix: &Path, link: &StoreLink, synced: Synced) -> Result<(), String> {
    let mut marker = read_marker(prefix);
    marker.insert(link.app_name.clone(), synced);
    let json = serde_json::to_vec(&marker).unwrap_or_default();
    write_private(&prefix.join(MARKER), &json)
}

/// Makes the next sync of every game in the prefix ask when the saves differ,
/// as the first one does.
pub(crate) fn forget_syncs(prefix: &Path) -> Result<(), String> {
    match fs::remove_file(prefix.join(MARKER)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("Could not forget the last cloud sync: {e}"))
        }
        _ => Ok(()),
    }
}

/// One sync at a time: the tools keep one login file each, and a game's
/// exit may meet the next one's start.
static SYNCING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Brings the saves of a game and its store together. With `keep`, that
/// side's replace the other's, whatever changed.
async fn sync(
    app: &AppHandle,
    game: &Game,
    link: &StoreLink,
    keep: Option<CloudKeep>,
) -> Result<CloudSync, AppError> {
    if !prefix_is_set_up(&game.prefix_path) {
        return Err(AppError::PrefixNotSetUp);
    }
    let _one = SYNCING.lock().await;
    if let Some(app_name) = install_running(app, link.store) {
        return Err(AppError::StoreBusy {
            title: title_of(app, link.store, app_name),
        });
    }
    let back_up =
        |folder: &Path| tokio::task::block_in_place(|| back_up_before_change(app, game, folder));
    match link.store {
        StoreKind::Epic => sync_epic(app, game, link, keep, &back_up).await,
        StoreKind::Gog => sync_gog(app, game, link, keep, &back_up).await,
        StoreKind::Amazon => Err(AppError::CloudSavesUnsupported),
    }
}

type BackUp<'a> = &'a (dyn Fn(&Path) -> Result<(), String> + Sync);

/// What a tool logged, or why it failed.
fn finished(store: StoreKind, output: Output) -> Result<String, AppError> {
    let log = String::from_utf8_lossy(&output.stderr).into_owned();
    if output.status.success() {
        return Ok(log);
    }
    let message =
        epic::error_message(&log).unwrap_or_else(|| format!("It exited with {}", output.status));
    Err(command_failed(store, message))
}

/// Whether syncing `folder` would take in more than a game's saves: all of
/// `Documents`, the game itself, or something above either.
fn too_wide(folder: &Path, prefix: &Path, install_dir: Option<&Path>) -> bool {
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let user = user_profile(&prefix.join("drive_c/users"));
    let folder = real(folder);
    [
        "Documents",
        "Saved Games",
        "AppData/Local",
        "AppData/LocalLow",
        "AppData/Roaming",
    ]
    .iter()
    .map(|dir| user.join(dir))
    .chain(install_dir.map(Path::to_path_buf))
    .any(|wide| real(&wide).starts_with(&folder))
}

/// Syncs a game's saves around its launch, if the user turned that on.
/// Never in the way of the launch: what went wrong is told (the text for
/// the log, an event for the window), and the game starts with the saves
/// that are there.
pub async fn sync_around_launch(app: &AppHandle, game: &Game) -> Option<String> {
    let link = game.store.as_ref().filter(|link| link.cloud_saves)?;
    let (result, error) = match sync(app, game, link, None).await {
        Ok(result) => (Some(result), None),
        Err(error) => (None, Some(error)),
    };
    let note = match (&result, &error) {
        (Some(CloudSync::Conflict), _) => {
            Some("not synced, both sides changed; pick one on the game's page".to_string())
        }
        (_, Some(error)) => Some(format!(
            "not synced: {}",
            error.localized(crate::locale::Locale::En)
        )),
        (Some(result), None) => Some(format!("{result:?}")),
        (None, None) => None,
    };
    let _ = app.emit(
        "cloud-saves-synced",
        CloudSyncPayload {
            id: game.id.to_string(),
            result,
            error,
        },
    );
    note.map(|note| format!("[laufzeit] Cloud saves: {note}\n"))
}

fn store_game(state: &State<'_, ConfigState>, id: &str) -> Result<(Game, StoreLink), AppError> {
    let id = Uuid::parse_str(id).map_err(|e| format!("Invalid game id: {e}"))?;
    let game = state
        .locked()
        .games
        .iter()
        .find(|game| game.id == id)
        .cloned()
        .ok_or_else(|| format!("No game with id {id}"))?;
    let link = game.store.clone().ok_or(AppError::CloudSavesUnsupported)?;
    Ok((game, link))
}

/// Syncs a game's saves now.
#[tauri::command]
pub async fn sync_cloud_saves(
    app: AppHandle,
    state: State<'_, ConfigState>,
    launching: State<'_, LaunchingGames>,
    id: String,
    keep: Option<CloudKeep>,
) -> Result<CloudSync, AppError> {
    let (game, link) = store_game(&state, &id)?;
    let _held = launching.claim(game.id).ok_or(AppError::GameRunning)?;
    sync(&app, &game, &link, keep).await
}

/// Turns the sync before and after each launch on or off.
#[tauri::command(async)]
pub fn set_cloud_saves(app: AppHandle, id: String, on: bool) -> Result<(), AppError> {
    edit_config(&app, |config| {
        let link = config
            .games
            .iter_mut()
            .find(|game| game.id.to_string() == id)
            .and_then(|game| game.store.as_mut())
            .filter(|link| link.store != StoreKind::Amazon)
            .ok_or(AppError::CloudSavesUnsupported)?;
        link.cloud_saves = on;
        Ok(())
    })
}

#[cfg(test)]
mod tests;
