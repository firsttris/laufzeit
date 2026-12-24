//! Connecting a store and disconnecting it.

use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, State};

use super::amazon::Nile;
use super::gog::Gogdl;
use super::library::{cover_cache_path, library_cache_path, read_library};
use super::running::{install_running, StoreInstalls};
use super::tools::{
    command_failed, gogdl, legendary, legendary_if_installed, nile, nile_config_dir, store_dir,
    tool, write_private,
};
use super::{amazon, epic, gog, helpers, login_window};
use crate::commands::steamgriddb::artwork_dir;
use crate::config::ConfigState;
use crate::error::AppError;
use crate::host_env::xdg_open;
use crate::lock::LockExt;
use crate::models::StoreKind;

/// A store's connection, for the settings page.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StoreAccount {
    pub store: StoreKind,
    /// Logged in with an account.
    pub connected: bool,
    pub account_name: Option<String>,
    /// How many games the last library sync found.
    pub game_count: u32,
    /// The version of the store's tool Laufzeit downloads.
    pub tool_name: String,
    pub tool_version: String,
    /// Where the tool's source is (it's GPL-3.0, like Laufzeit).
    pub tool_source_url: String,
    /// Whether the tool runs on the system's Python 3.
    pub tool_needs_python: bool,
}

/// The login Nile prepared in `open_store_login`, until `connect_store`
/// finishes it.
fn amazon_login_request_file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(store_dir(app, StoreKind::Amazon)?.join("login-request.json"))
}

/// The GOG login's access token, refreshed by gogdl when it expired.
pub(super) async fn gog_credentials(gogdl: &Gogdl) -> Result<gog::Credentials, AppError> {
    let json = gogdl
        .output(["auth"])
        .await
        .map_err(|e| command_failed(StoreKind::Gog, e))?;
    if let Some(credentials) = gog::parse_credentials(&json)? {
        return Ok(credentials);
    }
    // gogdl says the same for a login that expired and for one it couldn't
    // refresh without a connection.
    let has_login = fs::read_to_string(gogdl.auth_file()).is_ok_and(|raw| gog::has_login(&raw));
    if has_login {
        crate::http::client()
            .get("https://auth.gog.com/")
            .send()
            .await
            .map_err(|e| command_failed(StoreKind::Gog, format!("Could not reach GOG: {e}")))?;
    }
    Err(AppError::StoreNotConnected {
        store: StoreKind::Gog.display_name().to_string(),
    })
}

/// The GOG account's name, kept from the login so the settings page needn't
/// reach GOG to show it.
fn gog_account_file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(store_dir(app, StoreKind::Gog)?.join("account.json"))
}

/// A GOG API's JSON, with the login's token.
pub(super) async fn gog_get(url: &str, token: &str) -> Result<String, AppError> {
    let response = crate::http::client()
        .get(url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| command_failed(StoreKind::Gog, format!("Could not reach GOG: {e}")))?;
    let status = response.status();
    if status == reqwest::StatusCode::UNAUTHORIZED {
        return Err(AppError::StoreNotConnected {
            store: StoreKind::Gog.display_name().to_string(),
        });
    }
    if !status.is_success() {
        return Err(command_failed(
            StoreKind::Gog,
            format!("{url} answered {status}"),
        ));
    }
    response
        .text()
        .await
        .map_err(|e| command_failed(StoreKind::Gog, format!("Could not read GOG's answer: {e}")))
}

pub(super) async fn account_name(
    app: &AppHandle,
    store: StoreKind,
) -> Result<Option<String>, AppError> {
    match store {
        StoreKind::Epic => {
            let Some(legendary) = legendary_if_installed(app)? else {
                return Ok(None);
            };
            let json = legendary
                .output(["status", "--json", "--offline"])
                .await
                .map_err(|e| command_failed(store, e))?;
            Ok(epic::account_name(&json)?)
        }
        StoreKind::Gog => {
            let dir = store_dir(app, store)?.join("gogdl");
            let logged_in = helpers::installed(app, &helpers::GOGDL).is_some()
                && fs::read_to_string(dir.join("auth.json")).is_ok_and(|raw| gog::has_login(&raw));
            if !logged_in {
                return Ok(None);
            }
            // The name as GOG had it at the login; the login itself counts.
            let name = fs::read_to_string(gog_account_file(app)?)
                .ok()
                .and_then(|raw| gog::parse_username(&raw))
                .unwrap_or_else(|| store.display_name().to_string());
            Ok(Some(name))
        }
        StoreKind::Amazon => {
            // Read without Nile: after an update to a newer Nile, the login
            // stays valid while the new version isn't downloaded yet.
            let path = amazon::files_dir(&nile_config_dir(app)?).join("current_user.json");
            Ok(fs::read_to_string(path)
                .ok()
                .and_then(|raw| amazon::parse_current_user(&raw)))
        }
    }
}

async fn store_account(app: &AppHandle, store: StoreKind) -> Result<StoreAccount, AppError> {
    let account_name = account_name(app, store).await?;
    let tool = tool(store);
    Ok(StoreAccount {
        store,
        connected: account_name.is_some(),
        account_name,
        game_count: read_library(app, store).len() as u32,
        tool_name: tool.display_name.to_string(),
        tool_version: tool.version.to_string(),
        tool_source_url: tool.source_url.to_string(),
        tool_needs_python: tool.needs_python,
    })
}

#[tauri::command]
pub async fn list_store_accounts(app: AppHandle) -> Result<Vec<StoreAccount>, AppError> {
    let mut accounts = Vec::new();
    for store in StoreKind::ALL {
        accounts.push(store_account(&app, store).await?);
    }
    Ok(accounts)
}

/// The store's login page, with the store's tool downloaded first, so a
/// missing Python shows up now rather than after the user logged in.
pub async fn prepare_store_login(app: &AppHandle, store: StoreKind) -> Result<String, AppError> {
    match store {
        StoreKind::Epic => {
            legendary(app).await?;
            Ok(epic::LOGIN_URL.to_string())
        }
        StoreKind::Gog => {
            gogdl(app).await?;
            Ok(gog::LOGIN_URL.to_string())
        }
        // Amazon's login address is made for this one login (it carries a
        // code challenge), so Nile prepares it, and what `register` needs
        // to finish it later is kept until then.
        StoreKind::Amazon => {
            let nile = nile(app).await?;
            let (json, stderr) = nile
                .output(["auth", "--login", "--non-interactive"])
                .await
                .map_err(|e| command_failed(store, e))?;
            let request = amazon::parse_login_request(&json)
                .map_err(|e| command_failed(store, amazon::error_message(&stderr).unwrap_or(e)))?;
            let path = amazon_login_request_file(app)?;
            write_private(
                &path,
                &serde_json::to_vec(&request).map_err(|e| e.to_string())?,
            )?;
            Ok(request.url)
        }
    }
}

/// Opens the store's login page in the browser.
#[tauri::command]
pub async fn open_store_login(app: AppHandle, store: StoreKind) -> Result<(), AppError> {
    let url = prepare_store_login(&app, store).await?;
    xdg_open(&url).await?;
    Ok(())
}

/// Signs in in a window of Laufzeit's own, which takes the code itself (see
/// `login_window`); `None` when the user closed the window.
#[tauri::command]
pub async fn login_store_in_app(
    app: AppHandle,
    store: StoreKind,
) -> Result<Option<StoreAccount>, AppError> {
    let url = prepare_store_login(&app, store).await?;
    match login_window::sign_in(&app, store, &url).await? {
        Some(code) => connect_store(app, store, code).await.map(Some),
        None => Ok(None),
    }
}

/// Logs in with the code from the store's login page.
#[tauri::command]
pub async fn connect_store(
    app: AppHandle,
    store: StoreKind,
    code: String,
) -> Result<StoreAccount, AppError> {
    match store {
        StoreKind::Epic => {
            let code = epic::auth_code(&code).ok_or(AppError::StoreInvalidAuthCode)?;
            let legendary = legendary(&app).await?;
            // A failed login logs its error but still exits with 0, so the
            // account is read back to tell.
            legendary
                .output(["auth", "--code", code.as_str()])
                .await
                .map_err(|e| command_failed(store, e))?;
        }
        StoreKind::Gog => {
            let code = gog::auth_code(&code).ok_or(AppError::StoreInvalidAuthCode)?;
            let gogdl = gogdl(&app).await?;
            fs::create_dir_all(&gogdl.config_dir)
                .map_err(|e| format!("Could not create {}: {e}", gogdl.config_dir.display()))?;
            let json = gogdl
                .output(["auth", "--code", code.as_str()])
                .await
                .map_err(|e| command_failed(store, e))?;
            let credentials = gog::parse_credentials(&json)?.ok_or(AppError::StoreLoginFailed)?;
            // Only for showing the name: a login without it still works.
            let profile = format!("https://users.gog.com/users/{}", credentials.user_id);
            if let Ok(json) = gog_get(&profile, &credentials.access_token).await {
                let _ = fs::write(gog_account_file(&app)?, json);
            }
        }
        StoreKind::Amazon => {
            let code = amazon::auth_code(&code).ok_or(AppError::StoreInvalidAuthCode)?;
            let request_path = amazon_login_request_file(&app)?;
            // Without the request the code was made for, it's of no use:
            // the login has to start over from the button.
            let request = fs::read(&request_path)
                .ok()
                .and_then(|raw| serde_json::from_slice::<amazon::LoginRequest>(&raw).ok())
                .ok_or(AppError::StoreLoginFailed)?;
            let nile = nile(&app).await?;
            // Nile's exit code says little here: a refused code still runs
            // its library sync, which then crashes (exit 1), and a sync
            // failing after a good login crashes too. Whether the login
            // files exist afterwards is what counts.
            let output = nile
                .command(amazon::register_args(&request, &code))
                .output()
                .await
                .map_err(|e| format!("Could not run Nile: {e}"))?;
            let stderr = String::from_utf8_lossy(&output.stderr);
            let logged_in = fs::read_to_string(nile.files_dir().join("current_user.json"))
                .ok()
                .and_then(|raw| amazon::parse_current_user(&raw))
                .is_some();
            match amazon::register_outcome(logged_in, &stderr) {
                amazon::RegisterOutcome::Connected => {
                    let _ = fs::remove_file(&request_path);
                }
                // A refused code is used up; the next try needs a new login.
                amazon::RegisterOutcome::Refused => {
                    let _ = fs::remove_file(&request_path);
                    return Err(AppError::StoreLoginFailed);
                }
                // Amazon not reached: the same code may still work.
                amazon::RegisterOutcome::Failed(message) => {
                    return Err(command_failed(
                        store,
                        message.unwrap_or_else(|| format!("Nile exited with {}", output.status)),
                    ));
                }
            }
        }
    }
    let account = store_account(&app, store).await?;
    if !account.connected {
        return Err(AppError::StoreLoginFailed);
    }
    Ok(account)
}

/// Logs out and deletes the store's tool and its game list. Games installed
/// from it stay in the library and on disk; starting one connects again
/// first.
#[tauri::command]
pub async fn disconnect_store(
    app: AppHandle,
    state: State<'_, ConfigState>,
    installs: State<'_, StoreInstalls>,
    store: StoreKind,
) -> Result<(), AppError> {
    // An install needs the tool to the end (and the login to download), and
    // the tool would be deleted below while it runs.
    let installing = installs
        .0
        .locked()
        .keys()
        .find(|(s, _)| *s == store)
        .map(|(_, app_name)| app_name.clone());
    if let Some(app_name) = installing.or_else(|| install_running(&app, store)) {
        let title = read_library(&app, store)
            .into_iter()
            .find(|entry| entry.app_name == app_name)
            .map_or(app_name, |entry| entry.title);
        return Err(AppError::StoreBusy { title });
    }
    match store {
        StoreKind::Epic => {
            if let Some(legendary) = legendary_if_installed(&app)? {
                legendary
                    .output(["auth", "--delete"])
                    .await
                    .map_err(|e| command_failed(store, e))?;
            }
        }
        StoreKind::Gog => {
            // gogdl has no logout; its login is just this file.
            let dir = store_dir(&app, store)?;
            let _ = fs::remove_file(dir.join("gogdl").join("auth.json"));
            let _ = fs::remove_file(gog_account_file(&app)?);
        }
        StoreKind::Amazon => {
            // Deregistering the device is a courtesy to Amazon; the login is
            // gone either way, as its files are deleted after.
            let config_dir = nile_config_dir(&app)?;
            if let Some(binary) = helpers::installed(&app, &helpers::NILE) {
                let nile = Nile {
                    binary,
                    config_dir: config_dir.clone(),
                };
                let _ = nile.output(["auth", "--logout"]).await;
            }
            for path in amazon::login_files(&amazon::files_dir(&config_dir)) {
                let _ = fs::remove_file(path);
            }
            let _ = fs::remove_file(amazon_login_request_file(&app)?);
        }
    }
    let entries = read_library(&app, store);
    if let Ok(artwork) = artwork_dir(&app) {
        for entry in &entries {
            if let Some(path) = cover_cache_path(&artwork, store, entry) {
                let _ = fs::remove_file(path);
            }
        }
    }
    if let Ok(dir) = store_dir(&app, store) {
        let _ = fs::remove_file(library_cache_path(&dir));
    }
    // Games installed from the store still start through its tool.
    let still_used = state
        .locked()
        .games
        .iter()
        .any(|game| game.store.as_ref().is_some_and(|link| link.store == store));
    if !still_used {
        helpers::remove(&app, tool(store));
    }
    Ok(())
}
