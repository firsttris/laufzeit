//! How a store game starts.

use std::fs;
use std::path::PathBuf;

use tauri::AppHandle;
use uuid::Uuid;

use super::tools::{command_failed, legendary, nile};
use super::{amazon, epic, gog};
use crate::config::{update_config, AppConfig};
use crate::error::AppError;
use crate::models::{StoreKind, StoreLink};

/// How a store game starts, from the store's tool.
#[derive(Debug, Clone, PartialEq)]
pub struct StoreLaunch {
    pub exe_path: PathBuf,
    /// The game's own arguments, before the user's launch arguments.
    pub game_args: Vec<String>,
    /// The account's arguments (tokens), after the user's.
    pub account_args: Vec<String>,
    pub working_dir: PathBuf,
    pub env: Vec<(String, String)>,
}

/// How a store game starts right now. Asks online first (an online game
/// needs fresh tokens on its command line); without a connection, a game
/// that can run offline still starts.
pub async fn launch_command(app: &AppHandle, link: &StoreLink) -> Result<StoreLaunch, AppError> {
    match link.store {
        StoreKind::Epic => {
            let legendary = legendary(app).await?;
            let json = match legendary
                .output(epic::launch_args(&link.app_name, false))
                .await
            {
                Ok(json) => json,
                Err(online) => legendary
                    .output(epic::launch_args(&link.app_name, true))
                    .await
                    .map_err(|_| command_failed(link.store, online))?,
            };
            Ok(epic::parse_launch(&json)?)
        }
        // No tokens: GOG games are DRM-free. The play task comes from the
        // game's own info file, as the Galaxy client reads it.
        StoreKind::Gog => {
            let dir = link
                .install_path
                .as_ref()
                .ok_or_else(|| format!("No install folder known for {}", link.app_name))?;
            let path = gog::info_file(dir, &link.app_name);
            let info = fs::read_to_string(&path)
                .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
            Ok(gog::parse_play_task(&info, dir)?)
        }
        // No tokens either; the game reads its entitlement from the Amazon
        // Games SDK's environment, which Nile names.
        StoreKind::Amazon => {
            let nile = nile(app).await?;
            let (json, stderr) = nile
                .output(amazon::launch_args(&link.app_name))
                .await
                .map_err(|e| command_failed(link.store, e))?;
            let fuel = link
                .install_path
                .as_ref()
                .and_then(|dir| fs::read_to_string(dir.join("fuel.json")).ok())
                .and_then(|raw| amazon::parse_fuel(&raw).ok());
            // A game Nile can't start (not installed, no fuel.json) gets no
            // JSON, only the error it logged.
            amazon::parse_launch(&json, fuel.as_ref()).map_err(|e| {
                command_failed(link.store, amazon::error_message(&stderr).unwrap_or(e))
            })
        }
    }
}

/// Records that a store game's prerequisites ran, so later launches skip
/// them.
pub fn mark_prerequisites_installed(app: &AppHandle, game_id: Uuid) -> Result<(), String> {
    // Through the config as it is on disk: the prerequisites take a while,
    // and a `--run` or command line launch has held its copy since it began.
    update_config(app, |config| {
        mark_installed(config, game_id);
        Ok(())
    })
}

pub(crate) fn mark_installed(config: &mut AppConfig, game_id: Uuid) {
    let link = config
        .games
        .iter_mut()
        .find(|game| game.id == game_id)
        .and_then(|game| game.store.as_mut());
    for prereq in link.into_iter().flat_map(|link| &mut link.prerequisites) {
        prereq.installed = true;
    }
}
