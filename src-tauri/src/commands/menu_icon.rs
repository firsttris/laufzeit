//! Laufzeit's icon in the application menu, where an old one stayed behind.
//!
//! Programs that put an AppImage into the menu (Gear Lever, AppImageLauncher,
//! AM) copy its icon once. An update replaces only the AppImage, so the copy
//! keeps the icon of the version it was made from.

use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::env::Env;
use crate::host_env::{host_data_home, is_flatpak};

/// The SHA-256 of an icon Laufzeit had before, and what it looks like now in
/// the same size.
type Replacement = (&'static str, &'static [u8]);

/// The icons in Laufzeit's packages before 0.3.0. When the icon changes again,
/// add the ones it has now: only a file that is exactly one of these is
/// replaced, never an icon somebody chose.
const REPLACEMENTS: &[Replacement] = &[
    // Up to 0.2.5
    (
        "a86787101bf5a539666fe18358c2d37bee826577a186347ed553c11f71b4cf0e",
        include_bytes!("../../icons/32x32.png"),
    ),
    (
        "427bb11a00495c94ff257cc545ceec8ba0e9495d49aca79a580fbfe837b1a79e",
        include_bytes!("../../icons/128x128.png"),
    ),
    (
        "d2adc58ae6dd0c80872cd98a19d777dce2749b08ffa8b45ea442f54efc68313c",
        include_bytes!("../../icons/128x128@2x.png"),
    ),
    // 0.2.6 to 0.2.9
    (
        "9ec9090dd141391228a9da0229defbaca19328edd80b4b5720514ba8139ce8a2",
        include_bytes!("../../icons/32x32.png"),
    ),
    (
        "caae04c2a7337862b9c3e481529f72afbdc0cfb078f8c51b992dc98706ad8519",
        include_bytes!("../../icons/128x128.png"),
    ),
    (
        "6fce9fa0c7e02d3e27723c9ab970fa1c03a6d6544afc5f498b30c03f81651c15",
        include_bytes!("../../icons/128x128@2x.png"),
    ),
];

/// Far above the size of any of the old icons.
const MAX_ICON_BYTES: u64 = 256 * 1024;

/// Replaces Laufzeit's old icons in the menu. Best-effort, on every start of
/// the window; finds nothing once they're replaced.
pub fn refresh_menu_icons() {
    // Flatpak exports its icon itself, and updates it.
    if is_flatpak() {
        return;
    }
    refresh(
        &crate::env::process,
        Path::new("/usr/local/share"),
        REPLACEMENTS,
    );
}

/// `system`: the data folder for all users that isn't the package manager's;
/// AM puts its menu entries there.
fn refresh(env: Env, system: &Path, replacements: &[Replacement]) {
    let data_dirs: Vec<PathBuf> = host_data_home(env)
        .into_iter()
        .chain([system.to_path_buf()])
        .collect();
    for data_dir in &data_dirs {
        for entry in files_in(&data_dir.join("applications")) {
            let Some(icon) = laufzeit_icon(&entry) else {
                continue;
            };
            for file in icon_files(&icon, &data_dirs) {
                let _ = replace_old_icon(&file, replacements);
            }
        }
    }
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect()
}

/// The `Icon=` of a menu entry that is about Laufzeit.
fn laufzeit_icon(entry: &Path) -> Option<String> {
    if entry.extension()? != "desktop" {
        return None;
    }
    let contents = fs::read_to_string(entry).ok()?;
    if !contents.to_lowercase().contains("laufzeit") {
        return None;
    }
    let icon = contents
        .lines()
        .find_map(|line| line.strip_prefix("Icon="))?;
    Some(icon.trim().to_string())
}

/// The files an `Icon=` stands for: a path, or a name in the icon theme every
/// other one falls back to.
fn icon_files(icon: &str, data_dirs: &[PathBuf]) -> Vec<PathBuf> {
    if icon.starts_with('/') {
        return vec![PathBuf::from(icon)];
    }
    if icon.is_empty() || icon.contains('/') {
        return Vec::new();
    }
    let name = format!("{icon}.png");
    data_dirs
        .iter()
        .flat_map(|data_dir| {
            let icons = data_dir.join("icons");
            files_in(&icons.join("hicolor"))
                .into_iter()
                .map(|size| size.join("apps"))
                .chain([icons])
                .map(|dir| dir.join(&name))
                .collect::<Vec<_>>()
        })
        .filter(|file| file.exists())
        .collect()
}

/// Puts the current icon in the place of `file` if that is an old one.
fn replace_old_icon(file: &Path, replacements: &[Replacement]) -> std::io::Result<()> {
    // The file itself, not a link to it.
    let file = fs::canonicalize(file)?;
    let metadata = fs::metadata(&file)?;
    if !metadata.is_file() || metadata.len() > MAX_ICON_BYTES {
        return Ok(());
    }
    let digest = hex::encode(Sha256::digest(fs::read(&file)?));
    let Some((_, new)) = replacements.iter().find(|(old, _)| *old == digest) else {
        return Ok(());
    };
    // In one step: half an icon would never be recognized again.
    let mut part = file.clone().into_os_string();
    part.push(".laufzeit-new");
    let part = PathBuf::from(part);
    let replaced = fs::write(&part, new)
        .and_then(|()| fs::set_permissions(&part, metadata.permissions()))
        .and_then(|()| fs::rename(&part, &file));
    if replaced.is_err() {
        let _ = fs::remove_file(&part);
        return replaced;
    }
    // Desktops look at the theme folder's time to see that their cache is old.
    if let Some(theme) = file.ancestors().find(|dir| dir.ends_with("icons/hicolor")) {
        fs::File::open(theme)?.set_modified(std::time::SystemTime::now())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
