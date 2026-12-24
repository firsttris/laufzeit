//! Installs that were cut off: what they left behind, to go on with or delete.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use super::gog;
use super::library::file_safe;
use super::running::claim_store_install;
use super::tools::{store_dir, write_private};
use super::uninstall::known_prefixes;
use crate::config::{AppConfig, ConfigState};
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::StoreKind;

/// The folders in an install folder.
pub(super) fn subfolders(dir: &Path) -> BTreeSet<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && !path.is_symlink())
        .collect()
}

/// What installs that didn't finish left on the disk, by game: the folder to
/// delete if the user doesn't want to go on with it.
pub(super) fn partial_file(app: &AppHandle, store: StoreKind) -> Result<PathBuf, String> {
    Ok(store_dir(app, store)?.join("partial.json"))
}

pub(super) fn read_partial(path: &Path) -> BTreeMap<String, PathBuf> {
    fs::read(path)
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}

/// `path` with its symlinks followed, as far as it exists.
pub(super) fn resolved(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

const INSTALL_PATH: &str = "Install path: ";

/// Where the game goes, from an install's log: Legendary says it, and for
/// the others `log_install_path` does.
pub(super) fn logged_install_path(log: &str) -> Option<PathBuf> {
    log.lines()
        .find_map(|line| line.split_once(INSTALL_PATH))
        .map(|(_, path)| PathBuf::from(path.trim_end()))
}

pub(super) fn log_install_path(log_path: &Path, folder: &Path) {
    if let Ok(mut log) = fs::OpenOptions::new().append(true).open(log_path) {
        let _ = writeln!(log, "[laufzeit] {INSTALL_PATH}{}", folder.display());
    }
}

/// Notes the folder an install made, for as long as the game isn't
/// installed: `folder`, where the tool put the game, if it (or the one it's
/// in) is new in the install folder. Any other new one is someone else's.
pub(super) fn note_partial(
    partial: &mut BTreeMap<String, PathBuf>,
    app_name: &str,
    folder: Option<&Path>,
    before: &BTreeSet<PathBuf>,
    after: &BTreeSet<PathBuf>,
) {
    let Some(folder) = folder.map(resolved) else {
        return;
    };
    if let Some(dir) = after
        .difference(before)
        .find(|dir| folder.starts_with(resolved(dir)))
    {
        partial.insert(app_name.to_string(), dir.clone());
    }
}

/// Keeps `partial.json` right when an install ends, however it ends.
pub(super) struct PartialInstall<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) key: &'a (StoreKind, String),
    pub(super) install_dir: &'a Path,
    pub(super) log_path: &'a Path,
    pub(super) before: BTreeSet<PathBuf>,
}

impl Drop for PartialInstall<'_> {
    fn drop(&mut self) {
        let (store, app_name) = self.key;
        let Ok(path) = partial_file(self.app, *store) else {
            return;
        };
        let mut partial = read_partial(&path);
        let installed = self
            .app
            .state::<ConfigState>()
            .locked()
            .games
            .iter()
            .filter_map(|game| game.store.as_ref())
            .any(|link| link.store == *store && &link.app_name == app_name);
        if installed {
            partial.remove(app_name);
        } else {
            let after = subfolders(self.install_dir);
            let log = fs::read(self.log_path).unwrap_or_default();
            let folder = logged_install_path(&String::from_utf8_lossy(&log));
            note_partial(
                &mut partial,
                app_name,
                folder.as_deref(),
                &self.before,
                &after,
            );
        }
        let _ = write_private(&path, &serde_json::to_vec(&partial).unwrap_or_default());
    }
}

/// An install that was cancelled or failed, with files left on the disk.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StorePartialInstall {
    pub store: StoreKind,
    pub app_name: String,
    /// The folder the files are in.
    pub path: String,
}

#[tauri::command(async)]
pub fn list_partial_installs(app: AppHandle) -> Vec<StorePartialInstall> {
    let mut all = Vec::new();
    for store in StoreKind::ALL {
        let Ok(path) = partial_file(&app, store) else {
            continue;
        };
        all.extend(
            read_partial(&path)
                .into_iter()
                .filter(|(_, dir)| dir.is_dir())
                .map(|(app_name, dir)| StorePartialInstall {
                    store,
                    app_name,
                    path: dir.display().to_string(),
                }),
        );
    }
    all
}

/// Whether something of the library is in `dir`: a folder a game was added
/// from meanwhile is that game's, and a prefix made in it holds saves.
pub(super) fn in_library(config: &AppConfig, dir: &Path) -> bool {
    let dir = resolved(dir);
    let games = config.games.iter().flat_map(|game| {
        let install_path = game
            .store
            .as_ref()
            .and_then(|link| link.install_path.as_ref());
        std::iter::once(&game.exe_path).chain(install_path)
    });
    games
        .chain(&known_prefixes(config))
        .any(|path| resolved(path).starts_with(&dir))
}

/// Deletes what an unfinished install downloaded.
#[tauri::command]
pub async fn delete_partial_install(
    app: AppHandle,
    state: State<'_, ConfigState>,
    store: StoreKind,
    app_name: String,
) -> Result<(), AppError> {
    // Not while anything of the store installs, here or elsewhere.
    let _lock = claim_store_install(&app, store, &app_name)?;
    let file = partial_file(&app, store)?;
    let mut partial = read_partial(&file);
    let Some(dir) = partial.get(&app_name).cloned() else {
        return Ok(());
    };
    let in_use = in_library(&state.locked(), &dir);
    if in_use {
        return Err(format!("{} belongs to something in the library", dir.display()).into());
    }
    if dir.is_dir() {
        tokio::fs::remove_dir_all(&dir)
            .await
            .map_err(|e| format!("Could not delete {}: {e}", dir.display()))?;
    }
    if store == StoreKind::Gog {
        let manifests = gog::manifests_dir(&store_dir(&app, store)?.join("gogdl"));
        let _ = fs::remove_file(manifests.join(file_safe(&app_name)));
    }
    partial.remove(&app_name);
    write_private(&file, &serde_json::to_vec(&partial).unwrap_or_default())?;
    Ok(())
}
