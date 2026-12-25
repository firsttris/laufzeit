//! What of a prefix goes into a backup of saves, the archive's format, and
//! putting one back.

use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub(super) const FORMAT: u32 = 1;
const MANIFEST: &str = "manifest.json";
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;

/// Where saves are in a profile, by the archive's name for the profile. The
/// last ones are what Windows XP called them, which old prefixes still have.
const USER_FOLDERS: [&str; 7] = [
    "Documents",
    "Saved Games",
    "AppData/Local",
    "AppData/LocalLow",
    "AppData/Roaming",
    "My Documents",
    "Application Data",
];
const PUBLIC_FOLDERS: [&str; 1] = ["Documents"];

/// Folders without saves, wherever they are in the profile: caches, crash
/// reports, and what Wine and Windows components keep. Lowercase.
const NOT_SAVES: [&str; 17] = [
    "temp",
    "microsoft",
    "cache",
    "caches",
    "code cache",
    "gpucache",
    "dawncache",
    "shadercache",
    "d3dscache",
    "crashdumps",
    "crashpad",
    "crashes",
    "crashreportclient",
    "inetcache",
    "nvidia",
    "nvidia corporation",
    "webcache",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Manifest {
    pub(super) format: u32,
    /// The game's name, by which a backup is found again after the game was
    /// removed and added anew.
    pub(super) game: String,
    pub(super) created_at: u64,
    pub(super) files: u32,
}

/// A file to back up: where it is, and its name in the archive.
pub(super) struct SaveFile {
    pub(super) path: PathBuf,
    pub(super) name: PathBuf,
}

/// The profile games write to: `steamuser` with every runner Laufzeit
/// starts; a prefix from elsewhere may only have one named after its user.
/// Wine goes on with that one, next to an empty `steamuser` made for it (see
/// `steer_profile_to_steamuser`).
pub(crate) fn user_profile(users: &Path) -> PathBuf {
    let steamuser = users.join("steamuser");
    if fs::read_dir(&steamuser).is_ok_and(|mut entries| entries.next().is_some()) {
        return steamuser;
    }
    fs::read_dir(users)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            name != "public" && name != "steamuser" && !name.starts_with('.')
        })
        .map(|entry| entry.path())
        .min()
        .unwrap_or(steamuser)
}

/// The folders saves are looked for in, with their names in the archive.
pub(super) fn save_folders(prefix: &Path) -> Vec<(PathBuf, PathBuf)> {
    let users = prefix.join("drive_c/users");
    let user = user_profile(&users);
    let of_user = USER_FOLDERS.map(|dir| (user.join(dir), Path::new("user").join(dir)));
    let public = PUBLIC_FOLDERS.map(|dir| {
        (
            users.join("Public").join(dir),
            Path::new("public").join(dir),
        )
    });
    of_user.into_iter().chain(public).collect()
}

/// The user's own folder that a prefix's `Documents` leads to. Saves in there
/// are in no backup.
pub(crate) fn linked_documents(prefix: &Path) -> Option<PathBuf> {
    let user = user_profile(&prefix.join("drive_c/users"));
    let inside = fs::canonicalize(prefix).ok()?;
    ["Documents", "My Documents"]
        .into_iter()
        .filter_map(|name| fs::canonicalize(user.join(name)).ok())
        .find(|target| !target.starts_with(&inside))
}

/// Gives a prefix a `Documents` of its own where Wine just linked it to the
/// user's, as Proton does.
pub(crate) fn unlink_documents(prefix: &Path) -> std::io::Result<()> {
    let user = user_profile(&prefix.join("drive_c/users"));
    let documents = user.join("Documents");
    if documents.is_symlink() && linked_documents(prefix).is_some() {
        fs::remove_file(&documents)?;
        fs::create_dir(&documents)?;
    }
    Ok(())
}

/// Every save file of a prefix. Links aren't followed: they lead to another
/// of these folders, or out of the prefix (Wine links `Documents` to the
/// user's own, everything in which is none of a game's business).
pub(super) fn save_files(prefix: &Path) -> Vec<SaveFile> {
    let mut found = Vec::new();
    for (dir, name) in save_folders(prefix) {
        if !fs::symlink_metadata(&dir).is_ok_and(|meta| meta.is_dir()) {
            continue;
        }
        let mut pending = vec![(dir, name)];
        while let Some((dir, name)) = pending.pop() {
            for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                let file_name = entry.file_name();
                let lower = file_name.to_string_lossy().to_lowercase();
                let next = (entry.path(), name.join(&file_name));
                if kind.is_dir() && !NOT_SAVES.contains(&lower.as_str()) {
                    pending.push(next);
                } else if kind.is_file() && lower != "desktop.ini" {
                    found.push(SaveFile {
                        path: next.0,
                        name: next.1,
                    });
                }
            }
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

pub(super) fn write_archive(
    dest: &Path,
    manifest: &Manifest,
    files: &[SaveFile],
) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("Could not write the backup {}: {e}", dest.display());
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir).map_err(failed)?;
    }
    // Renamed at the end, so one that was cut off is never taken for whole.
    let tmp = dest.with_extension("partial");
    let write = || -> std::io::Result<()> {
        let file = fs::File::create(&tmp)?;
        let mut archive = tar::Builder::new(GzEncoder::new(file, Compression::default()));
        archive.follow_symlinks(false);
        let bytes = serde_json::to_vec_pretty(manifest)?;
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o600);
        header.set_mtime(manifest.created_at);
        header.set_cksum();
        archive.append_data(&mut header, MANIFEST, bytes.as_slice())?;
        for file in files {
            archive.append_path_with_name(&file.path, &file.name)?;
        }
        archive.into_inner()?.finish()?.sync_all()
    };
    write().and_then(|()| fs::rename(&tmp, dest)).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        failed(e)
    })
}

fn open(path: &Path) -> Result<tar::Archive<GzDecoder<fs::File>>, String> {
    let file =
        fs::File::open(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    Ok(tar::Archive::new(GzDecoder::new(file)))
}

/// The manifest is an archive's first entry, so listing stays quick however
/// big the backups are.
pub(super) fn read_manifest(path: &Path) -> Result<Manifest, String> {
    let invalid = || format!("{} is not a backup of saves", path.display());
    let mut archive = open(path)?;
    let first = archive.entries().map_err(|_| invalid())?.next();
    let first = first.ok_or_else(invalid)?.map_err(|_| invalid())?;
    if first.path().map_err(|_| invalid())?.as_ref() != Path::new(MANIFEST) {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    first
        .take(MAX_MANIFEST_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid())?;
    let manifest: Manifest = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    if manifest.format > FORMAT {
        return Err(format!(
            "{} was made by a newer Laufzeit; update Laufzeit to restore it",
            path.display()
        ));
    }
    Ok(manifest)
}

/// Where an archive's file goes in the prefix, or `None` for one that's not
/// in a save folder (a crafted archive's) or would land behind a link.
pub(super) fn target_of(folders: &[(PathBuf, PathBuf)], name: &Path) -> Option<PathBuf> {
    if !name.components().all(|c| matches!(c, Component::Normal(_))) {
        return None;
    }
    let (dir, rest) = folders
        .iter()
        .find_map(|(dir, folder)| Some((dir, name.strip_prefix(folder).ok()?)))?;
    let target = dir.join(rest);
    // From the profile's own folder down; above it the prefix's place is the
    // user's choice.
    let depth = rest.components().count() + 1;
    let linked = target
        .ancestors()
        .skip(1)
        .take(depth)
        .any(|dir| dir.is_symlink());
    (!linked && !rest.as_os_str().is_empty()).then_some(target)
}

/// Deletes a restore's working folder however it ends.
struct Workspace(PathBuf);

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::rename(from, to)
}

/// Puts the saves in `archive` in place of the prefix's. Everything is
/// unpacked inside the prefix first, so what's left is renames, and those
/// are taken back when one fails. Returns how many files are in place.
pub(super) fn put_back(archive: &Path, prefix: &Path, current: &[SaveFile]) -> Result<u32, String> {
    let users = prefix.join("drive_c/users");
    let folders = save_folders(prefix);
    let workspace = Workspace(users.join(format!(".laufzeit-restore-{}", Uuid::new_v4())));
    let (new, old) = (workspace.0.join("new"), workspace.0.join("old"));
    fs::create_dir_all(&new).map_err(|e| format!("Could not create {}: {e}", new.display()))?;

    let unreadable = |e: std::io::Error| format!("Could not read {}: {e}", archive.display());
    let mut arriving = Vec::new();
    for entry in open(archive)?.entries().map_err(unreadable)? {
        let mut entry = entry.map_err(unreadable)?;
        let name = entry.path().map_err(unreadable)?.into_owned();
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let Some(target) = target_of(&folders, &name) else {
            continue;
        };
        entry.unpack_in(&new).map_err(unreadable)?;
        arriving.push((new.join(&name), target));
    }
    if arriving.is_empty() {
        return Err(format!(
            "There are no saves to put back in {}",
            archive.display()
        ));
    }

    let leaving = current
        .iter()
        .map(|file| (file.path.clone(), old.join(&file.name)));
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let count = arriving.len() as u32;
    for (from, to) in leaving.chain(arriving) {
        if let Err(e) = move_file(&from, &to) {
            for (from, to) in moved.iter().rev() {
                let _ = move_file(to, from);
            }
            return Err(format!("Could not put {} in place: {e}", to.display()));
        }
        moved.push((from, to));
    }
    Ok(count)
}
