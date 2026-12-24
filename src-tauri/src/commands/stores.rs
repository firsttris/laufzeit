//! Store accounts: games from a connected store show up in the library,
//! can be installed from there, and run like any other game.
//!
//! Laufzeit does the part it is good at — the prefix, the runner, the launch
//! — and leaves the store's own protocol to a command line tool that's made
//! for it (`helpers`): logging in, listing the account's games, downloading
//! and installing them, and the account's arguments every launch of an
//! online game needs. Each store is a module of its own (`epic`, `gog`,
//! `amazon`); what the frontend sees is the same for all of them. Another
//! store would add a `StoreKind` variant, a module next to these and its
//! pinned tool.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use uuid::Uuid;

use crate::commands::games::{remove_game, LaunchingGames};
use crate::commands::icons::{extract_icon_png, save_exe_icon};
use crate::commands::library::{game_key, now_secs};
use crate::commands::logs::{new_log_file, store_log_dir};
use crate::commands::prefixes::{effective_prefix_path, known_prefix};
use crate::commands::steamgriddb::{
    artwork_dir, asset_cache_path, download_image_unchecked, image_extension,
    remove_stale_asset_files,
};
use crate::config::{update_config, AppConfig, ConfigState};
use crate::error::AppError;
use crate::host_env::xdg_open;
use crate::lock::LockExt;
use crate::models::{Game, PrefixInfo, RunnerChoice, StoreKind, StoreLink, StoresConfig};

pub mod amazon;
pub mod cloud;
pub mod epic;
pub mod gog;
pub mod helpers;
pub mod login_window;
pub mod maintain;

use amazon::Nile;
use epic::Legendary;
use gog::Gogdl;

/// A game of a store account, as listed by the store's tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoreLibraryEntry {
    /// The store's id for it.
    pub app_name: String,
    pub title: String,
    /// The store's cover image, if it has one Laufzeit can use.
    #[serde(default)]
    pub cover_url: Option<String>,
}

/// A game of a connected store account, for the library.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StoreGame {
    pub store: StoreKind,
    pub app_name: String,
    pub title: String,
    /// The cached cover file, loaded through the asset protocol.
    pub cover_path: Option<String>,
    /// The library game it was installed as; `None` while not installed.
    pub game_id: Option<String>,
    /// Installed, and the store had a newer version at the last look.
    pub update_available: bool,
}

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

/// Sizes in bytes, as far as the store tells them.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StoreInstallInfo {
    pub download_size: Option<u64>,
    pub disk_size: Option<u64>,
}

/// What the install dialog proposes before it asks anything.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StoreInstallDefaults {
    pub install_dir: String,
    /// Where a new prefix of its own would go.
    pub new_prefix_path: String,
    pub sizes: StoreInstallInfo,
}

/// The choices of the install dialog.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StoreInstallOptions {
    /// The folder the game's own folder is created in.
    pub install_dir: String,
    /// An existing prefix, or `None` for a new one of its own.
    #[serde(default)]
    pub prefix_path: Option<String>,
    pub runner_id: String,
    #[serde(default)]
    pub runner_choice: RunnerChoice,
}

/// How a store game starts, from the store's tool.
#[derive(Debug, Clone, PartialEq)]
pub struct StoreLaunch {
    pub exe_path: PathBuf,
    /// The game's own arguments, before the user's launch arguments.
    pub game_args: Vec<String>,
    /// The account's arguments (tokens), after the user's.
    pub account_args: Vec<String>,
    pub working_dir: PathBuf,
    pub env: Vec<(String, String)>,
}

#[derive(Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StoreInstallFinishedPayload {
    pub store: StoreKind,
    pub app_name: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct StoreInstallProgressPayload {
    pub store: StoreKind,
    pub app_name: String,
    /// 0–100; 0 until the download itself has begun.
    pub percent: f64,
}

/// A running install, so a second one isn't started for the same game and
/// a reloaded window can show the ones still going.
struct ActiveInstall {
    pid: Option<u32>,
    percent: f64,
    cancelled: bool,
}

/// The installs in progress, by store and game, and whether Laufzeit is
/// quitting, from when on none starts. Only changed while the installs are
/// locked.
#[derive(Default)]
pub struct StoreInstalls(
    Mutex<HashMap<(StoreKind, String), ActiveInstall>>,
    AtomicBool,
);

impl StoreInstalls {
    /// How many installs run in this process.
    pub fn count(&self) -> usize {
        self.0.locked().len()
    }

    /// Enters an install. The error is the store's other running one, or
    /// `None` when Laufzeit is quitting.
    fn start(&self, key: &(StoreKind, String)) -> Result<InstallSlot<'_>, Option<String>> {
        let mut active = self.0.locked();
        if self.1.load(Ordering::SeqCst) {
            return Err(None);
        }
        if let Some((_, other)) = active.keys().find(|(store, _)| *store == key.0) {
            return Err(Some(other.clone()));
        }
        active.insert(
            key.clone(),
            ActiveInstall {
                pid: None,
                percent: 0.0,
                cancelled: false,
            },
        );
        Ok(InstallSlot {
            installs: self,
            key: key.clone(),
        })
    }

    /// `start`, with its refusals as errors to show.
    fn enter(
        &self,
        app: &AppHandle,
        key: &(StoreKind, String),
    ) -> Result<InstallSlot<'_>, AppError> {
        self.start(key).map_err(|other| match other {
            Some(other) => AppError::StoreInstallRunning {
                title: title_of(app, key.0, other),
            },
            // Laufzeit is quitting.
            None => AppError::StoreInstallCancelled,
        })
    }

    /// See `end_all_installs`.
    async fn end_all(&self) {
        {
            let mut active = self.0.locked();
            // The window starts the next one waiting as soon as one ends.
            self.1.store(true, Ordering::SeqCst);
            for install in active.values_mut() {
                install.cancelled = true;
                install.stop();
            }
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while !self.0.locked().is_empty() && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        for install in self.0.locked().values() {
            install.signal(libc::SIGKILL);
        }
    }
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve data directory: {e}"))
}

/// A store's own folder under the data dir: its tool's config and Laufzeit's
/// cache of its library.
///
/// The tools write the store's login there readable for everyone the umask
/// allows, so the folder above them all is this user's only.
fn store_dir(app: &AppHandle, store: StoreKind) -> Result<PathBuf, String> {
    let stores = data_dir(app)?.join("stores");
    make_private_dir(&stores);
    Ok(stores.join(store.slug()))
}

/// Creates `dir` for this user only, or takes the access of others away
/// from an existing one. Best-effort: some file systems have no modes.
fn make_private_dir(dir: &Path) {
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

fn library_cache_path(dir: &Path) -> PathBuf {
    dir.join("library.json")
}

/// The pinned tool a store runs on.
fn tool(store: StoreKind) -> &'static helpers::Helper {
    match store {
        StoreKind::Epic => &helpers::LEGENDARY,
        StoreKind::Gog => &helpers::GOGDL,
        StoreKind::Amazon => &helpers::NILE,
    }
}

/// Legendary, downloaded first if needed.
async fn legendary(app: &AppHandle) -> Result<Legendary, AppError> {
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
fn legendary_if_installed(app: &AppHandle) -> Result<Option<Legendary>, String> {
    let Some(binary) = helpers::installed(app, &helpers::LEGENDARY) else {
        return Ok(None);
    };
    Ok(Some(Legendary {
        binary,
        config_dir: store_dir(app, StoreKind::Epic)?.join("legendary"),
    }))
}

/// gogdl, downloaded first if needed.
async fn gogdl(app: &AppHandle) -> Result<Gogdl, AppError> {
    let binary = helpers::ensure(app, &helpers::GOGDL).await?;
    Ok(Gogdl {
        binary,
        config_dir: store_dir(app, StoreKind::Gog)?.join("gogdl"),
    })
}

/// Nile's config folder, apart from any Nile or Heroic of the user's.
fn nile_config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(store_dir(app, StoreKind::Amazon)?.join("nile-config"))
}

/// Nile, downloaded first if needed.
async fn nile(app: &AppHandle) -> Result<Nile, AppError> {
    let binary = helpers::ensure(app, &helpers::NILE).await?;
    Ok(Nile {
        binary,
        config_dir: nile_config_dir(app)?,
    })
}

/// The login Nile prepared in `open_store_login`, until `connect_store`
/// finishes it.
fn amazon_login_request_file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(store_dir(app, StoreKind::Amazon)?.join("login-request.json"))
}

/// The GOG login's access token, refreshed by gogdl when it expired.
async fn gog_credentials(gogdl: &Gogdl) -> Result<gog::Credentials, AppError> {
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
async fn gog_get(url: &str, token: &str) -> Result<String, AppError> {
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

fn command_failed(store: StoreKind, message: String) -> AppError {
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
    AppError::StoreCommandFailed {
        store: store.display_name().to_string(),
        message,
    }
}

/// A name usable in a file name, for a store id that may hold anything.
pub fn file_safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// The cache path of a store game's cover in the artwork folder (which the
/// asset protocol may read), e.g. `store-epic-Fortnite.jpg`.
fn cover_cache_path(
    artwork: &Path,
    store: StoreKind,
    entry: &StoreLibraryEntry,
) -> Option<PathBuf> {
    let url = entry.cover_url.as_ref()?;
    Some(artwork.join(format!(
        "store-{}-{}.{}",
        store.slug(),
        file_safe(&entry.app_name),
        image_extension(url)
    )))
}

fn read_library(app: &AppHandle, store: StoreKind) -> Vec<StoreLibraryEntry> {
    store_dir(app, store)
        .ok()
        .and_then(|dir| fs::read(library_cache_path(&dir)).ok())
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}

/// A store game's title, or its id if the library doesn't know it.
fn title_of(app: &AppHandle, store: StoreKind, app_name: String) -> String {
    read_library(app, store)
        .into_iter()
        .find(|entry| entry.app_name == app_name)
        .map_or(app_name, |entry| entry.title)
}

fn write_library(
    app: &AppHandle,
    store: StoreKind,
    entries: &[StoreLibraryEntry],
) -> Result<(), String> {
    let dir = store_dir(app, store)?;
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let raw = serde_json::to_vec_pretty(entries)
        .map_err(|e| format!("Could not serialize the game list: {e}"))?;
    let path = library_cache_path(&dir);
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, raw)
        .and_then(|()| fs::rename(&tmp, &path))
        .map_err(|e| format!("Could not save the game list: {e}"))
}

/// The library games installed from each store game, by store and id.
fn installed_games(games: &[Game]) -> HashMap<(StoreKind, &str), &Game> {
    games
        .iter()
        .filter_map(|game| {
            let link = game.store.as_ref()?;
            Some(((link.store, link.app_name.as_str()), game))
        })
        .collect()
}

/// A store's games for the library: its cached list, joined with the games
/// installed from it.
pub fn store_games(
    store: StoreKind,
    entries: &[StoreLibraryEntry],
    games: &[Game],
    outdated: &BTreeSet<String>,
    artwork: Option<&Path>,
) -> Vec<StoreGame> {
    let installed = installed_games(games);
    entries
        .iter()
        .map(|entry| StoreGame {
            update_available: outdated.contains(&entry.app_name)
                && installed.contains_key(&(store, entry.app_name.as_str())),
            store,
            app_name: entry.app_name.clone(),
            title: entry.title.clone(),
            cover_path: artwork
                .and_then(|dir| cover_cache_path(dir, store, entry))
                .filter(|path| path.is_file())
                .map(|path| path.to_string_lossy().into_owned()),
            game_id: installed
                .get(&(store, entry.app_name.as_str()))
                .map(|game| game.id.to_string()),
        })
        .collect()
}

#[tauri::command(async)]
pub fn list_store_games(
    app: AppHandle,
    state: State<ConfigState>,
) -> Result<Vec<StoreGame>, AppError> {
    let games = state.locked().games.clone();
    let artwork = artwork_dir(&app).ok();
    Ok(StoreKind::ALL
        .iter()
        .flat_map(|&store| {
            store_games(
                store,
                &read_library(&app, store),
                &games,
                &maintain::outdated(&app, store),
                artwork.as_deref(),
            )
        })
        .collect())
}

async fn account_name(app: &AppHandle, store: StoreKind) -> Result<Option<String>, AppError> {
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

/// How many covers download at once after a sync.
const COVER_DOWNLOADS: usize = 6;

/// Downloads the covers not cached yet. Best-effort: a game without one
/// shows the placeholder.
async fn cache_covers(app: &AppHandle, store: StoreKind, entries: &[StoreLibraryEntry]) {
    let Ok(artwork) = artwork_dir(app) else {
        return;
    };
    if fs::create_dir_all(&artwork).is_err() {
        return;
    }
    let missing: Vec<(String, PathBuf)> = entries
        .iter()
        .filter_map(|entry| {
            let path = cover_cache_path(&artwork, store, entry)?;
            let url = entry.cover_url.clone()?;
            (!path.is_file()).then_some((url, path))
        })
        .collect();
    stream::iter(missing)
        .for_each_concurrent(COVER_DOWNLOADS, |(url, path)| async move {
            if !cover_url_allowed(store, &url) {
                return;
            }
            if let Ok(bytes) = download_image_unchecked(&url).await {
                let tmp = path.with_extension("part");
                if fs::write(&tmp, bytes).is_ok() {
                    let _ = fs::rename(&tmp, &path);
                }
            }
        })
        .await;
}

fn cover_url_allowed(store: StoreKind, url: &str) -> bool {
    match store {
        StoreKind::Epic => epic::is_epic_image_url(url),
        StoreKind::Gog => gog::is_gog_image_url(url),
        StoreKind::Amazon => amazon::is_amazon_image_url(url),
    }
}

/// Fetches the account's game list from the store and caches it, with
/// the covers.
#[tauri::command]
pub async fn sync_store_library(
    app: AppHandle,
    state: State<'_, ConfigState>,
    store: StoreKind,
) -> Result<Vec<StoreGame>, AppError> {
    let entries = fetch_library(&app, store).await.inspect_err(|error| {
        // Nile keeps a login Amazon no longer accepts, which would go on
        // showing as connected.
        if matches!(error, AppError::StoreNotConnected { .. }) && store == StoreKind::Amazon {
            if let Ok(dir) = nile_config_dir(&app) {
                for file in amazon::login_files(&amazon::files_dir(&dir)) {
                    let _ = fs::remove_file(file);
                }
            }
        }
    })?;
    write_library(&app, store, &entries)?;
    cache_covers(&app, store, &entries).await;
    let games = state.locked().games.clone();
    Ok(store_games(
        store,
        &entries,
        &games,
        &maintain::outdated(&app, store),
        artwork_dir(&app).ok().as_deref(),
    ))
}

/// The account's games as the store has them now.
async fn fetch_library(
    app: &AppHandle,
    store: StoreKind,
) -> Result<Vec<StoreLibraryEntry>, AppError> {
    Ok(match store {
        StoreKind::Epic => {
            let legendary = legendary(app).await?;
            let json = legendary
                .output(epic::library_args())
                .await
                .map_err(|e| command_failed(store, e))?;
            epic::parse_library(&json)?
        }
        StoreKind::Gog => gog_library(app).await?,
        StoreKind::Amazon => {
            let nile = nile(app).await?;
            let (_, stderr) = nile
                .output(amazon::library_sync_args())
                .await
                .map_err(|e| command_failed(store, e))?;
            // Nile logs a failed login but exits with 0, and leaves the list
            // of the last sync in place.
            if let Some(message) = amazon::error_message(&stderr) {
                if amazon::needs_login(&message) {
                    return Err(command_failed(store, message));
                }
            }
            match fs::read_to_string(nile.files_dir().join("library.json")) {
                Ok(json) => amazon::parse_library(&json)?,
                // Nile logs a failed sync but exits with 0.
                Err(_) => match amazon::error_message(&stderr) {
                    Some(message) => return Err(command_failed(store, message)),
                    None => Vec::new(),
                },
            }
        }
    })
}

/// How many games' details are fetched from GOG at once during a sync.
const GOG_LOOKUPS: usize = 8;

/// The GOG account's games: the ids from Galaxy's library, page by page,
/// then each one's title and cover from GOG's game database. A game known
/// from the last sync isn't looked up again; one whose details can't be had
/// is left out until the next sync.
async fn gog_library(app: &AppHandle) -> Result<Vec<StoreLibraryEntry>, AppError> {
    let gogdl = gogdl(app).await?;
    let credentials = gog_credentials(&gogdl).await?;
    let mut ids = Vec::new();
    let mut page_token: Option<String> = None;
    loop {
        let mut url = reqwest::Url::parse(&format!(
            "https://galaxy-library.gog.com/users/{}/releases",
            credentials.user_id
        ))
        .map_err(|e| e.to_string())?;
        if let Some(token) = &page_token {
            url.query_pairs_mut().append_pair("page_token", token);
        }
        let json = gog_get(url.as_str(), &credentials.access_token).await?;
        let (page_ids, next) = gog::parse_library_page(&json)?;
        ids.extend(page_ids);
        match next {
            // A token that comes back again would loop forever.
            Some(next) if page_token.as_ref() != Some(&next) => page_token = Some(next),
            _ => break,
        }
    }
    ids.sort();
    ids.dedup();
    let token = credentials.access_token.as_str();
    let (mut entries, unknown) = split_known(read_library(app, StoreKind::Gog), ids);
    let found: Vec<StoreLibraryEntry> = stream::iter(unknown)
        .map(|id| async move {
            let url = format!("https://gamesdb.gog.com/platforms/gog/external_releases/{id}");
            let json = gog_get(&url, token).await.ok()?;
            gog::parse_gamesdb(&json)
        })
        .buffer_unordered(GOG_LOOKUPS)
        .filter_map(|entry| async move { entry })
        .collect()
        .await;
    entries.extend(found);
    entries.sort_by_key(|entry| entry.title.to_lowercase());
    Ok(entries)
}

/// The cached entries the account still has, and the ids to look up: those
/// not cached, or cached without a cover.
fn split_known(
    cached: Vec<StoreLibraryEntry>,
    mut ids: Vec<String>,
) -> (Vec<StoreLibraryEntry>, Vec<String>) {
    let known: Vec<StoreLibraryEntry> = cached
        .into_iter()
        .filter(|entry| entry.cover_url.is_some() && ids.contains(&entry.app_name))
        .collect();
    ids.retain(|id| !known.iter().any(|entry| &entry.app_name == id));
    (known, ids)
}

/// `~/Games/Epic`, `~/Games/GOG` or `~/Games/Amazon`, for a store's first
/// install.
fn default_install_dir(store: StoreKind) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let folder = match store {
        StoreKind::Epic => "Epic",
        StoreKind::Gog => "GOG",
        StoreKind::Amazon => "Amazon",
    };
    Some(PathBuf::from(home).join("Games").join(folder))
}

/// Where a store game's own prefix goes.
fn new_prefix_path(app: &AppHandle, store: StoreKind, app_name: &str) -> Result<PathBuf, String> {
    Ok(data_dir(app)?
        .join("prefixes")
        .join(format!("{}-{}", store.slug(), file_safe(app_name))))
}

/// Where a game goes unless the user says otherwise: where an unfinished
/// install of it left its files, as it only continues there, or where the
/// store's last game went.
fn proposed_install_dir(
    config: &StoresConfig,
    partial: &BTreeMap<String, PathBuf>,
    store: StoreKind,
    app_name: &str,
) -> Option<PathBuf> {
    partial
        .get(app_name)
        .filter(|dir| dir.is_dir())
        .and_then(|dir| dir.parent())
        .or_else(|| config.install_dirs.get(&store).map(PathBuf::as_path))
        .map(Path::to_path_buf)
}

/// What the install dialog starts with: the last install folder, where a
/// new prefix would go, and how big the game is.
#[tauri::command]
pub async fn get_store_install_defaults(
    app: AppHandle,
    state: State<'_, ConfigState>,
    store: StoreKind,
    app_name: String,
) -> Result<StoreInstallDefaults, AppError> {
    let sizes = match store {
        StoreKind::Epic => {
            let legendary = legendary(&app).await?;
            // Sizes are a nice-to-have: without them the dialog still works.
            legendary
                .output(["info", app_name.as_str(), "--json", "--platform", "Windows"])
                .await
                .ok()
                .and_then(|json| epic::parse_install_info(&json).ok())
                .unwrap_or_default()
        }
        StoreKind::Gog => {
            let gogdl = gogdl(&app).await?;
            gogdl
                .output(gog::info_args(&app_name))
                .await
                .ok()
                .and_then(|json| gog::parse_info(&json).ok())
                .map(|plan| plan.sizes)
                .unwrap_or_default()
        }
        StoreKind::Amazon => {
            let nile = nile(&app).await?;
            nile.output(["install", "--info", "--json", app_name.as_str()])
                .await
                .ok()
                .and_then(|(json, _)| amazon::parse_install_info(&json).ok())
                .unwrap_or_default()
        }
    };
    let partial = read_partial(&partial_file(&app, store)?);
    let install_dir = proposed_install_dir(&state.locked().stores, &partial, store, &app_name)
        .or_else(|| default_install_dir(store))
        .unwrap_or_default();
    Ok(StoreInstallDefaults {
        install_dir: install_dir.to_string_lossy().into_owned(),
        new_prefix_path: new_prefix_path(&app, store, &app_name)?
            .to_string_lossy()
            .into_owned(),
        sizes,
    })
}

#[tauri::command]
pub fn list_store_installs(installs: State<StoreInstalls>) -> Vec<StoreInstallProgressPayload> {
    installs
        .0
        .locked()
        .iter()
        .map(|((store, app_name), install)| StoreInstallProgressPayload {
            store: *store,
            app_name: app_name.clone(),
            percent: install.percent,
        })
        .collect()
}

/// Stops an install. What was downloaded stays, and installing again
/// continues from there.
#[tauri::command]
pub fn cancel_store_install(
    installs: State<StoreInstalls>,
    store: StoreKind,
    app_name: String,
) -> Result<(), AppError> {
    let mut installs = installs.0.locked();
    let Some(install) = installs.get_mut(&(store, app_name)) else {
        return Ok(());
    };
    install.cancelled = true;
    install.stop();
    Ok(())
}

/// Stops every install and waits until its tool is gone, so none goes on
/// downloading without a Laufzeit. Bounded: quitting doesn't wait for a tool
/// that hangs, it's killed.
pub async fn end_all_installs(app: &AppHandle) {
    app.state::<StoreInstalls>().end_all().await;
}

impl ActiveInstall {
    fn stop(&self) {
        self.signal(libc::SIGTERM);
    }

    /// The tool runs in a process group of its own (see `run_install`), which
    /// includes its download workers.
    fn signal(&self, signal: libc::c_int) {
        if let Some(pid) = self.pid {
            unsafe {
                libc::kill(-(pid as libc::pid_t), signal);
            }
        }
    }
}

/// Takes `install` out of `StoreInstalls` when the install ends, however
/// it ends.
struct InstallSlot<'a> {
    installs: &'a StoreInstalls,
    key: (StoreKind, String),
}

impl Drop for InstallSlot<'_> {
    fn drop(&mut self) {
        self.installs.0.locked().remove(&self.key);
    }
}

/// How often progress goes to the frontend at most.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

/// Copies a tool's output into its log, line by line, reporting progress
/// lines on the way.
async fn follow_output(
    output: impl AsyncRead + Unpin,
    log: Arc<Mutex<fs::File>>,
    on_progress: impl Fn(f64),
) {
    use std::io::Write;
    let mut output = BufReader::new(output);
    let mut bytes = Vec::new();
    // Not `lines`, which ends at the first one that isn't UTF-8: the tool
    // would then write to a closed pipe.
    while let Ok(chunk) = output.fill_buf().await {
        if chunk.is_empty() {
            break;
        }
        // A line that a tool rewrites in place ends with a `\r`.
        let end = chunk.iter().position(|byte| matches!(byte, b'\r' | b'\n'));
        let read = end.map_or(chunk.len(), |at| at + 1);
        let rewritten = end.is_some_and(|at| chunk[at] == b'\r');
        bytes.extend_from_slice(&chunk[..read]);
        output.consume(read);
        if end.is_none() {
            continue;
        }
        let line = String::from_utf8_lossy(&bytes);
        let line = line.trim_end_matches(['\r', '\n']);
        let progress = epic::parse_progress(line);
        // Only its last state goes into the log; and a `\r` in any other
        // line is part of it.
        if rewritten && progress.is_none() {
            continue;
        }
        if !rewritten {
            let _ = writeln!(log.locked(), "{line}");
        }
        if let Some(percent) = progress {
            on_progress(percent);
        }
        bytes.clear();
    }
    if !bytes.is_empty() {
        let _ = writeln!(
            log.locked(),
            "{}",
            String::from_utf8_lossy(&bytes).trim_end()
        );
    }
}

/// The prefix a store game is installed into: the one picked, or a new one
/// of its own, which is added to the prefix list.
fn install_prefix(
    app: &AppHandle,
    state: &State<'_, ConfigState>,
    store: StoreKind,
    app_name: &str,
    picked: Option<&str>,
) -> Result<PathBuf, AppError> {
    if let Some(path) = picked.filter(|path| !path.trim().is_empty()) {
        return Ok(known_prefix(&state.locked(), path)?);
    }
    let path = effective_prefix_path(&new_prefix_path(app, store, app_name)?);
    fs::create_dir_all(&path).map_err(|e| format!("Could not create prefix directory: {e}"))?;
    if !state
        .locked()
        .prefixes
        .iter()
        .any(|prefix| prefix.path == path)
    {
        // An install takes minutes; the config may have changed meanwhile.
        update_config(app, |config| {
            if !config.prefixes.iter().any(|prefix| prefix.path == path) {
                config.prefixes.push(PrefixInfo { path: path.clone() });
            }
            Ok(())
        })?;
    }
    Ok(path)
}

/// Adds an installed store game to the library, unless a game from the
/// same store entry got there meanwhile (installed by another Laufzeit).
pub(crate) fn add_installed(config: &mut AppConfig, game: &Game) -> Result<(), String> {
    if let Some(link) = &game.store {
        if installed_games(&config.games).contains_key(&(link.store, link.app_name.as_str())) {
            return Err(format!("{} is in the library already", game.name));
        }
    }
    config.games.push(game.clone());
    config.library.record_added(&game_key(game), now_secs());
    Ok(())
}

fn install_lock_path(app: &AppHandle, store: StoreKind) -> Result<PathBuf, String> {
    Ok(store_dir(app, store)?.join("install.lock"))
}

fn open_install_lock(path: &Path) -> Result<fs::File, String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    }
    fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("Could not open {}: {e}", path.display()))
}

/// Takes a store's install lock for `app_name`, held until the returned
/// file is dropped (or the process ends, however it ends).
pub(crate) fn claim_install_lock(
    path: &Path,
    app_name: &str,
) -> Result<Result<fs::File, String>, String> {
    let mut file = open_install_lock(path)?;
    match file.try_lock() {
        Ok(()) => {
            // Who holds it, for the others' messages.
            let _ = file.set_len(0);
            let _ = file.write_all(app_name.as_bytes());
            Ok(Ok(file))
        }
        Err(fs::TryLockError::WouldBlock) => Ok(Err(fs::read_to_string(path).unwrap_or_default())),
        Err(fs::TryLockError::Error(e)) => Err(format!("Could not lock {}: {e}", path.display())),
    }
}

fn claim_store_install(
    app: &AppHandle,
    store: StoreKind,
    app_name: &str,
) -> Result<fs::File, AppError> {
    match claim_install_lock(&install_lock_path(app, store)?, app_name)? {
        Ok(file) => Ok(file),
        Err(other) => Err(AppError::StoreInstallRunning {
            title: title_of(app, store, other),
        }),
    }
}

/// Refuses a launch while the game's files change: its update or repair, here
/// or in another Laufzeit.
pub fn ensure_not_changing(app: &AppHandle, link: &StoreLink) -> Result<(), AppError> {
    match install_running(app, link.store) {
        Some(app_name) if app_name == link.app_name => Err(AppError::StoreBusy {
            title: title_of(app, link.store, app_name),
        }),
        _ => Ok(()),
    }
}

/// The game being installed, updated or repaired from this store, here or
/// in another Laufzeit, if one is.
fn install_running(app: &AppHandle, store: StoreKind) -> Option<String> {
    let path = install_lock_path(app, store).ok()?;
    if !path.exists() {
        return None;
    }
    claim_install_lock(&path, "").ok()?.err()
}

/// Puts the store's cover in place as the game's own (see
/// `steamgriddb::Slot::Cover`), so the card keeps it after the install.
fn adopt_cover(app: &AppHandle, store: StoreKind, entry: &StoreLibraryEntry, game: &mut Game) {
    let Ok(artwork) = artwork_dir(app) else {
        return;
    };
    let (Some(url), Some(cached)) = (&entry.cover_url, cover_cache_path(&artwork, store, entry))
    else {
        return;
    };
    if !cached.is_file() || remove_stale_asset_files(&artwork, game.id, "").is_err() {
        return;
    }
    let target = asset_cache_path(&artwork, game.id, "", image_extension(url));
    if fs::copy(&cached, &target).is_ok() {
        game.cover_url = Some(url.clone());
    }
}

/// Downloads and installs a store game and adds it to the library. Progress
/// goes out as `store-install-progress` events; the tool's output goes to a
/// log under `logs/stores/`. One install at a time per store: the tools
/// refuse a second while one runs.
#[tauri::command]
pub async fn install_store_game(
    app: AppHandle,
    state: State<'_, ConfigState>,
    installs: State<'_, StoreInstalls>,
    store: StoreKind,
    app_name: String,
    options: StoreInstallOptions,
) -> Result<Game, AppError> {
    let result = install(&app, &state, &installs, store, &app_name, options).await;
    // However it ended: a window that reloaded meanwhile only knows the
    // install from its progress events, and learns of the end from this.
    // Not for one that was refused since another runs: that may be the very
    // same game's.
    if !matches!(result, Err(AppError::StoreInstallRunning { .. })) {
        let _ = app.emit(
            "store-install-finished",
            StoreInstallFinishedPayload {
                store,
                app_name: app_name.clone(),
            },
        );
    }
    result
}

async fn install(
    app: &AppHandle,
    state: &State<'_, ConfigState>,
    installs: &State<'_, StoreInstalls>,
    store: StoreKind,
    app_name: &str,
    options: StoreInstallOptions,
) -> Result<Game, AppError> {
    let app_name = app_name.to_string();
    let entry = read_library(app, store)
        .into_iter()
        .find(|entry| entry.app_name == app_name)
        .ok_or_else(|| format!("{app_name} is not in the {} library", store.display_name()))?;
    if installed_games(&state.locked().games).contains_key(&(store, app_name.as_str())) {
        return Err(AppError::StoreGameAlreadyInstalled { title: entry.title });
    }
    if options.runner_id.trim().is_empty() {
        return Err("No runner chosen".to_string().into());
    }

    let key = (store, app_name.clone());
    let _slot = installs.enter(app, &key)?;
    // The window and the command line each only know their own installs;
    // this lock is what keeps them from running two of a store's at once.
    let _store_lock = claim_store_install(app, store, &app_name)?;

    // A picked prefix is checked now; a new one is only made once the game
    // is installed, so a failed or cancelled install leaves no unused
    // prefix behind.
    if let Some(picked) = options
        .prefix_path
        .as_deref()
        .filter(|p| !p.trim().is_empty())
    {
        known_prefix(&state.locked(), picked)?;
    }
    let install_dir = PathBuf::from(options.install_dir.trim());
    if !install_dir.is_absolute() {
        return Err(format!("Not an absolute folder: {}", install_dir.display()).into());
    }
    fs::create_dir_all(&install_dir)
        .map_err(|e| format!("Could not create {}: {e}", install_dir.display()))?;
    if state.locked().stores.install_dirs.get(&store) != Some(&install_dir) {
        // Through the config as it is on disk: the command line's copy is
        // from its start, which looking up the defaults may be a while ago.
        let dir = install_dir.clone();
        tokio::task::block_in_place(|| {
            update_config(app, |config| {
                config.stores.install_dirs.insert(store, dir);
                Ok(())
            })
        })?;
    }

    let emit = |percent: f64| {
        let _ = app.emit(
            "store-install-progress",
            StoreInstallProgressPayload {
                store,
                app_name: app_name.clone(),
                percent,
            },
        );
    };
    emit(0.0);
    let log_path = new_log_file(&store_log_dir(app, store.slug(), &app_name)?)?;
    let _partial = PartialInstall {
        app,
        key: &key,
        install_dir: &install_dir,
        log_path: &log_path,
        before: subfolders(&install_dir),
    };

    let installed = match store {
        StoreKind::Epic => {
            let legendary = legendary(app).await?;
            forget_missing_epic(&legendary, &app_name).await;
            run_install(
                legendary.command(epic::install_args(&app_name, &install_dir)),
                "Legendary",
                &log_path,
                installs,
                &key,
                &emit,
            )
            .await?;
            epic_installed(&legendary, &app_name, &log_path).await?
        }
        StoreKind::Gog => {
            install_gog(
                app,
                &app_name,
                &install_dir,
                &log_path,
                installs,
                &key,
                &emit,
            )
            .await?
        }
        StoreKind::Amazon => {
            let folder = install_dir.join(amazon::folder_name(&entry.title));
            log_install_path(&log_path, &folder);
            install_amazon(
                app,
                &app_name,
                &install_dir,
                &log_path,
                installs,
                &key,
                &emit,
            )
            .await?
        }
    };

    let prefix_path = install_prefix(app, state, store, &app_name, options.prefix_path.as_deref())?;
    let id = Uuid::new_v4();
    let exe_path = installed.exe_path.clone();
    let icon = save_exe_icon(app, id, extract_icon_png(&exe_path).as_deref());
    let mut game = Game {
        id,
        name: entry.title.clone(),
        exe_path,
        prefix_path,
        runner_id: options.runner_id,
        runner_choice: options.runner_choice,
        env_vars: Default::default(),
        launch_args: String::new(),
        notes: String::new(),
        icon,
        steamgriddb_id: None,
        cover_grid_id: None,
        cover_url: None,
        steamgriddb_icon_grid_id: None,
        steamgriddb_icon_url: None,
        artwork: Default::default(),
        umu_id: None,
        umu_store: None,
        overrides: Default::default(),
        store: Some(StoreLink {
            store,
            app_name: app_name.clone(),
            install_path: Some(installed.install_path.clone()),
            prerequisites: installed
                .prerequisites
                .into_iter()
                .filter(|prereq| !prereq.installed)
                .collect(),
            cloud_saves: false,
        }),
    };
    adopt_cover(app, store, &entry, &mut game);

    tokio::task::block_in_place(|| update_config(app, |config| add_installed(config, &game)))?;
    emit(100.0);
    Ok(game)
}

/// The game Legendary just installed or updated.
async fn epic_installed(
    legendary: &Legendary,
    app_name: &str,
    log_path: &Path,
) -> Result<epic::InstalledGame, AppError> {
    let json = legendary
        .output(["list-installed", "--json"])
        .await
        .map_err(|e| command_failed(StoreKind::Epic, e))?;
    // Legendary also exits with 0 when it gave up on an install (not enough
    // disk space, say), having logged why.
    epic::parse_installed(&json, app_name)?.ok_or_else(|| {
        install_failed(
            StoreKind::Epic,
            log_path,
            format!("{app_name} is not installed after the install finished"),
        )
    })
}

/// Installs a GOG game: what it needs is looked up first (its folder, its
/// redistributables), then gogdl downloads the game and the
/// redistributables, whose installers run in the prefix on the first start.
async fn install_gog(
    app: &AppHandle,
    app_name: &str,
    install_dir: &Path,
    log_path: &Path,
    installs: &StoreInstalls,
    key: &(StoreKind, String),
    emit: &(dyn Fn(f64) + Sync),
) -> Result<epic::InstalledGame, AppError> {
    let gogdl = gogdl(app).await?;
    let plan = gog_plan(&gogdl, app_name).await?;
    if plan.folder_name.trim().is_empty() {
        return Err(command_failed(
            StoreKind::Gog,
            format!("gogdl named no install folder for {app_name}"),
        ));
    }
    // With the manifest of an earlier install that's gone from the disk,
    // gogdl only downloads what changed since then.
    if !gog::info_file(&install_dir.join(&plan.folder_name), app_name).is_file() {
        let manifests = gog::manifests_dir(&gogdl.config_dir);
        let _ = fs::remove_file(manifests.join(file_safe(app_name)));
    }
    log_install_path(log_path, &install_dir.join(&plan.folder_name));
    run_install(
        gogdl.command(gog::download_args(app_name, install_dir)),
        "gogdl",
        log_path,
        installs,
        key,
        emit,
    )
    .await?;
    let game_dir = install_dir.join(&plan.folder_name);
    gog_finish(
        app, &gogdl, app_name, &game_dir, &plan, log_path, installs, key,
    )
    .await
}

async fn gog_plan(gogdl: &Gogdl, app_name: &str) -> Result<gog::InstallPlan, AppError> {
    Ok(gog::parse_info(
        &gogdl
            .output(gog::info_args(app_name))
            .await
            .map_err(|e| command_failed(StoreKind::Gog, e))?,
    )?)
}

/// The game gogdl just updated or repaired in `game_dir`.
async fn gog_installed(
    app: &AppHandle,
    gogdl: &Gogdl,
    app_name: &str,
    game_dir: &Path,
    log_path: &Path,
    installs: &StoreInstalls,
    key: &(StoreKind, String),
) -> Result<epic::InstalledGame, AppError> {
    let plan = gog_plan(gogdl, app_name).await?;
    gog_finish(
        app, gogdl, app_name, game_dir, &plan, log_path, installs, key,
    )
    .await
}

/// What a GOG game's folder holds once its download is done, with the
/// redistributables it needs downloaded too.
#[allow(clippy::too_many_arguments)]
async fn gog_finish(
    app: &AppHandle,
    gogdl: &Gogdl,
    app_name: &str,
    game_dir: &Path,
    plan: &gog::InstallPlan,
    log_path: &Path,
    installs: &StoreInstalls,
    key: &(StoreKind, String),
) -> Result<epic::InstalledGame, AppError> {
    let info_path = gog::info_file(game_dir, app_name);
    // gogdl also ends with 0 when it stopped early (cancelled from the
    // outside, say); a finished install has the game's info file.
    let info = fs::read_to_string(&info_path).map_err(|_| {
        install_failed(
            StoreKind::Gog,
            log_path,
            format!("{} is missing after the install", info_path.display()),
        )
    })?;
    let launch = gog::parse_play_task(&info, game_dir)?;

    // The shared redistributables (Visual C++, DirectX, …) go into one folder
    // for every GOG game; their installers run in each game's prefix.
    let mut prerequisites = Vec::new();
    if !plan.dependencies.is_empty() {
        let redist_dir = store_dir(app, StoreKind::Gog)?.join("redist");
        // gogdl deletes what it downloaded before for ids it isn't asked
        // for again, so it gets every id any installed game needed.
        let ids_file = redist_dir.join("laufzeit-ids.json");
        // Or the list Prefixr, the name Laufzeit had before, kept.
        let mut ids: Vec<String> = fs::read(&ids_file)
            .or_else(|_| fs::read(redist_dir.join("prefixr-ids.json")))
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_default();
        ids.extend(plan.dependencies.iter().cloned());
        ids.sort();
        ids.dedup();
        let result = run_install(
            gogdl.command(gog::redist_args(&ids, &redist_dir)),
            "gogdl",
            log_path,
            installs,
            key,
            // A second run through 0 to 100 would look like starting over.
            &|_| {},
        )
        .await;
        if matches!(result, Err(AppError::StoreInstallCancelled)) {
            return Err(AppError::StoreInstallCancelled);
        }
        if result.is_ok() {
            let _ = fs::create_dir_all(&redist_dir);
            let _ = fs::write(&ids_file, serde_json::to_vec(&ids).unwrap_or_default());
        }
        let manifest = fs::read_to_string(redist_dir.join(gog::REDIST_MANIFEST));
        match (result, manifest) {
            (Ok(_), Ok(manifest)) => {
                prerequisites = gog::redist_installers(&manifest, &plan.dependencies, &redist_dir)?;
            }
            // The game is installed; without them it often runs all the
            // same, and the log says what's missing.
            (result, _) => {
                use std::io::Write;
                let reason = result.err().map_or_else(
                    || "no manifest".to_string(),
                    |e| e.localized(crate::locale::Locale::En),
                );
                if let Ok(mut log) = fs::OpenOptions::new().append(true).open(log_path) {
                    let _ = writeln!(log, "[laufzeit] Redistributables not downloaded: {reason}");
                }
            }
        }
    }
    // Cancelled while the redistributables downloaded: the game stays on
    // disk (installing again continues from it) but isn't added.
    ensure_not_cancelled(installs, key)?;
    Ok(epic::InstalledGame {
        install_path: game_dir.to_path_buf(),
        exe_path: launch.exe_path,
        prerequisites,
    })
}

/// Installs an Amazon game; what it starts and what to install first are in
/// its `fuel.json`.
async fn install_amazon(
    app: &AppHandle,
    app_name: &str,
    install_dir: &Path,
    log_path: &Path,
    installs: &StoreInstalls,
    key: &(StoreKind, String),
    emit: &(dyn Fn(f64) + Sync),
) -> Result<epic::InstalledGame, AppError> {
    let nile = nile(app).await?;
    forget_missing_amazon(&nile, app_name).await;
    run_install(
        nile.command(amazon::install_args(app_name, install_dir)),
        "Nile",
        log_path,
        installs,
        key,
        emit,
    )
    .await?;
    amazon_installed(&nile, app_name, log_path)
}

/// The game Nile just installed or updated.
fn amazon_installed(
    nile: &Nile,
    app_name: &str,
    log_path: &Path,
) -> Result<epic::InstalledGame, AppError> {
    // Nile also exits with 0 when it gave up (not enough disk space, say);
    // a finished install is listed in its `installed.json`.
    let installed = fs::read_to_string(nile.files_dir().join("installed.json"))
        .ok()
        .and_then(|json| amazon::parse_installed(&json, app_name).ok().flatten());
    let Some(game_dir) = installed else {
        return Err(install_failed(
            StoreKind::Amazon,
            log_path,
            format!("{app_name} is not installed after the install finished"),
        ));
    };
    let fuel_path = game_dir.join("fuel.json");
    let fuel = fs::read_to_string(&fuel_path)
        .map_err(|e| format!("Could not read {}: {e}", fuel_path.display()))
        .and_then(|raw| amazon::parse_fuel(&raw))?;
    let exe_path = amazon::fuel_exe(&fuel, &game_dir)
        .ok_or_else(|| format!("{} names no executable", fuel_path.display()))?;
    Ok(epic::InstalledGame {
        install_path: game_dir,
        exe_path,
        prerequisites: amazon::post_install(&fuel),
    })
}

/// Makes Legendary forget a game whose files are gone: deleted by hand, or on
/// a drive that isn't connected, and then only removed from the library.
/// It would take it for installed and up to date, and download nothing.
async fn forget_missing_epic(legendary: &Legendary, app_name: &str) {
    let installed = legendary
        .output(["list-installed", "--json"])
        .await
        .ok()
        .and_then(|json| epic::parse_installed(&json, app_name).ok().flatten());
    if installed.is_some_and(|game| !game.exe_path.is_file()) {
        let _ = legendary
            .output(["-y", "uninstall", app_name, "--keep-files"])
            .await;
    }
}

/// The same for Nile, whose uninstall skips files that aren't there.
async fn forget_missing_amazon(nile: &Nile, app_name: &str) {
    let installed = fs::read_to_string(nile.files_dir().join("installed.json"))
        .ok()
        .and_then(|json| amazon::parse_installed(&json, app_name).ok().flatten());
    if installed.is_some_and(|dir| !dir.is_dir()) {
        let _ = nile.output(["uninstall", app_name]).await;
    }
}

/// Runs a store tool's install, its output into the log and its progress
/// to `emit`.
async fn run_install(
    mut command: tokio::process::Command,
    tool_name: &str,
    log_path: &Path,
    installs: &StoreInstalls,
    key: &(StoreKind, String),
    emit: &(dyn Fn(f64) + Sync),
) -> Result<(), AppError> {
    let log = fs::OpenOptions::new()
        .append(true)
        .open(log_path)
        .map_err(|e| format!("Could not open log file: {e}"))?;
    let log = Arc::new(Mutex::new(log));
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Its own process group, so cancelling stops its download workers
        // along with it.
        .process_group(0)
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("Could not start {tool_name}: {e}"))?;
    if let Some(install) = installs.0.locked().get_mut(key) {
        install.pid = child.id();
        // Cancelled before there was a process to stop (while the tool
        // looked the game up, say): stopped right away, as a cancel would.
        if install.cancelled {
            install.stop();
        }
    }

    let last_emit = Mutex::new(None::<Instant>);
    let on_progress = |percent: f64| {
        if let Some(install) = installs.0.locked().get_mut(key) {
            // The redistributables' own run doesn't start over.
            install.percent = install.percent.max(percent);
        }
        let mut last = last_emit.locked();
        if last.is_none_or(|at| at.elapsed() >= PROGRESS_INTERVAL) {
            *last = Some(Instant::now());
            emit(percent);
        }
    };
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");
    futures_util::future::join(
        follow_output(stdout, log.clone(), &on_progress),
        follow_output(stderr, log.clone(), &on_progress),
    )
    .await;
    let status = child
        .wait()
        .await
        .map_err(|e| format!("{tool_name} failed: {e}"))?;
    // Its number may go to any other process now.
    if let Some(install) = installs.0.locked().get_mut(key) {
        install.pid = None;
    }

    ensure_not_cancelled(installs, key)?;
    if !status.success() {
        return Err(install_failed(
            key.0,
            log_path,
            format!("{tool_name} exited with {status}"),
        ));
    }
    Ok(())
}

/// `StoreInstallCancelled` once the install was cancelled, for the steps
/// after the download that no process of its own stands for.
fn ensure_not_cancelled(
    installs: &StoreInstalls,
    key: &(StoreKind, String),
) -> Result<(), AppError> {
    if installs.0.locked().get(key).is_some_and(|i| i.cancelled) {
        return Err(AppError::StoreInstallCancelled);
    }
    Ok(())
}

/// Whether an install ended for want of space, by what the tools print then:
/// Legendary, gogdl and Nile check before they start, and any of them can
/// run into it on the way.
fn disk_full(log: &str) -> bool {
    [
        "Not enough available disk space",
        "Not enough disk space",
        "Not enough space available",
        "No space left on device",
        "Disk quota exceeded",
    ]
    .iter()
    .any(|text| log.contains(text))
}

/// The folders in an install folder.
fn subfolders(dir: &Path) -> BTreeSet<PathBuf> {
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
fn partial_file(app: &AppHandle, store: StoreKind) -> Result<PathBuf, String> {
    Ok(store_dir(app, store)?.join("partial.json"))
}

fn read_partial(path: &Path) -> BTreeMap<String, PathBuf> {
    fs::read(path)
        .ok()
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}

/// `path` with its symlinks followed, as far as it exists.
fn resolved(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

const INSTALL_PATH: &str = "Install path: ";

/// Where the game goes, from an install's log: Legendary says it, and for
/// the others `log_install_path` does.
fn logged_install_path(log: &str) -> Option<PathBuf> {
    log.lines()
        .find_map(|line| line.split_once(INSTALL_PATH))
        .map(|(_, path)| PathBuf::from(path.trim_end()))
}

fn log_install_path(log_path: &Path, folder: &Path) {
    if let Ok(mut log) = fs::OpenOptions::new().append(true).open(log_path) {
        let _ = writeln!(log, "[laufzeit] {INSTALL_PATH}{}", folder.display());
    }
}

/// Notes the folder an install made, for as long as the game isn't
/// installed: `folder`, where the tool put the game, if it (or the one it's
/// in) is new in the install folder. Any other new one is someone else's.
fn note_partial(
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
struct PartialInstall<'a> {
    app: &'a AppHandle,
    key: &'a (StoreKind, String),
    install_dir: &'a Path,
    log_path: &'a Path,
    before: BTreeSet<PathBuf>,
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
fn in_library(config: &AppConfig, dir: &Path) -> bool {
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

/// The free space where a folder is, or would be made; `None` if that can't
/// be told.
#[tauri::command(async)]
pub fn free_disk_space(path: PathBuf) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    if !path.is_absolute() {
        return None;
    }
    let existing = path.ancestors().find(|dir| dir.is_dir())?;
    let path = std::ffi::CString::new(existing.as_os_str().as_bytes()).ok()?;
    let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // Fills `stat` when it returns 0.
    let stat = unsafe {
        (libc::statvfs(path.as_ptr(), stat.as_mut_ptr()) == 0).then(|| stat.assume_init())
    }?;
    (stat.f_bavail as u64).checked_mul(stat.f_frsize as u64)
}

/// An install that failed, with the error the tool logged (or `fallback`)
/// and the log to read the rest in.
fn install_failed(store: StoreKind, log_path: &Path, fallback: String) -> AppError {
    let log_text = fs::read(log_path).unwrap_or_default();
    let log_text = String::from_utf8_lossy(&log_text);
    if disk_full(&log_text) {
        return AppError::StoreDiskFull {
            path: log_path.display().to_string(),
        };
    }
    // Legendary and gogdl log `[cli] ERROR: …`, Nile `ERROR [CLI]: …`.
    let logged = match store {
        StoreKind::Epic | StoreKind::Gog => epic::error_message(&log_text),
        StoreKind::Amazon => amazon::error_message(&log_text),
    };
    AppError::StoreInstallFailed {
        message: logged.unwrap_or(fallback),
        log_path: log_path.display().to_string(),
    }
}

/// Uninstalls a store game: its files through the store's tool, then the
/// game from the library, as `remove_game` removes any other. With
/// `keep_files` it only leaves the library.
#[tauri::command]
pub async fn uninstall_store_game(
    app: AppHandle,
    state: State<'_, ConfigState>,
    launching: State<'_, LaunchingGames>,
    id: String,
    keep_files: Option<bool>,
) -> Result<(), AppError> {
    let game_id = Uuid::parse_str(&id).map_err(|e| format!("Invalid game id: {e}"))?;
    let link = state
        .locked()
        .games
        .iter()
        .find(|game| game.id == game_id)
        .ok_or_else(|| format!("No game with id {id}"))?
        .store
        .clone();
    let link = link.filter(|_| keep_files != Some(true));
    let Some(link) = link else {
        return tokio::task::block_in_place(|| remove_game(app.clone(), launching, id));
    };
    // On a drive that isn't connected, the tools would forget the game and
    // leave its files behind.
    if let Some(dir) = link.install_path.as_ref().filter(|dir| !dir.is_dir()) {
        return Err(AppError::StoreFilesMissing {
            path: dir.display().to_string(),
        });
    }
    {
        // Not while it runs; released again before `remove_game` claims it.
        let Some(_guard) = launching.claim(game_id) else {
            return Err(AppError::GameRunning);
        };
        match link.store {
            StoreKind::Epic => {
                let legendary = legendary(&app).await?;
                let output = legendary
                    .command([
                        "-y",
                        "uninstall",
                        link.app_name.as_str(),
                        "--skip-uninstaller",
                    ])
                    .output()
                    .await
                    .map_err(|e| format!("Could not run Legendary: {e}"))?;
                // Legendary exits with 0 whether it uninstalled or not (it
                // can't while another of its commands holds its lock), so
                // its list of installed games tells. A game it no longer
                // lists (deleted by hand, say) leaves the library all the
                // same.
                let installed = legendary
                    .output(["list-installed", "--json"])
                    .await
                    .map_err(|e| command_failed(link.store, e))?;
                if epic::parse_installed(&installed, &link.app_name)?.is_some() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    let message = epic::error_message(&stderr).unwrap_or_else(|| {
                        format!("{} is still installed after the uninstall", link.app_name)
                    });
                    return Err(command_failed(link.store, message));
                }
            }
            StoreKind::Gog => {
                // gogdl has no uninstall: the game's folder goes, once it's
                // certain to be that game's (its info file is in it).
                if let Some(dir) = &link.install_path {
                    let info = gog::info_file(dir, &link.app_name);
                    if !info.is_file() {
                        return Err(AppError::StoreFilesMissing {
                            path: info.display().to_string(),
                        });
                    }
                    let prefixes = known_prefixes(&state.locked());
                    delete_game_dir(dir, &info, &prefixes)
                        .map_err(|e| format!("Could not delete {}: {e}", dir.display()))?;
                }
                if let Ok(dir) = store_dir(&app, StoreKind::Gog) {
                    let manifests = gog::manifests_dir(&dir.join("gogdl"));
                    let _ = fs::remove_file(manifests.join(file_safe(&link.app_name)));
                }
            }
            StoreKind::Amazon => {
                let nile = nile(&app).await?;
                // Nile deletes the files its manifest lists. A game it no
                // longer knows (removed by hand) just leaves the library.
                let known = fs::read_to_string(nile.files_dir().join("installed.json"))
                    .ok()
                    .and_then(|json| amazon::parse_installed(&json, &link.app_name).ok())
                    .flatten()
                    .is_some();
                if known {
                    let (_, stderr) = nile
                        .output(["uninstall", link.app_name.as_str()])
                        .await
                        .map_err(|e| command_failed(link.store, e))?;
                    if let Some(message) = amazon::error_message(&stderr) {
                        return Err(command_failed(link.store, message));
                    }
                }
            }
        }
    }
    // Taken only now: deleting the files can take minutes, and the window
    // doesn't wait for the lock. The game leaves the config as it is now.
    tokio::task::block_in_place(|| remove_game(app.clone(), launching, id))
}

/// Every prefix of the list or of a game.
fn known_prefixes(config: &AppConfig) -> Vec<PathBuf> {
    let listed = config.prefixes.iter().map(|prefix| &prefix.path);
    let used = config.games.iter().map(|game| &game.prefix_path);
    listed.chain(used).cloned().collect()
}

/// Deletes a game's folder, the file that tells whose it is last: if
/// something can't be deleted, uninstalling again still knows the folder.
/// What has one of `prefixes` in it stays: an uninstall keeps prefixes.
fn delete_game_dir(dir: &Path, info: &Path, prefixes: &[PathBuf]) -> std::io::Result<()> {
    let prefixes: Vec<PathBuf> = prefixes.iter().map(|path| resolved(path)).collect();
    if prefixes.contains(&resolved(dir)) {
        return Err(std::io::Error::other("it's a prefix as well"));
    }
    let mut kept = false;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path == info {
            continue;
        }
        if entry.file_type()?.is_dir() {
            let real = resolved(&path);
            if prefixes.iter().any(|prefix| prefix.starts_with(&real)) {
                kept = true;
                continue;
            }
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
    }
    if kept {
        return fs::remove_file(info);
    }
    fs::remove_dir_all(dir)
}

/// How a store game starts right now. Asks online first (an online game
/// needs fresh tokens on its command line); without a connection, a game
/// that can run offline still starts.
pub async fn launch_command(app: &AppHandle, link: &StoreLink) -> Result<StoreLaunch, AppError> {
    match link.store {
        StoreKind::Epic => {
            let legendary = legendary(app).await?;
            let json = match legendary
                .output(epic::launch_args(&link.app_name, false))
                .await
            {
                Ok(json) => json,
                Err(online) => legendary
                    .output(epic::launch_args(&link.app_name, true))
                    .await
                    .map_err(|_| command_failed(link.store, online))?,
            };
            Ok(epic::parse_launch(&json)?)
        }
        // No tokens: GOG games are DRM-free. The play task comes from the
        // game's own info file, as the Galaxy client reads it.
        StoreKind::Gog => {
            let dir = link
                .install_path
                .as_ref()
                .ok_or_else(|| format!("No install folder known for {}", link.app_name))?;
            let path = gog::info_file(dir, &link.app_name);
            let info = fs::read_to_string(&path)
                .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
            Ok(gog::parse_play_task(&info, dir)?)
        }
        // No tokens either; the game reads its entitlement from the Amazon
        // Games SDK's environment, which Nile names.
        StoreKind::Amazon => {
            let nile = nile(app).await?;
            let (json, stderr) = nile
                .output(amazon::launch_args(&link.app_name))
                .await
                .map_err(|e| command_failed(link.store, e))?;
            let fuel = link
                .install_path
                .as_ref()
                .and_then(|dir| fs::read_to_string(dir.join("fuel.json")).ok())
                .and_then(|raw| amazon::parse_fuel(&raw).ok());
            // A game Nile can't start (not installed, no fuel.json) gets no
            // JSON, only the error it logged.
            amazon::parse_launch(&json, fuel.as_ref()).map_err(|e| {
                command_failed(link.store, amazon::error_message(&stderr).unwrap_or(e))
            })
        }
    }
}

/// Writes a file only its owner may read (a login in progress).
fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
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

/// Records that a store game's prerequisites ran, so later launches skip
/// them.
pub fn mark_prerequisites_installed(app: &AppHandle, game_id: Uuid) -> Result<(), String> {
    // Through the config as it is on disk: the prerequisites take a while,
    // and a `--run` or command line launch has held its copy since it began.
    update_config(app, |config| {
        mark_installed(config, game_id);
        Ok(())
    })
}

pub(crate) fn mark_installed(config: &mut AppConfig, game_id: Uuid) {
    let link = config
        .games
        .iter_mut()
        .find(|game| game.id == game_id)
        .and_then(|game| game.store.as_mut());
    for prereq in link.into_iter().flat_map(|link| &mut link.prerequisites) {
        prereq.installed = true;
    }
}

#[cfg(test)]
mod tests;
