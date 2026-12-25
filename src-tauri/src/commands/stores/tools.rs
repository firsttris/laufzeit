//! The stores' command line tools, set up with folders of their own, and what
//! they leave on disk.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

use tauri::{AppHandle, Manager};

use super::amazon::Nile;
use super::epic::Legendary;
use super::gog::Gogdl;
use super::{amazon, epic, helpers};
use crate::error::AppError;
use crate::models::StoreKind;

pub(super) fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve data directory: {e}"))
}

/// A store's own folder under the data dir: its tool's config and Laufzeit's
/// cache of its library.
///
/// The tools write the store's login there readable for everyone the umask
/// allows, so the folder above them all is this user's only.
pub(super) fn store_dir(app: &AppHandle, store: StoreKind) -> Result<PathBuf, String> {
    let stores = data_dir(app)?.join("stores");
    make_private_dir(&stores);
    Ok(stores.join(store.slug()))
}

/// Creates `dir` for this user only, or takes the access of others away
/// from an existing one. Best-effort: some file systems have no modes.
pub(super) fn make_private_dir(dir: &Path) {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    match fs::metadata(dir) {
        Ok(metadata) if metadata.permissions().mode() & 0o077 != 0 => {
            let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
        }
        Ok(_) => {}
        Err(_) => {
            let _ = fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir);
        }
    }
}

/// Runs a tool to its end, or ends it with everything it started when nobody
/// waits for it any more: one that isn't would go on changing a game's saves
/// while the game is played. The tools unpack themselves and run as a child
/// of what was started, so that alone wouldn't be enough.
pub(super) async fn tool_output(command: &mut tokio::process::Command) -> io::Result<Output> {
    struct Group(Option<u32>);
    impl Drop for Group {
        fn drop(&mut self) {
            if let Some(pid) = self.0 {
                // SAFETY: signals only the group made for the tool, whose
                // leader isn't reaped before this is disarmed.
                unsafe { libc::killpg(pid as libc::pid_t, libc::SIGKILL) };
            }
        }
    }
    let child = command
        .process_group(0)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut group = Group(child.id());
    let output = child.wait_with_output().await;
    group.0 = None;
    output
}

/// The pinned tool a store runs on.
pub(super) fn tool(store: StoreKind) -> &'static helpers::Helper {
    match store {
        StoreKind::Epic => &helpers::LEGENDARY,
        StoreKind::Gog => &helpers::GOGDL,
        StoreKind::Amazon => &helpers::NILE,
    }
}

/// Legendary, downloaded first if needed.
pub(super) async fn legendary(app: &AppHandle) -> Result<Legendary, AppError> {
    let binary = helpers::ensure(app, &helpers::LEGENDARY).await?;
    Ok(Legendary {
        binary,
        config_dir: store_dir(app, StoreKind::Epic)?.join("legendary"),
    })
}

/// Where Legendary keeps what Epic says about a game of the library.
pub fn epic_metadata_file(app: &AppHandle, app_name: &str) -> Option<PathBuf> {
    // It becomes a file name: nothing that leads elsewhere.
    if app_name.contains(['/', '\\']) {
        return None;
    }
    let dir = store_dir(app, StoreKind::Epic).ok()?;
    Some(dir.join(format!("legendary/metadata/{app_name}.json")))
}

/// Legendary if it's downloaded already; a store that was never connected
/// isn't connected, and asking it shouldn't download anything.
pub(super) fn legendary_if_installed(app: &AppHandle) -> Result<Option<Legendary>, String> {
    let Some(binary) = helpers::installed(app, &helpers::LEGENDARY) else {
        return Ok(None);
    };
    Ok(Some(Legendary {
        binary,
        config_dir: store_dir(app, StoreKind::Epic)?.join("legendary"),
    }))
}

/// gogdl, downloaded first if needed.
pub(super) async fn gogdl(app: &AppHandle) -> Result<Gogdl, AppError> {
    let binary = helpers::ensure(app, &helpers::GOGDL).await?;
    Ok(Gogdl {
        binary,
        config_dir: store_dir(app, StoreKind::Gog)?.join("gogdl"),
    })
}

/// Nile's config folder, apart from any Nile or Heroic of the user's.
pub(super) fn nile_config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(store_dir(app, StoreKind::Amazon)?.join("nile-config"))
}

/// Nile, downloaded first if needed.
pub(super) async fn nile(app: &AppHandle) -> Result<Nile, AppError> {
    let binary = helpers::ensure(app, &helpers::NILE).await?;
    Ok(Nile {
        binary,
        config_dir: nile_config_dir(app)?,
    })
}

/// Whether what a tool (or `Could not reach …`, Laufzeit itself) says means
/// that there's no connection to the store.
pub(super) fn unreachable(message: &str) -> bool {
    [
        "Could not reach",
        "HTTP request for login failed",
        "ConnectionError",
        "ConnectTimeout",
        "Max retries exceeded",
        "Failed to establish a new connection",
        "Name or service not known",
        "Temporary failure in name resolution",
        "Network is unreachable",
    ]
    .iter()
    .any(|text| message.contains(text))
}

pub(super) fn command_failed(store: StoreKind, message: String) -> AppError {
    let needs_login = match store {
        StoreKind::Epic => epic::needs_login(&message),
        StoreKind::Gog => false,
        StoreKind::Amazon => amazon::needs_login(&message),
    };
    if needs_login {
        return AppError::StoreNotConnected {
            store: store.display_name().to_string(),
        };
    }
    if unreachable(&message) {
        return AppError::StoreUnreachable {
            store: store.display_name().to_string(),
        };
    }
    AppError::StoreCommandFailed {
        store: store.display_name().to_string(),
        message,
    }
}

/// Writes a file only its owner may read (a login in progress).
pub(super) fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    }
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .and_then(|mut file| file.write_all(bytes))
        .map_err(|e| format!("Could not save {}: {e}", path.display()))
}
