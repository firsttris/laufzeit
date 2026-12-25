//! Taking over the games of other launchers, Heroic and Lutris: which
//! games they have installed, where, and how they start them.
//!
//! Their files are only read. A game stays where it is and keeps its
//! prefix, so it still works in the other launcher as well. What has no
//! counterpart here (gamescope, wrapper scripts, …) is left behind.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::commands::games::add_game;
use crate::commands::library::game_key;
use crate::commands::prefixes::effective_prefix_path;
use crate::commands::runners::{default_runner, scan_runners};
use crate::config::{edit_config, ConfigState};
use crate::error::AppError;
use crate::host_env::{host_config_home, host_data_home};
use crate::lock::LockExt;
use crate::models::{Game, GameInput, PrefixInfo, Runner, RunnerChoice};

pub(crate) mod heroic;
mod lutris;

/// The launcher a game was found in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, clap::ValueEnum)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Launcher {
    Heroic,
    Lutris,
}

/// A game as another launcher has it.
#[derive(Debug, Clone, PartialEq)]
struct Found {
    /// Tells it from all others, the same at every look.
    key: String,
    launcher: Launcher,
    name: String,
    exe_path: PathBuf,
    prefix_path: PathBuf,
    /// The name of the Wine or Proton build it runs with.
    runner: Option<String>,
    env_vars: HashMap<String, String>,
    launch_args: String,
    umu_id: Option<String>,
    /// The store it's from, whose login it may ask for.
    store: Option<&'static str>,
    playtime_secs: u64,
    last_played: Option<u64>,
}

/// A game to take over, for the window and the command line.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ImportableGame {
    pub key: String,
    pub launcher: Launcher,
    pub name: String,
    pub exe_path: PathBuf,
    pub prefix_path: PathBuf,
    pub store: Option<String>,
    /// Whether the library already has a game with this exe.
    pub in_library: bool,
}

/// The places a launcher keeps its files in: as a normal install, and as a
/// Flatpak, which has a home of its own.
struct Homes {
    home: PathBuf,
    config: PathBuf,
    data: PathBuf,
}

impl Homes {
    fn of_user() -> Option<Self> {
        let env = &crate::env::process;
        Some(Self {
            home: env("HOME")?.into(),
            config: host_config_home(env)?,
            data: host_data_home(env)?,
        })
    }

    fn flatpak(&self, id: &str, kind: &str) -> PathBuf {
        self.home.join(".var/app").join(id).join(kind)
    }

    /// `~` spelled out, as both launchers allow it in their settings.
    fn expand(&self, path: &str) -> PathBuf {
        match path.strip_prefix("~/") {
            Some(rest) => self.home.join(rest),
            None => PathBuf::from(path),
        }
    }
}

/// Every game that can be taken over: installed, for Windows, and with its
/// exe there. By name; a game both launchers have is listed for each.
fn find_games(homes: &Homes) -> Vec<Found> {
    let mut found = heroic::games(homes);
    found.extend(lutris::games(homes));
    found.retain(|game| game.exe_path.is_file());
    for game in &mut found {
        game.prefix_path = effective_prefix_path(&game.prefix_path);
    }
    found.sort_by_key(|game| (game.name.to_lowercase(), game.key.clone()));
    found.dedup_by(|a, b| a.key == b.key);
    found
}

fn same_file(a: &Path, b: &Path) -> bool {
    a == b || std::fs::canonicalize(a).is_ok_and(|a| std::fs::canonicalize(b).is_ok_and(|b| a == b))
}

fn importable(found: Vec<Found>, games: &[Game]) -> Vec<ImportableGame> {
    found
        .into_iter()
        .map(|game| ImportableGame {
            in_library: games
                .iter()
                .any(|known| same_file(&known.exe_path, &game.exe_path)),
            key: game.key,
            launcher: game.launcher,
            name: game.name,
            exe_path: game.exe_path,
            prefix_path: game.prefix_path,
            store: game.store.map(str::to_string),
        })
        .collect()
}

/// The runner a game goes on with: the one it had if Laufzeit has it too,
/// or else always the newest.
fn runner_for(game: &Found, runners: &[Runner]) -> Result<(String, RunnerChoice), String> {
    let same = game
        .runner
        .as_ref()
        .and_then(|name| runners.iter().find(|runner| runner.id == *name));
    if let Some(runner) = same {
        return Ok((runner.id.clone(), RunnerChoice::Fixed));
    }
    default_runner(runners)
        .map(|runner| (runner.id.clone(), RunnerChoice::Latest))
        .ok_or_else(|| {
            "No runner installed yet; download one with `laufzeit runner download proton-ge`"
                .to_string()
        })
}

fn found_games() -> Vec<Found> {
    Homes::of_user().map_or_else(Vec::new, |homes| find_games(&homes))
}

#[tauri::command(async)]
pub fn list_importable_games(state: State<ConfigState>) -> Result<Vec<ImportableGame>, AppError> {
    let games = state.locked().games.clone();
    Ok(importable(found_games(), &games))
}

/// Adds the games with these keys to the library, with their prefixes, and
/// how long they've been played. One whose exe is there already is left out.
#[tauri::command(async)]
pub fn import_games(
    app: AppHandle,
    state: State<ConfigState>,
    keys: Vec<String>,
) -> Result<Vec<Game>, AppError> {
    let runners = scan_runners(&state.locked().runners_dir.clone())?;
    let mut added = Vec::new();
    for game in found_games() {
        if !keys.contains(&game.key) {
            continue;
        }
        // Both launchers may have it, and the first one's was just added.
        let present = state
            .locked()
            .games
            .iter()
            .any(|known| same_file(&known.exe_path, &game.exe_path));
        if present {
            continue;
        }
        let (runner_id, runner_choice) = runner_for(&game, &runners)?;
        let input = GameInput {
            name: game.name,
            exe_path: game.exe_path,
            prefix_path: game.prefix_path.clone(),
            runner_id,
            runner_choice,
            env_vars: game.env_vars,
            launch_args: game.launch_args,
            commands: Default::default(),
            notes: String::new(),
            umu_id: game.umu_id,
            umu_store: None,
            overrides: Default::default(),
        };
        let new = add_game(app.clone(), input)?;
        edit_config(&app, |config| {
            if !config.prefixes.iter().any(|p| p.path == game.prefix_path) {
                config.prefixes.push(PrefixInfo {
                    path: game.prefix_path,
                });
            }
            let activity = config.library.activity.entry(game_key(&new)).or_default();
            activity.playtime_secs = game.playtime_secs;
            activity.last_played = game.last_played;
            Ok(())
        })?;
        added.push(new);
    }
    Ok(added)
}

#[cfg(test)]
mod tests;
