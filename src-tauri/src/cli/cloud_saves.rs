//! `laufzeit game saves cloud|sync`: sync an Epic or GOG game's saves with
//! its store (see `commands::stores::cloud`).

use tauri::{AppHandle, Manager};

use super::{lookup_game, Out};
use crate::commands::stores::cloud::{set_cloud_saves, sync_cloud_saves, CloudKeep, CloudSync};
use crate::error::AppError;

#[derive(clap::ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OnOff {
    On,
    Off,
}

pub(super) fn cloud(app: &AppHandle, out: Out, game: &str, on: OnOff) -> Result<(), AppError> {
    let game = lookup_game(app, game)?;
    let on = on == OnOff::On;
    set_cloud_saves(app.clone(), game.id.to_string(), on)?;
    out.print(&on, || {
        let how = if on {
            "are synced before and after each launch"
        } else {
            "are no longer synced"
        };
        format!("The saves of \"{}\" {how}", game.name)
    })
}

pub(super) fn sync(
    app: &AppHandle,
    out: Out,
    game: &str,
    keep: Option<CloudKeep>,
) -> Result<(), AppError> {
    let game = lookup_game(app, game)?;
    let id = game.id.to_string();
    let result = tauri::async_runtime::block_on(sync_cloud_saves(
        app.clone(),
        app.state(),
        app.state(),
        id,
        keep,
    ))?;
    out.print(&result, || {
        match result {
            CloudSync::UpToDate => "The saves are the same on both sides",
            CloudSync::Uploaded => "Uploaded the saves of this computer",
            CloudSync::Downloaded => {
                "Downloaded the store's saves. The ones from before are in `laufzeit game saves list`"
            }
            CloudSync::Conflict => {
                "Not synced: the saves differ on both sides. Pick one with --keep local or --keep cloud"
            }
        }
        .to_string()
    })
}
