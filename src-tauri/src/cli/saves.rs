//! `laufzeit game saves …`: back up a game's saves, list the backups and
//! restore one (see `commands::saves`).

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use super::backup::resolve;
use super::cloud_saves::{self, OnOff};
use super::{lookup_game, table, Out};
use crate::commands::saves::{back_up_saves, list_save_backups, restore_saves};
use crate::commands::stores::cloud::CloudKeep;
use crate::error::AppError;

#[derive(clap::Subcommand, Debug)]
pub(super) enum SavesCommand {
    /// List a game's save backups, newest first
    List { game: String },
    /// Back up the saves in the game's prefix
    Backup { game: String },
    /// Put a backup's saves in place of the ones there are now, which are
    /// backed up first: a file, or a number from `game saves list`
    Restore { game: String, backup: String },
    /// Whether the saves are synced with Epic or GOG before and after each
    /// launch
    Cloud { game: String, on: OnOff },
    /// Sync the saves with Epic or GOG now
    Sync {
        game: String,
        /// The side whose saves replace the other's, when both changed
        #[arg(long)]
        keep: Option<CloudKeep>,
    },
}

pub(super) async fn saves_command(
    app: &AppHandle,
    out: Out,
    command: SavesCommand,
) -> Result<(), AppError> {
    match command {
        SavesCommand::Cloud { game, on } => cloud_saves::cloud(app, out, &game, on),
        SavesCommand::Sync { game, keep } => cloud_saves::sync(app, out, &game, keep).await,
        SavesCommand::List { game } => {
            let game = lookup_game(app, &game)?;
            let saves = list_save_backups(app.clone(), app.state(), game.id.to_string())?;
            out.print(&saves, || {
                if saves.backups.is_empty() {
                    return format!("No backups of \"{}\"'s saves yet", game.name);
                }
                let rows: Vec<Vec<String>> = saves
                    .backups
                    .iter()
                    .enumerate()
                    .map(|(i, backup)| {
                        let kind = if backup.before_restore {
                            "before restore"
                        } else {
                            "manual"
                        };
                        vec![
                            (i + 1).to_string(),
                            kind.to_string(),
                            backup.files.to_string(),
                            backup.path.clone(),
                        ]
                    })
                    .collect();
                table(&["#", "KIND", "FILES", "PATH"], &rows)
            })
        }
        SavesCommand::Backup { game } => {
            let game = lookup_game(app, &game)?;
            let id = game.id.to_string();
            let shared = list_save_backups(app.clone(), app.state(), id.clone())?.shared_with;
            if !shared.is_empty() {
                out.note(&format!(
                    "The prefix is shared: the saves of {} are in the backup too.",
                    shared.join(", ")
                ));
            }
            let backup = back_up_saves(app.clone(), app.state(), app.state(), id)?;
            out.print(&backup, || {
                format!("Backed up {} files to {}", backup.files, backup.path)
            })
        }
        SavesCommand::Restore { game, backup } => {
            let game = lookup_game(app, &game)?;
            let id = game.id.to_string();
            let listed: Vec<PathBuf> = list_save_backups(app.clone(), app.state(), id.clone())?
                .backups
                .into_iter()
                .map(|backup| PathBuf::from(backup.path))
                .collect();
            let path = resolve(&backup, &listed)?;
            let files = restore_saves(app.clone(), app.state(), app.state(), id, path)?;
            out.print(&files, || {
                format!(
                    "Restored {files} files. The saves from before are in `laufzeit game saves list` too."
                )
            })
        }
    }
}
