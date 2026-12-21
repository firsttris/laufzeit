//! Laufzeit updating itself, with Tauri's updater: the release's
//! `latest.json` names the new version and, per package (AppImage, .deb,
//! .rpm), a file signed with the key whose public half is in
//! `tauri.conf.json`. The AppImage replaces its own file; a .deb or .rpm is
//! installed with `pkexec`, which asks for the password. A Flatpak, a build
//! without a package (`tauri dev`) and an AppImage started from somewhere
//! that isn't its file only learn that there's a new version: replacing
//! their binary would fail or hit the wrong file.

use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::commands::games::LaunchingGames;
use crate::env::{self, Env};
use crate::error::AppError;
use crate::host_env::{host_std_command, is_flatpak};
use crate::lock::LockExt;

/// Where every build looks for the latest version: the newest GitHub
/// release's `latest.json`, written by the release workflow.
const MANIFEST_URL: &str =
    "https://github.com/firsttris/laufzeit/releases/latest/download/latest.json";

/// The entry of `latest.json` a build that can't install looks at, just for
/// the version: every release has an AppImage.
const VERSION_ONLY_TARGET: &str = "linux-x86_64-appimage";

/// How this build of Laufzeit can update itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum UpdateMethod {
    /// Replaces the AppImage file it was started from.
    AppImage,
    /// Installs the new .deb or .rpm, after the password prompt.
    Package,
    /// Can't: a Flatpak (updated by `flatpak update` or the software
    /// center), or a build that isn't a package.
    Manual,
}

/// The method for a build with `bundle` as its package type, in an
/// environment `env`.
pub(crate) fn update_method(bundle: Option<BundleType>, env: Env) -> UpdateMethod {
    let set = |key: &str| env(key).is_some_and(|value| !value.is_empty());
    if set("FLATPAK_ID") {
        return UpdateMethod::Manual;
    }
    match bundle {
        // The updater replaces the file `APPIMAGE` names; without it, it
        // would overwrite the running binary inside the mount.
        Some(BundleType::AppImage) if set("APPIMAGE") => UpdateMethod::AppImage,
        Some(BundleType::Deb | BundleType::Rpm) => UpdateMethod::Package,
        _ => UpdateMethod::Manual,
    }
}

fn this_update_method() -> UpdateMethod {
    if is_flatpak() {
        return UpdateMethod::Manual;
    }
    update_method(bundle_type(), &env::process)
}

/// A newer Laufzeit than the running one.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct AppUpdate {
    pub version: String,
    /// What changed, from the release.
    pub notes: Option<String>,
    pub method: UpdateMethod,
}

/// The update `check_app_update` found, for `install_app_update`.
#[derive(Default)]
pub struct PendingAppUpdate(Mutex<Option<Update>>);

/// How far the download of an update got, sent as `app-update-progress`.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct AppUpdateProgress {
    #[cfg_attr(test, ts(type = "number"))]
    pub downloaded: u64,
    /// `None` when the server didn't say.
    #[cfg_attr(test, ts(type = "number | null"))]
    pub total: Option<u64>,
}

fn updater_error(error: tauri_plugin_updater::Error) -> AppError {
    AppError::from(format!("Update failed: {error}"))
}

/// Looks for a newer Laufzeit; `None` when this one is the latest.
#[tauri::command]
pub async fn check_app_update(
    app: AppHandle,
    pending: State<'_, PendingAppUpdate>,
) -> Result<Option<AppUpdate>, AppError> {
    let method = this_update_method();
    let manifest = MANIFEST_URL.parse().map_err(|e| format!("{e}"))?;
    let mut builder = app
        .updater_builder()
        .endpoints(vec![manifest])
        .map_err(updater_error)?;
    if method == UpdateMethod::Manual {
        builder = builder.target(VERSION_ONLY_TARGET);
    }
    let update = builder
        .build()
        .map_err(updater_error)?
        .check()
        .await
        .map_err(updater_error)?;
    let found = update.as_ref().map(|update| AppUpdate {
        version: update.version.clone(),
        notes: update.body.clone(),
        method,
    });
    *pending.0.locked() = update;
    Ok(found)
}

/// Downloads and installs the update `check_app_update` found. It takes
/// effect at the next start (`restart_app`).
#[tauri::command]
pub async fn install_app_update(
    app: AppHandle,
    pending: State<'_, PendingAppUpdate>,
) -> Result<(), AppError> {
    if this_update_method() == UpdateMethod::Manual {
        return Err(AppError::UpdateNotInstallable);
    }
    let Some(update) = pending.0.locked().take() else {
        return Err("No update to install; check for one first"
            .to_string()
            .into());
    };
    let mut downloaded = 0u64;
    let result = update
        .download_and_install(
            |chunk, total| {
                downloaded += chunk as u64;
                let _ = app.emit(
                    "app-update-progress",
                    AppUpdateProgress { downloaded, total },
                );
            },
            || {},
        )
        .await;
    if let Err(error) = result {
        // Kept, so trying again doesn't need another check.
        *pending.0.locked() = Some(update);
        return Err(updater_error(error));
    }
    Ok(())
}

/// The file to start the installed version from: the AppImage's file, else
/// this binary's path (a .deb or .rpm put the new one there).
fn installed_binary() -> Result<PathBuf, String> {
    if let Some(appimage) = std::env::var_os("APPIMAGE").filter(|path| !path.is_empty()) {
        return Ok(PathBuf::from(appimage));
    }
    let exe = std::env::current_exe().map_err(|e| format!("Could not find Laufzeit: {e}"))?;
    // A replaced binary still running shows as `<path> (deleted)`.
    let exe = exe.to_string_lossy();
    Ok(PathBuf::from(
        exe.strip_suffix(" (deleted)").unwrap_or(&exe),
    ))
}

/// Ends Laufzeit and starts the installed version. Refused while a game
/// launches or runs: a new Laufzeit wouldn't know about it, so couldn't end
/// it. The new one starts only once this one has exited, or it would hand
/// its start to this one (one instance only) and quit.
#[tauri::command]
pub fn restart_app(app: AppHandle) -> Result<(), AppError> {
    let active = app.state::<LaunchingGames>().ids().len();
    if active > 0 {
        return Err(AppError::RestartWhileGamesRun);
    }
    let binary = installed_binary()?;
    host_std_command("sh")
        .args([
            "-c",
            r#"while kill -0 "$1" 2>/dev/null; do sleep 0.2; done; exec "$2""#,
            "sh",
            &std::process::id().to_string(),
        ])
        .arg(&binary)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|e| format!("Could not restart Laufzeit: {e}"))?;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests;
