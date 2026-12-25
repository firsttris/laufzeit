//! `laufzeit store …`: the store accounts (Epic Games, GOG, Amazon Games)
//! from the command line, so an agent can connect them, refresh their game
//! lists and install or uninstall their games like the window does. Logging
//! in still takes a person: `store login` opens the store's page in the
//! browser, and the code it shows goes to `store connect`.

use std::future::Future;
use std::io::IsTerminal;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Listener, Manager};

use super::library::{all_entries, find_entry, LibraryEntry};
use super::{absolute, config, table, Out};
use crate::commands::games::LaunchingGames;
use crate::commands::runners::{default_runner, scan_runners};
use crate::commands::stores::maintain::{
    check_store_updates, maintain_store_game, StoreMaintenance,
};
use crate::commands::stores::{
    cancel_store_install, connect_store, disconnect_store, get_store_install_defaults,
    install_store_game, list_store_accounts, list_store_games, prepare_store_login,
    sync_store_library, uninstall_store_game, StoreInstallOptions, StoreInstallProgressPayload,
    StoreInstalls,
};
use crate::error::AppError;
use crate::host_env::xdg_open;
use crate::lock::LockExt;
use crate::models::{Runner, RunnerChoice, StoreContent, StoreKind};

#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StoreArg {
    Epic,
    Gog,
    Amazon,
}

impl From<StoreArg> for StoreKind {
    fn from(store: StoreArg) -> Self {
        match store {
            StoreArg::Epic => StoreKind::Epic,
            StoreArg::Gog => StoreKind::Gog,
            StoreArg::Amazon => StoreKind::Amazon,
        }
    }
}

#[derive(clap::Subcommand, Debug)]
pub(super) enum StoreCommand {
    /// List the stores, whether they're connected, and how many games each has
    List,
    /// Open the store's login page in the browser; its code goes to `store connect`
    Login { store: StoreArg },
    /// Finish the login with the code from the store's page (or the whole page or address)
    Connect { store: StoreArg, code: String },
    /// Log out; games installed from the store stay
    Disconnect { store: StoreArg },
    /// Fetch the store's game list again
    Sync { store: StoreArg },
    /// Install a store game and add it to the library (by key or name, as
    /// `library list` shows it)
    Install {
        game: String,
        /// The folder the game's own folder goes in; the store's last one otherwise
        #[arg(long)]
        dir: Option<String>,
        /// An existing prefix to install into; a new one of its own otherwise
        #[arg(long)]
        prefix: Option<String>,
        /// The runner's id; the newest Proton otherwise
        #[arg(long)]
        runner: Option<String>,
        /// GOG only: the language as GOG names it, e.g. de-DE; English otherwise
        #[arg(long)]
        language: Option<String>,
        /// GOG only: leave out the DLC you own
        #[arg(long)]
        without_dlc: bool,
    },
    /// Bring installed store games to the newest version: the ones named, or all with an update
    Update {
        games: Vec<String>,
        /// Only list the games with an update
        #[arg(long, conflicts_with = "games")]
        check: bool,
    },
    /// Check a store game's files and download the broken and missing ones again
    Repair { game: String },
    /// Uninstall a store game: deletes its files; it stays in the store's list
    Uninstall { game: String },
}

/// None of them hold the config lock from the start: an install or an
/// uninstall takes minutes, and the window doesn't wait for the lock, so a
/// copy of the config held that long would undo what the window saves
/// meanwhile. Each writes the config as it is on disk at its end instead
/// (see `config::update_config` and `uninstall_store_game`).
pub(super) fn changes_config(_command: &StoreCommand) -> bool {
    false
}

/// What `--runner` takes for the newest installed one, now and later.
pub(super) const LATEST: &str = "latest";

pub(super) fn runner_not_found(runners: &[Runner], id: &str) -> AppError {
    let installed: Vec<&str> = runners.iter().map(|r| r.id.as_str()).collect();
    let installed = if installed.is_empty() {
        "none (see `laufzeit runner download`)".to_string()
    } else {
        installed.join(", ")
    };
    format!("Runner '{id}' not found. Installed: {installed}").into()
}

/// The runner given, checked to be installed, or the default one, which the
/// game then follows to newer versions.
pub(super) fn runner_or_default(
    runners: &[Runner],
    runner: Option<String>,
) -> Result<(String, RunnerChoice), AppError> {
    match runner.filter(|id| id != LATEST) {
        Some(id) if runners.iter().any(|r| r.id == id) => Ok((id, RunnerChoice::Fixed)),
        Some(id) => Err(runner_not_found(runners, &id)),
        None => {
            let runner = default_runner(runners).ok_or_else(|| {
                "No runner installed yet; download one with `laufzeit runner download proton-ge`"
                    .to_string()
            })?;
            Ok((runner.id.clone(), RunnerChoice::Latest))
        }
    }
}

/// The store game `query` names, among the store games.
fn find_store_game<'a>(
    entries: &'a [LibraryEntry],
    query: &str,
) -> Result<&'a LibraryEntry, String> {
    let store_games: Vec<LibraryEntry> = entries
        .iter()
        .filter(|e| e.source != "local")
        .cloned()
        .collect();
    let found = find_entry(&store_games, query)?;
    Ok(entries
        .iter()
        .find(|e| e.key == found.key)
        .expect("found among them"))
}

/// `epic:Fortnite` → (Epic, "Fortnite").
fn split_key(key: &str) -> Option<(StoreKind, String)> {
    let (store, app_name) = key.split_once(':')?;
    let store = StoreKind::ALL.into_iter().find(|s| s.slug() == store)?;
    Some((store, app_name.to_string()))
}

#[derive(Serialize)]
struct Login {
    store: StoreKind,
    /// The page to sign in on, also when the browser couldn't be opened
    /// (no desktop session): open it anywhere.
    url: String,
    opened: bool,
    next: String,
}

#[derive(Serialize)]
struct Synced {
    store: StoreKind,
    games: usize,
}

/// The progress line for `percent`, or `None` when nothing changed enough
/// to print one: every percent in a terminal (one line, rewritten), every
/// 10 % otherwise (an agent's log), starting with 0 %.
fn progress_line(name: &str, last: Option<i64>, percent: f64, interactive: bool) -> Option<String> {
    let percent = percent.floor() as i64;
    if interactive {
        (last != Some(percent)).then(|| format!("\r{name}: {percent} %   "))
    } else {
        last.is_none_or(|last| last / 10 != percent / 10)
            .then(|| format!("{name}: {percent} %\n"))
    }
}

/// Resolves on Ctrl+C or SIGTERM (an agent's command timeout, say).
pub(super) async fn stop_signal() {
    use tokio::signal::unix::{signal, SignalKind};
    let Ok(mut term) = signal(SignalKind::terminate()) else {
        let _ = tokio::signal::ctrl_c().await;
        return;
    };
    let ctrl_c = Box::pin(tokio::signal::ctrl_c());
    let term = Box::pin(term.recv());
    futures_util::future::select(ctrl_c, term).await;
}

pub(super) async fn store_command(
    app: &AppHandle,
    out: Out,
    command: StoreCommand,
) -> Result<(), AppError> {
    match command {
        StoreCommand::List => {
            let accounts = list_store_accounts(app.clone()).await?;
            out.print(&accounts, || {
                let rows: Vec<Vec<String>> = accounts
                    .iter()
                    .map(|a| {
                        vec![
                            a.store.slug().to_string(),
                            if a.connected { "connected" } else { "-" }.to_string(),
                            a.account_name.clone().unwrap_or_default(),
                            a.game_count.to_string(),
                        ]
                    })
                    .collect();
                table(&["STORE", "STATUS", "ACCOUNT", "GAMES"], &rows)
            })
        }
        StoreCommand::Login { store } => {
            let store = StoreKind::from(store);
            let url = prepare_store_login(app, store).await?;
            let opened = match xdg_open(&url).await {
                Ok(()) => true,
                Err(e) => {
                    out.note(&format!(
                        "Could not open the browser ({e}); open the address yourself."
                    ));
                    false
                }
            };
            let next = format!(
                "Log in, then run: laufzeit store connect {} <code>  \
                 (the code the page shows, or the whole page or address)",
                store.slug()
            );
            let login = Login {
                store,
                url: url.clone(),
                opened,
                next: next.clone(),
            };
            out.print(&login, || format!("{url}\n{next}"))
        }
        StoreCommand::Connect { store, code } => {
            let store = StoreKind::from(store);
            let account = connect_store(app.clone(), store, code).await?;
            out.note("Fetching the game list…");
            // The login worked either way: a failed sync isn't a reason to
            // try the (now used) code again.
            let games = match sync_store_library(app.clone(), app.state(), store).await {
                Ok(games) => games.len().to_string(),
                Err(e) => {
                    out.note(&format!(
                        "Connected, but the game list failed: {}. Try `laufzeit store sync {}`.",
                        e.localized(crate::locale::Locale::En),
                        store.slug()
                    ));
                    "?".to_string()
                }
            };
            let name = account.account_name.clone().unwrap_or_default();
            out.print(&account, || {
                format!(
                    "Connected {} as {name}: {games} games",
                    store.display_name()
                )
            })
        }
        StoreCommand::Disconnect { store } => {
            let store = StoreKind::from(store);
            disconnect_store(app.clone(), app.state(), app.state(), store).await?;
            out.print(&store, || format!("Disconnected {}", store.display_name()))
        }
        StoreCommand::Sync { store } => {
            let store = StoreKind::from(store);
            let games = sync_store_library(app.clone(), app.state(), store).await?;
            let synced = Synced {
                store,
                games: games.len(),
            };
            out.print(&synced, || {
                format!("{}: {} games", store.display_name(), games.len())
            })
        }
        StoreCommand::Install {
            game,
            dir,
            prefix,
            runner,
            language,
            without_dlc,
        } => {
            let content = StoreContent {
                language,
                without_dlc,
            };
            install(app, out, &game, dir, prefix, runner, content).await
        }
        StoreCommand::Update { games, check } => update(app, out, &games, check).await,
        StoreCommand::Repair { game } => {
            let entries = all_entries(app)?;
            let entry = find_store_game(&entries, &game)?;
            maintain(app, out, entry, StoreMaintenance::Repair).await?;
            out.print(&entry.key, || format!("Repaired {}", entry.name))
        }
        StoreCommand::Uninstall { game } => {
            let entries = all_entries(app)?;
            let entry = find_store_game(&entries, &game)?;
            let Some(id) = entry.game_id.clone() else {
                return Err(format!("{} is not installed", entry.name).into());
            };
            let game_id = uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?;
            let launching = app.state::<LaunchingGames>();
            uninstall_store_game(app.clone(), app.state(), launching, id, None)
                .await
                .map_err(|error| match error {
                    AppError::StoreFilesMissing { path } => files_missing(&path, game_id).into(),
                    error => error,
                })?;
            super::note_steam_entry(out, game_id, &entry.name).await;
            out.print(&entry.key, || format!("Uninstalled {}", entry.name))
        }
    }
}

/// What to do about a game whose files aren't there to delete.
fn files_missing(path: &str, game_id: uuid::Uuid) -> String {
    format!(
        "{path} is missing. If it's on a drive that isn't connected, connect it. \
         If it was deleted, run `laufzeit game remove {game_id} --keep-files`."
    )
}

/// Waits for a store's download, printing its progress.
///
/// Ended from outside (Ctrl+C, an agent's timeout), the store's tool runs in
/// a process group of its own and would go on downloading, so it's stopped
/// like the window's Cancel does, and the download ends as cancelled.
async fn with_progress<T>(
    app: &AppHandle,
    out: Out,
    name: &str,
    store: StoreKind,
    app_name: &str,
    work: impl Future<Output = Result<T, AppError>>,
) -> Result<T, AppError> {
    let last = Arc::new(Mutex::new(None));
    let interactive = std::io::stderr().is_terminal();
    let (name, key_app) = (name.to_string(), app_name.to_string());
    let listener = app.listen_any("store-install-progress", move |event| {
        let Ok(progress) = serde_json::from_str::<StoreInstallProgressPayload>(event.payload())
        else {
            return;
        };
        if progress.app_name != key_app {
            return;
        }
        let mut last = last.locked();
        if let Some(line) = progress_line(&name, *last, progress.percent, interactive) {
            eprint!("{line}");
            *last = Some(progress.percent.floor() as i64);
        }
    });
    let work = Box::pin(work);
    let result = match futures_util::future::select(work, Box::pin(stop_signal())).await {
        futures_util::future::Either::Left((result, _)) => result,
        futures_util::future::Either::Right((_, work)) => {
            out.note("\nStopping…");
            let _ = cancel_store_install(app.state::<StoreInstalls>(), store, app_name.to_string());
            work.await
        }
    };
    app.unlisten(listener);
    if interactive {
        eprintln!();
    }
    result
}

/// Updates or repairs an installed store game.
async fn maintain(
    app: &AppHandle,
    out: Out,
    entry: &LibraryEntry,
    action: StoreMaintenance,
) -> Result<(), AppError> {
    let (Some(id), Some((store, app_name))) = (entry.game_id.clone(), split_key(&entry.key)) else {
        return Err(format!("{} is not installed", entry.name).into());
    };
    let work = maintain_store_game(
        app.clone(),
        app.state(),
        app.state(),
        app.state(),
        id,
        action,
    );
    with_progress(app, out, &entry.name, store, &app_name, work).await
}

/// `store update`: asks the stores what's new, then updates one game after
/// the other. One that fails doesn't keep the rest from being updated.
async fn update(
    app: &AppHandle,
    out: Out,
    queries: &[String],
    check: bool,
) -> Result<(), AppError> {
    let entries = all_entries(app)?;
    let games: Vec<&LibraryEntry> = if queries.is_empty() {
        for store in StoreKind::ALL {
            if entries
                .iter()
                .any(|e| e.installed && e.source == store.slug())
            {
                out.note(&format!("Asking {} for updates…", store.display_name()));
                if let Err(e) = check_store_updates(app.clone(), app.state(), store, true).await {
                    out.note(&e.localized(crate::locale::Locale::En));
                }
            }
        }
        let outdated: Vec<String> = list_store_games(app.clone(), app.state())?
            .into_iter()
            .filter(|game| game.update_available)
            .filter_map(|game| game.game_id)
            .collect();
        entries
            .iter()
            .filter(|e| e.game_id.as_ref().is_some_and(|id| outdated.contains(id)))
            .collect()
    } else {
        queries
            .iter()
            .map(|query| find_store_game(&entries, query))
            .collect::<Result<_, _>>()?
    };
    let keys: Vec<&str> = games.iter().map(|e| e.key.as_str()).collect();
    if check {
        return out.print(&keys, || {
            if games.is_empty() {
                return "No updates".to_string();
            }
            let rows: Vec<Vec<String>> = games
                .iter()
                .map(|e| vec![e.key.clone(), e.name.clone()])
                .collect();
            table(&["KEY", "NAME"], &rows)
        });
    }
    let mut failed = Vec::new();
    for entry in &games {
        match maintain(app, out, entry, StoreMaintenance::Update).await {
            Ok(()) => out.note(&format!("Updated {}", entry.name)),
            Err(AppError::StoreInstallCancelled) => return Err(AppError::StoreInstallCancelled),
            Err(e) => failed.push(format!(
                "{}: {}",
                entry.name,
                e.localized(crate::locale::Locale::En)
            )),
        }
    }
    if !failed.is_empty() {
        return Err(failed.join("\n").into());
    }
    out.print(&keys, || match games.len() {
        0 => "No updates".to_string(),
        1 => "Updated 1 game".to_string(),
        count => format!("Updated {count} games"),
    })
}

async fn install(
    app: &AppHandle,
    out: Out,
    query: &str,
    dir: Option<String>,
    prefix: Option<String>,
    runner: Option<String>,
    content: StoreContent,
) -> Result<(), AppError> {
    let entries = all_entries(app)?;
    let entry = find_store_game(&entries, query)?.clone();
    if entry.installed {
        return Err(format!("{} is installed already", entry.name).into());
    }
    let (store, app_name) =
        split_key(&entry.key).ok_or_else(|| format!("{} is not a store game", entry.name))?;
    if store != StoreKind::Gog && content != StoreContent::default() {
        return Err("--language and --without-dlc are only for GOG games"
            .to_string()
            .into());
    }

    let (runner_id, runner_choice) =
        runner_or_default(&scan_runners(&config(app).runners_dir)?, runner)?;
    let install_dir = match dir {
        Some(dir) => absolute(Path::new(&dir))?.to_string_lossy().into_owned(),
        None => {
            get_store_install_defaults(app.clone(), app.state(), store, app_name.clone())
                .await?
                .install_dir
        }
    };
    let prefix = match prefix {
        Some(prefix) => Some(absolute(Path::new(&prefix))?.to_string_lossy().into_owned()),
        None => None,
    };

    out.note(&format!(
        "Installing {} with {runner_id} into {install_dir}…",
        entry.name
    ));
    let install = Box::pin(install_store_game(
        app.clone(),
        app.state(),
        app.state::<StoreInstalls>(),
        store,
        app_name.clone(),
        StoreInstallOptions {
            install_dir,
            prefix_path: prefix,
            runner_id,
            runner_choice,
            content,
        },
    ));
    let game = with_progress(app, out, &entry.name, store, &app_name, install).await?;
    out.print(&game, || {
        format!("Installed {} ({})", game.name, &game.id.to_string()[..8])
    })
}

#[cfg(test)]
mod tests;
