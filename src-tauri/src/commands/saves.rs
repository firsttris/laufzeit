//! Backups of a game's saves.
//!
//! Windows games keep their saves in the user's profile, which is part of
//! the prefix: `Documents`, `Saved Games` and `AppData`. No game says which
//! folder in there is its own, so a backup holds all of them, less what's
//! known to be caches and Windows' own. With a prefix per game, that's the
//! game's saves and settings; games sharing a prefix share the backup too,
//! and the window says so.
//!
//! Each backup is a `.tar.gz` in `saves/<game id>/` under the data dir.
//! Restoring one puts the files there in place of the ones in the prefix,
//! which are backed up first.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::commands::backup::civil;
use crate::commands::games::{LaunchGuard, LaunchingGames};
use crate::commands::library::now_secs;
use crate::commands::stores::cloud::forget_syncs;
use crate::config::{AppConfig, ConfigState};
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::Game;

mod archive;
pub(crate) use archive::{linked_documents, unlink_documents, user_profile};
use archive::{put_back, read_manifest, save_files, write_archive, Manifest, SaveFile, FORMAT};

/// The backups made before a restore that are kept, per game. The user's own
/// stay until they delete them.
const KEEP_BEFORE_RESTORE: usize = 3;
const BEFORE_RESTORE: &str = "before-restore-";

/// A backup of a game's saves, for the window and the command line.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct SaveBackup {
    pub path: String,
    pub file_name: String,
    /// Seconds since the Unix epoch.
    pub created_at: u64,
    /// Made by itself, right before a restore.
    pub before_restore: bool,
    pub files: u32,
    pub size_bytes: u64,
}

/// A game's save backups, and what to know before making or restoring one.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct SaveBackups {
    /// Newest first.
    pub backups: Vec<SaveBackup>,
    /// The other games in the prefix, whose saves are in the backup too.
    pub shared_with: Vec<String>,
    /// Where the prefix's `Documents` leads, if that's a folder of the user's:
    /// saves in there aren't in the backup.
    pub linked_documents: Option<String>,
}

fn describe(path: &Path) -> Result<SaveBackup, String> {
    let manifest = read_manifest(path)?;
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(SaveBackup {
        path: path.display().to_string(),
        before_restore: file_name.starts_with(BEFORE_RESTORE),
        file_name,
        created_at: manifest.created_at,
        files: manifest.files,
        size_bytes: fs::metadata(path).map_or(0, |meta| meta.len()),
    })
}

/// A free file name for a backup made now.
fn backup_path(dir: &Path, before_restore: bool) -> PathBuf {
    let (year, month, day, hour, minute, second) = civil(now_secs());
    let kind = if before_restore {
        BEFORE_RESTORE
    } else {
        "saves-"
    };
    let name = format!("{kind}{year:04}-{month:02}-{day:02}-{hour:02}{minute:02}{second:02}");
    std::iter::once(String::new())
        .chain((2..).map(|n| format!("-{n}")))
        .map(|suffix| dir.join(format!("{name}{suffix}.tar.gz")))
        .find(|path| !path.exists())
        .expect("some number is free")
}

fn back_up(
    game: &Game,
    files: &[SaveFile],
    dir: &Path,
    before_restore: bool,
) -> Result<SaveBackup, String> {
    let path = backup_path(dir, before_restore);
    let manifest = Manifest {
        format: FORMAT,
        game: game.name.clone(),
        created_at: now_secs(),
        files: files.len() as u32,
    };
    write_archive(&path, &manifest, files)?;
    describe(&path)
}

fn archives(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.to_string_lossy().ends_with(".tar.gz"))
        .collect()
}

/// A game's backups, newest first: its own, and those of a game with the
/// same name that isn't in the library any more.
fn backups_of(saves: &Path, config: &AppConfig, game: &Game) -> Vec<SaveBackup> {
    let known: HashSet<String> = config.games.iter().map(|g| g.id.to_string()).collect();
    let mut backups: Vec<SaveBackup> = archives(&saves.join(game.id.to_string()))
        .iter()
        .filter_map(|path| describe(path).ok())
        .collect();
    for entry in fs::read_dir(saves).into_iter().flatten().flatten() {
        if known.contains(entry.file_name().to_string_lossy().as_ref()) {
            continue;
        }
        backups.extend(
            archives(&entry.path())
                .iter()
                .filter(|path| {
                    read_manifest(path)
                        .is_ok_and(|m| m.game.to_lowercase() == game.name.to_lowercase())
                })
                .filter_map(|path| describe(path).ok()),
        );
    }
    backups.sort_by(|a, b| {
        (b.created_at, &b.file_name, &b.path).cmp(&(a.created_at, &a.file_name, &a.path))
    });
    backups
}

fn prune_before_restore(dir: &Path) {
    let mut old: Vec<SaveBackup> = archives(dir)
        .iter()
        .filter_map(|path| describe(path).ok())
        .filter(|backup| backup.before_restore)
        .collect();
    old.sort_by(|a, b| (b.created_at, &b.file_name).cmp(&(a.created_at, &a.file_name)));
    for backup in old.into_iter().skip(KEEP_BEFORE_RESTORE) {
        let _ = fs::remove_file(backup.path);
    }
}

fn saves_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve data directory: {e}"))?
        .join("saves"))
}

fn find_game(config: &AppConfig, id: &str) -> Result<Game, String> {
    config
        .games
        .iter()
        .find(|game| game.id.to_string() == id)
        .cloned()
        .ok_or_else(|| format!("No game with id {id}"))
}

/// Keeps every game of the prefix from running: a save being written while
/// it's copied is no save.
fn hold_prefix<'a>(
    config: &AppConfig,
    launching: &'a LaunchingGames,
    prefix: &Path,
) -> Result<Vec<LaunchGuard<'a>>, AppError> {
    config
        .games
        .iter()
        .filter(|game| game.prefix_path == prefix)
        .map(|game| {
            launching
                .claim(game.id)
                .ok_or_else(|| AppError::PrefixInUse {
                    game_name: game.name.clone(),
                })
        })
        .collect()
}

/// Whether Wine has made the prefix, so its folders are where they'll stay.
pub(crate) fn prefix_is_set_up(prefix: &Path) -> bool {
    prefix.join("drive_c").is_dir() && prefix.join("user.reg").is_file()
}

/// Backs a game's saves up before those in `folder` are replaced: one of the
/// backups Laufzeit makes by itself. A folder those leave out (in the game's
/// own, or linked out of the prefix) is copied to `replaced/` beside them,
/// in place of the copy before.
pub(crate) fn back_up_before_change(
    app: &AppHandle,
    game: &Game,
    folder: &Path,
) -> Result<(), String> {
    back_up_folder(&saves_dir(app)?.join(game.id.to_string()), game, folder)
}

fn back_up_folder(dir: &Path, game: &Game, folder: &Path) -> Result<(), String> {
    let files = save_files(&game.prefix_path);
    if !files.is_empty() {
        back_up(game, &files, dir, true)?;
        prune_before_restore(dir);
    }
    let backed_up: HashSet<PathBuf> = files
        .iter()
        .filter_map(|file| file.path.canonicalize().ok())
        .collect();
    let left_out: Vec<PathBuf> = files_below(folder)
        .into_iter()
        .filter(|path| {
            !path
                .canonicalize()
                .is_ok_and(|path| backed_up.contains(&path))
        })
        .collect();
    if left_out.is_empty() {
        return Ok(());
    }
    let (copy, origin) = replaced_copy(&dir.join("replaced"), folder);
    let failed = |e: std::io::Error| format!("Could not back up {}: {e}", folder.display());
    if copy.exists() {
        fs::remove_dir_all(&copy).map_err(failed)?;
    }
    fs::create_dir_all(&copy).map_err(failed)?;
    fs::write(origin, folder.as_os_str().as_encoded_bytes()).map_err(failed)?;
    for path in left_out {
        let dest = copy.join(path.strip_prefix(folder).unwrap_or(&path));
        fs::create_dir_all(dest.parent().unwrap_or(&copy)).map_err(failed)?;
        fs::copy(&path, &dest).map_err(failed)?;
    }
    Ok(())
}

/// Where the copy of `folder` goes, and the file beside it that says whose
/// copy it is: a game may have several folders of the same name.
fn replaced_copy(replaced: &Path, folder: &Path) -> (PathBuf, PathBuf) {
    let name = folder.file_name().unwrap_or("saves".as_ref());
    let name = name.to_string_lossy();
    std::iter::once(name.to_string())
        .chain((2..).map(|n| format!("{name}-{n}")))
        .map(|name| (replaced.join(&name), replaced.join(format!("{name}.from"))))
        .find(|(copy, origin)| {
            !copy.exists()
                || fs::read(origin).is_ok_and(|from| from == folder.as_os_str().as_encoded_bytes())
        })
        .expect("some number is free")
}

fn files_below(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => pending.push(entry.path()),
                Ok(kind) if kind.is_file() => found.push(entry.path()),
                _ => {}
            }
        }
    }
    found
}

#[tauri::command(async)]
pub fn list_save_backups(
    app: AppHandle,
    state: State<ConfigState>,
    id: String,
) -> Result<SaveBackups, AppError> {
    let config = state.locked().clone();
    let game = find_game(&config, &id)?;
    Ok(SaveBackups {
        backups: backups_of(&saves_dir(&app)?, &config, &game),
        shared_with: config
            .games
            .iter()
            .filter(|other| other.id != game.id && other.prefix_path == game.prefix_path)
            .map(|other| other.name.clone())
            .collect(),
        linked_documents: linked_documents(&game.prefix_path)
            .map(|path| path.display().to_string()),
    })
}

#[tauri::command(async)]
pub fn back_up_saves(
    app: AppHandle,
    state: State<ConfigState>,
    launching: State<LaunchingGames>,
    id: String,
) -> Result<SaveBackup, AppError> {
    let config = state.locked().clone();
    let game = find_game(&config, &id)?;
    let _held = hold_prefix(&config, &launching, &game.prefix_path)?;
    let files = save_files(&game.prefix_path);
    if files.is_empty() {
        return Err(AppError::NoSaves);
    }
    Ok(back_up(&game, &files, &saves_dir(&app)?.join(&id), false)?)
}

/// Restores a backup, one of the game's or any other file. The saves there
/// are now are backed up first.
#[tauri::command(async)]
pub fn restore_saves(
    app: AppHandle,
    state: State<ConfigState>,
    launching: State<LaunchingGames>,
    id: String,
    path: PathBuf,
) -> Result<u32, AppError> {
    read_manifest(&path)?;
    let config = state.locked().clone();
    let game = find_game(&config, &id)?;
    let _held = hold_prefix(&config, &launching, &game.prefix_path)?;
    if !game.prefix_path.join("drive_c").is_dir() {
        return Err(AppError::PrefixNotSetUp);
    }
    let dir = saves_dir(&app)?.join(&id);
    let current = save_files(&game.prefix_path);
    if !current.is_empty() {
        back_up(&game, &current, &dir, true)?;
    }
    // The saves are older than the last sync now: going by its time, the next
    // one would put the cloud's in their place. Without it, it asks.
    forget_syncs(&game.prefix_path)?;
    let restored = put_back(&path, &game.prefix_path, &current)?;
    // Only now: the one restored may be the oldest of them.
    prune_before_restore(&dir);
    Ok(restored)
}

#[tauri::command(async)]
pub fn delete_save_backup(
    app: AppHandle,
    state: State<ConfigState>,
    id: String,
    path: String,
) -> Result<(), AppError> {
    let config = state.locked().clone();
    let game = find_game(&config, &id)?;
    // Only what the list shows, never any file.
    if !backups_of(&saves_dir(&app)?, &config, &game)
        .iter()
        .any(|backup| backup.path == path)
    {
        return Err(format!("{path} is not a backup of this game").into());
    }
    fs::remove_file(&path).map_err(|e| format!("Could not delete {path}: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests;
