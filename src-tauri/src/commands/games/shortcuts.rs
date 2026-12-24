//! Desktop and menu shortcuts of games, and Laufzeit's own entry for
//! installing a program with it.

use std::fs;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

use super::desktop_entry::{
    applications_directory, desktop_directory, desktop_exec_prefix, desktop_string, own_launch,
    sanitize_filename,
};
use crate::commands::icons::exe_icon_path;
use crate::commands::steamgriddb::{artwork_dir, asset_cache_path, image_extension};
use crate::config::ConfigState;
use crate::env;
use crate::error::AppError;
use crate::host_env::{flatpak_id, host_std_command};
use crate::lock::LockExt;
use crate::models::Game;

/// Resolves the file path a `.desktop` shortcut's `Icon=` should point to.
/// Prefers a chosen SteamGridDB icon (already cached to disk as a real file)
/// over the exe's embedded icon, since it's the higher-quality, user-picked
/// option when both exist.
pub(crate) fn write_shortcut_icon(app: &AppHandle, game: &Game) -> Result<Option<PathBuf>, String> {
    if let Some(icon_url) = &game.steamgriddb_icon_url {
        let ext = image_extension(icon_url);
        let path = asset_cache_path(&artwork_dir(app)?, game.id, "_icon", ext);
        if path.exists() {
            return Ok(Some(path));
        }
    }
    let path = exe_icon_path(app, game.id)?;
    Ok(path.is_file().then_some(path))
}

/// The `.desktop` files in `dir` that start this game, recognized by the
/// `--launch <id>` on their `Exec=` line — which also finds ones from older
/// versions, named after the game alone.
pub(super) fn game_shortcuts(dir: &Path, game_id: Uuid) -> Vec<PathBuf> {
    let launch = format!("--launch {game_id}");
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "desktop"))
        .filter(|path| {
            fs::read_to_string(path).is_ok_and(|contents| {
                contents
                    .lines()
                    .any(|line| line.starts_with("Exec=") && line.contains(&launch))
            })
        })
        .collect()
}

/// Looks up a game by id and writes a `.desktop` file for it into
/// `target_dir`, launching this game directly by re-invoking the app's own
/// executable with `--launch <game-id>` (picked up on startup via
/// `take_pending_launch`). Shared by `create_desktop_shortcut` and
/// `create_menu_shortcut`, which only differ in which directory a `.desktop`
/// file needs to land in to show up.
fn write_game_shortcut(
    app: &AppHandle,
    state: &State<ConfigState>,
    id: &str,
    target_dir: &Path,
) -> Result<(), String> {
    let game_id = Uuid::parse_str(id).map_err(|e| format!("Invalid game id: {e}"))?;
    let game = {
        let config = state.locked();
        config
            .games
            .iter()
            .find(|g| g.id == game_id)
            .cloned()
            .ok_or_else(|| format!("No game with id {id}"))?
    };
    write_shortcut_file(app, &game, target_dir)
}

/// Writes the game's `.desktop` file into `target_dir`, replacing the
/// game's earlier ones there.
fn write_shortcut_file(app: &AppHandle, game: &Game, target_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(target_dir)
        .map_err(|e| format!("Could not access {}: {e}", target_dir.display()))?;

    let icon_path = write_shortcut_icon(app, game)?;
    let launch = own_launch(&env::process)?;

    let mut contents = String::new();
    contents.push_str("[Desktop Entry]\n");
    contents.push_str("Type=Application\n");
    contents.push_str(&format!("Name={}\n", desktop_string(&game.name)));
    contents.push_str(&format!(
        "Exec={} --launch {}\n",
        desktop_exec_prefix(&launch),
        game.id
    ));
    if let Some(icon_path) = &icon_path {
        contents.push_str(&format!(
            "Icon={}\n",
            desktop_string(&icon_path.to_string_lossy())
        ));
    }
    contents.push_str("Terminal=false\n");
    contents.push_str("Categories=Game;\n");

    // The id in the name keeps two games of the same (sanitized) name apart;
    // a shortcut from before a rename, or from an older version named after
    // the game alone, is replaced rather than left behind.
    for old in game_shortcuts(target_dir, game.id) {
        let _ = fs::remove_file(old);
    }
    let short_id = &game.id.simple().to_string()[..8];
    let shortcut_path = target_dir.join(format!(
        "{}-{short_id}.desktop",
        sanitize_filename(&game.name)
    ));
    fs::write(&shortcut_path, contents)
        .map_err(|e| format!("Could not write shortcut file: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&shortcut_path)
            .map_err(|e| format!("Could not read shortcut permissions: {e}"))?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&shortcut_path, perms)
            .map_err(|e| format!("Could not set shortcut permissions: {e}"))?;
    }

    Ok(())
}

/// Whether a game's `.desktop` file starts it through Prefixr, the name
/// Laufzeit had before (see `migration`).
fn calls_prefixr(path: &Path) -> bool {
    fs::read_to_string(path).is_ok_and(|contents| {
        contents
            .lines()
            .any(|line| line.starts_with("Exec=") && crate::migration::mentions_prefixr(line))
    })
}

/// Rewrites the desktop and menu shortcuts that still start a game through
/// Prefixr, so they start it through this Laufzeit. Best-effort, on every
/// start of the window; finds nothing once they're rewritten.
pub fn relink_legacy_shortcuts(app: &AppHandle, games: &[Game]) {
    let dirs = [
        desktop_directory(&env::process),
        applications_directory(&env::process),
    ];
    let mut menu_changed = false;
    for (index, dir) in dirs.iter().enumerate() {
        let Ok(dir) = dir else { continue };
        for game in games {
            let legacy = game_shortcuts(dir, game.id)
                .iter()
                .any(|path| calls_prefixr(path));
            if legacy && write_shortcut_file(app, game, dir).is_ok() {
                menu_changed |= index == 1;
            }
        }
    }
    if let (true, Ok(applications_dir)) = (menu_changed, &dirs[1]) {
        let _ = host_std_command("update-desktop-database")
            .arg(applications_dir)
            .status();
    }
}

/// Creates a `.desktop` shortcut on the user's Desktop that launches this
/// game directly.
#[tauri::command(async)]
pub fn create_desktop_shortcut(
    app: AppHandle,
    state: State<ConfigState>,
    id: String,
) -> Result<(), AppError> {
    let desktop_dir = desktop_directory(&env::process)?;
    write_game_shortcut(&app, &state, &id, &desktop_dir).map_err(AppError::from)
}

/// Creates a `.desktop` entry in the user's XDG applications directory so
/// this game shows up in the desktop environment's start menu / app
/// launcher, mirroring how PortProton offers "Add to Menu" as a choice
/// separate from "Add to Desktop" rather than doing both at once.
/// `update-desktop-database` is nudged afterwards, best-effort, so menus
/// that cache entries (like KDE's) pick up the addition immediately instead
/// of waiting for their own refresh.
#[tauri::command(async)]
pub fn create_menu_shortcut(
    app: AppHandle,
    state: State<ConfigState>,
    id: String,
) -> Result<(), AppError> {
    let applications_dir = applications_directory(&env::process)?;
    write_game_shortcut(&app, &state, &id, &applications_dir)?;
    let _ = host_std_command("update-desktop-database")
        .arg(&applications_dir)
        .status();
    Ok(())
}

/// Bundled at compile time so the install `.desktop` entry always has an
/// icon to point to, regardless of packaging format (see
/// `ensure_install_desktop_entry`).
const APP_ICON_PNG: &[u8] = include_bytes!("../../../icons/128x128.png");

/// MIME types shared-mime-info registers for Windows executables across
/// mainstream distros — matching any of these is what makes a file manager's
/// "Öffnen mit" offer this entry when right-clicking an `.exe`.
const EXE_MIME_TYPES: &str = "application/x-ms-dos-executable;application/x-msdownload;application/vnd.microsoft.portable-executable;";

/// Writes (idempotently overwrites) a second, hidden `.desktop` entry that
/// registers Laufzeit as a handler for Windows executables — this is what
/// makes "Mit Laufzeit installieren" show up when right-clicking an `.exe` in
/// a file manager's "Öffnen mit" menu, the same mechanism PortProton uses for
/// its own "Install with PortProton" entry. `NoDisplay=true` keeps it out of
/// the application menu/launcher, where the main `.desktop` entry (created by
/// the platform installer/bundler) already covers opening Laufzeit itself.
/// Best-effort and re-run on every startup so it self-heals and stays in
/// sync with the app's own executable path (relevant for an AppImage, whose
/// mount path can move between updates).
pub fn ensure_install_desktop_entry(app: &AppHandle) -> Result<(), String> {
    let applications_dir = applications_directory(&env::process)?;
    fs::create_dir_all(&applications_dir)
        .map_err(|e| format!("Could not access {}: {e}", applications_dir.display()))?;

    let icons_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve data directory: {e}"))?
        .join("shortcut-icons");
    fs::create_dir_all(&icons_dir)
        .map_err(|e| format!("Could not create shortcut icons directory: {e}"))?;
    let icon_path = icons_dir.join("laufzeit-install.png");
    fs::write(&icon_path, APP_ICON_PNG)
        .map_err(|e| format!("Could not write install icon: {e}"))?;

    let launch = own_launch(&env::process)?;
    let mut contents = String::new();
    contents.push_str("[Desktop Entry]\n");
    contents.push_str("Type=Application\n");
    // No leading "Mit"/"with": file managers that build their own "Open
    // With %s" wrapper (e.g. GNOME Files) would otherwise double it up into
    // "Mit Mit Laufzeit installieren öffnen" / "Open With Install with
    // Laufzeit". Leaving the verb out of the name lets each file manager
    // compose its own sentence around it, same as every other app's entry.
    contents.push_str("Name=Laufzeit installieren\n");
    contents.push_str("Name[en]=Install Laufzeit\n");
    contents.push_str(&format!(
        "Exec={} --install %f\n",
        desktop_exec_prefix(&launch)
    ));
    contents.push_str(&format!(
        "Icon={}\n",
        desktop_string(&icon_path.to_string_lossy())
    ));
    contents.push_str("Terminal=false\n");
    contents.push_str("NoDisplay=true\n");
    contents.push_str(&format!("MimeType={EXE_MIME_TYPES}\n"));

    // The Flatpak writes into the same folder as a native build (see
    // `host_data_home`); each keeps its own entry.
    let entry_name = match flatpak_id() {
        Some(id) => format!("{id}.install.desktop"),
        None => "com.tristan.laufzeit.install.desktop".to_string(),
    };
    let desktop_path = applications_dir.join(entry_name);
    // Prefixr's entry, from before the rename: it would offer to install
    // with a program that's gone.
    for legacy in [
        format!("{}.install.desktop", crate::migration::LEGACY_IDENTIFIER),
        format!("{}.install.desktop", crate::migration::LEGACY_FLATPAK_ID),
    ] {
        let legacy = applications_dir.join(legacy);
        if calls_prefixr(&legacy) {
            let _ = fs::remove_file(legacy);
        }
    }
    fs::write(&desktop_path, contents)
        .map_err(|e| format!("Could not write install desktop entry: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&desktop_path)
            .map_err(|e| format!("Could not read desktop entry permissions: {e}"))?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&desktop_path, perms)
            .map_err(|e| format!("Could not set desktop entry permissions: {e}"))?;
    }

    let _ = host_std_command("update-desktop-database")
        .arg(&applications_dir)
        .status();

    Ok(())
}
