use reqwest::{RequestBuilder, StatusCode};
use serde::Deserialize;
use tauri::{AppHandle, State};

use crate::error::AppError;

use crate::config::{edit_config, ConfigState};
use crate::lock::LockExt;
use crate::models::GitHubConfig;

fn sanitized_token(token: Option<&str>) -> Option<String> {
    token
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(str::to_string)
}

/// Reads the configured GitHub token, if any, without holding the config
/// lock across an `.await` point (a `std::sync::MutexGuard` isn't `Send`).
/// `None` means "no token configured" — callers should fall back to an
/// unauthenticated request rather than erroring, since GitHub's API accepts
/// those too (just at a much lower rate limit).
pub(crate) fn read_token(state: &State<ConfigState>) -> Option<String> {
    sanitized_token(state.locked().github.token.as_deref())
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct GitHubAsset {
    pub(crate) name: String,
    pub(crate) browser_download_url: String,
    #[serde(default)]
    pub(crate) size: u64,
    /// `sha256:<hex>`, computed by GitHub on upload; missing on releases
    /// older than that.
    #[serde(default)]
    pub(crate) digest: Option<String>,
}

impl GitHubAsset {
    pub(crate) fn sha256(&self) -> Option<&str> {
        self.digest.as_deref()?.strip_prefix("sha256:")
    }
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct GitHubRelease {
    pub(crate) tag_name: String,
    #[serde(default)]
    pub(crate) name: Option<String>,
    #[serde(default)]
    pub(crate) published_at: Option<String>,
    #[serde(default)]
    pub(crate) prerelease: bool,
    pub(crate) assets: Vec<GitHubAsset>,
}

const API: &str = "https://api.github.com";

/// The newest `count` releases of `repo`.
pub(crate) async fn releases(
    repo: &str,
    count: u8,
    token: Option<&str>,
) -> Result<Vec<GitHubRelease>, AppError> {
    let url = format!("{API}/repos/{repo}/releases?per_page={count}");
    api_json(&url, token).await
}

/// The release of `repo` tagged `tag`, or the latest one.
pub(crate) async fn release(
    repo: &str,
    tag: Option<&str>,
    token: Option<&str>,
) -> Result<GitHubRelease, AppError> {
    let which = tag.map_or("latest".to_string(), |tag| format!("tags/{tag}"));
    let url = format!("{API}/repos/{repo}/releases/{which}");
    api_json(&url, token).await
}

/// Asks GitHub's API. The token only raises the rate limit (60 to 5000
/// requests an hour), so without it, or with one that expired, the answer is
/// the same.
async fn api_json<T: serde::de::DeserializeOwned>(
    url: &str,
    token: Option<&str>,
) -> Result<T, AppError> {
    let send = |request: RequestBuilder| async {
        request
            .send()
            .await
            .map_err(|e| format!("Could not reach GitHub: {e}"))
    };
    let request = || crate::http::client().get(url);
    let mut response = match token {
        Some(token) => send(request().bearer_auth(token)).await?,
        None => send(request()).await?,
    };
    if response.status() == StatusCode::UNAUTHORIZED && token.is_some() {
        response = send(request()).await?;
    }
    let status = response.status();
    if !status.is_success() {
        let used_up = response
            .headers()
            .get("x-ratelimit-remaining")
            .is_some_and(|left| left == "0");
        return Err(api_error(status, used_up));
    }
    response
        .json()
        .await
        .map_err(|e| format!("Could not parse GitHub response: {e}").into())
}

/// GitHub refuses with 403 or 429 once the rate limit is `used_up`, and for a
/// while after many requests in a row (429).
fn api_error(status: StatusCode, used_up: bool) -> AppError {
    match status {
        StatusCode::TOO_MANY_REQUESTS => AppError::GitHubRateLimited,
        StatusCode::FORBIDDEN if used_up => AppError::GitHubRateLimited,
        _ => AppError::GitHubApiError {
            status: status.to_string(),
        },
    }
}

#[tauri::command]
pub fn get_github_config(state: State<ConfigState>) -> Result<GitHubConfig, AppError> {
    let config = state.locked();
    Ok(config.github.clone())
}

#[tauri::command(async)]
pub fn save_github_config(app: AppHandle, config: GitHubConfig) -> Result<GitHubConfig, AppError> {
    edit_config(&app, |app_config| {
        app_config.github = config;
        Ok(app_config.github.clone())
    })
}

#[cfg(test)]
mod tests;
