//! What the install dialog starts with: the folder, the prefix and the space
//! there is.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, State};

use super::install::StoreInstallInfo;
use super::library::file_safe;
use super::partial::{partial_file, read_partial};
use super::tools::{data_dir, gogdl, legendary, nile};
use super::{amazon, epic, gog};
use crate::config::ConfigState;
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::{StoreKind, StoresConfig};

/// What the install dialog proposes before it asks anything.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StoreInstallDefaults {
    pub install_dir: String,
    /// Where a new prefix of its own would go.
    pub new_prefix_path: String,
    pub sizes: StoreInstallInfo,
    /// The languages to choose from, and the DLC that can be left out: only
    /// for GOG (see `StoreContent`).
    pub languages: Vec<String>,
    pub dlc: Vec<String>,
}

/// `~/Games/Epic`, `~/Games/GOG` or `~/Games/Amazon`, for a store's first
/// install.
fn default_install_dir(store: StoreKind) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let folder = match store {
        StoreKind::Epic => "Epic",
        StoreKind::Gog => "GOG",
        StoreKind::Amazon => "Amazon",
    };
    Some(PathBuf::from(home).join("Games").join(folder))
}

/// Where a store game's own prefix goes.
pub(super) fn new_prefix_path(
    app: &AppHandle,
    store: StoreKind,
    app_name: &str,
) -> Result<PathBuf, String> {
    Ok(data_dir(app)?
        .join("prefixes")
        .join(format!("{}-{}", store.slug(), file_safe(app_name))))
}

/// Where a game goes unless the user says otherwise: where an unfinished
/// install of it left its files, as it only continues there, or where the
/// store's last game went.
pub(super) fn proposed_install_dir(
    config: &StoresConfig,
    partial: &BTreeMap<String, PathBuf>,
    store: StoreKind,
    app_name: &str,
) -> Option<PathBuf> {
    partial
        .get(app_name)
        .filter(|dir| dir.is_dir())
        .and_then(|dir| dir.parent())
        .or_else(|| config.install_dirs.get(&store).map(PathBuf::as_path))
        .map(Path::to_path_buf)
}

/// What the install dialog starts with: the last install folder, where a
/// new prefix would go, and how big the game is.
#[tauri::command]
pub async fn get_store_install_defaults(
    app: AppHandle,
    state: State<'_, ConfigState>,
    store: StoreKind,
    app_name: String,
) -> Result<StoreInstallDefaults, AppError> {
    let (mut languages, mut dlc) = (Vec::new(), Vec::new());
    let sizes = match store {
        StoreKind::Epic => {
            let legendary = legendary(&app).await?;
            // Sizes are a nice-to-have: without them the dialog still works.
            legendary
                .output(["info", app_name.as_str(), "--json", "--platform", "Windows"])
                .await
                .ok()
                .and_then(|json| epic::parse_install_info(&json).ok())
                .unwrap_or_default()
        }
        StoreKind::Gog => {
            let gogdl = gogdl(&app).await?;
            let info = gogdl.output(gog::info_args(&app_name)).await.ok();
            let plan = info.and_then(|json| gog::parse_info(&json).ok());
            let plan = plan.unwrap_or_default();
            (languages, dlc) = (plan.languages, plan.dlc);
            plan.sizes
        }
        StoreKind::Amazon => {
            let nile = nile(&app).await?;
            nile.output(["install", "--info", "--json", app_name.as_str()])
                .await
                .ok()
                .and_then(|(json, _)| amazon::parse_install_info(&json).ok())
                .unwrap_or_default()
        }
    };
    let partial = read_partial(&partial_file(&app, store)?);
    let install_dir = proposed_install_dir(&state.locked().stores, &partial, store, &app_name)
        .or_else(|| default_install_dir(store))
        .unwrap_or_default();
    Ok(StoreInstallDefaults {
        install_dir: install_dir.to_string_lossy().into_owned(),
        new_prefix_path: new_prefix_path(&app, store, &app_name)?
            .to_string_lossy()
            .into_owned(),
        sizes,
        languages,
        dlc,
    })
}

/// The free space where a folder is, or would be made; `None` if that can't
/// be told.
#[tauri::command(async)]
pub fn free_disk_space(path: PathBuf) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    if !path.is_absolute() {
        return None;
    }
    let existing = path.ancestors().find(|dir| dir.is_dir())?;
    let path = std::ffi::CString::new(existing.as_os_str().as_bytes()).ok()?;
    let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // Fills `stat` when it returns 0.
    let stat = unsafe {
        (libc::statvfs(path.as_ptr(), stat.as_mut_ptr()) == 0).then(|| stat.assume_init())
    }?;
    (stat.f_bavail as u64).checked_mul(stat.f_frsize as u64)
}
