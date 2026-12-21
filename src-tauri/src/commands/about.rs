use tauri::AppHandle;

use crate::error::AppError;
use crate::host_env::xdg_open;

/// The GitHub release of `version`, with what changed in it.
pub(crate) fn release_url(version: &str) -> String {
    format!("https://github.com/firsttris/laufzeit/releases/tag/v{version}")
}

/// Opens the release notes of the running version in the browser.
#[tauri::command]
pub async fn open_release_notes(app: AppHandle) -> Result<(), AppError> {
    let version = app.package_info().version.to_string();
    xdg_open(release_url(&version))
        .await
        .map_err(AppError::from)
}

/// Opens the release notes of `version` (a newer one, for a build that
/// can't update itself) in the browser.
#[tauri::command]
pub async fn open_release_page(version: String) -> Result<(), AppError> {
    if !is_version(&version) {
        return Err(format!("Not a version: {version}").into());
    }
    xdg_open(release_url(&version))
        .await
        .map_err(AppError::from)
}

/// Whether `text` looks like a version (`1.2.3`, `1.2.3-beta.1`): only
/// these go into the release URL.
pub(crate) fn is_version(text: &str) -> bool {
    !text.is_empty()
        && text.starts_with(|c: char| c.is_ascii_digit())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
}

#[cfg(test)]
mod tests;
