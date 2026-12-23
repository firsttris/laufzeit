//! Games that always take the newest installed version of their runner.
//!
//! A game keeps naming one runner (`Game::runner_id`), which moves on once a
//! newer one of the same family is installed. So everything else sees an
//! ordinary runner, and an old one can be deleted when no game uses it.
//!
//! Proton updates a prefix when it starts there, and an older one may not
//! cope with that. The games of a prefix therefore change together, and none
//! of them does while one of them is set to a runner of its own.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::commands::games::{games_with_processes, launch_locked_elsewhere};
use crate::commands::runners::{family_of, newest_of, scan_runners};
use crate::config::{edit_config, update_config, ConfigState};
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::{Game, Runner, RunnerChoice, RunnerKind};

/// The prefixes in which no game is set to a runner of its own, with the
/// indexes of their games.
fn free_prefixes(games: &[Game]) -> Vec<Vec<usize>> {
    let mut prefixes: HashMap<&Path, Vec<usize>> = HashMap::new();
    for (index, game) in games.iter().enumerate() {
        prefixes.entry(&game.prefix_path).or_default().push(index);
    }
    prefixes
        .into_values()
        .filter(|indexes| {
            indexes
                .iter()
                .all(|&index| games[index].runner_choice != RunnerChoice::Fixed)
        })
        .collect()
}

/// The games that move on to a newer runner, with that runner's id. A game
/// nobody decided about moves with the others of its prefix. `is_running`:
/// a running game keeps its prefix as it is.
fn moves(
    games: &[Game],
    runners: &[Runner],
    is_running: impl Fn(Uuid) -> bool,
) -> Vec<(Uuid, String)> {
    let mut moves = Vec::new();
    for indexes in free_prefixes(games) {
        let families: HashSet<String> = indexes
            .iter()
            .map(|&index| &games[index])
            .filter(|game| game.runner_choice == RunnerChoice::Latest)
            .map(|game| family_of(&game.runner_id))
            .collect();
        let here: Vec<(Uuid, String)> = indexes
            .iter()
            .map(|&index| &games[index])
            .filter_map(|game| {
                let family = family_of(&game.runner_id);
                let newest = newest_of(runners, &family)?;
                (families.contains(&family) && newest.id != game.runner_id)
                    .then(|| (game.id, newest.id.clone()))
            })
            .collect();
        // Asked last: it tries the game's lock file.
        if !here.is_empty() && !indexes.iter().any(|&index| is_running(games[index].id)) {
            moves.extend(here);
        }
    }
    moves
}

fn apply(games: &mut [Game], moves: &[(Uuid, String)]) {
    for game in games {
        if let Some((_, runner)) = moves.iter().find(|(id, _)| *id == game.id) {
            game.runner_id.clone_from(runner);
        }
    }
}

/// Moves the games set to the newest runner on to it. Best-effort: a game
/// that can't be moved starts with the runner it has. `starting`: a game
/// about to start, which doesn't count as running.
pub fn follow_latest(app: &AppHandle, starting: Option<Uuid>) {
    let (games, runners_dir) = {
        let state = app.state::<ConfigState>();
        let config = state.locked();
        (config.games.clone(), config.runners_dir.clone())
    };
    if !games
        .iter()
        .any(|game| game.runner_choice == RunnerChoice::Latest)
    {
        return;
    }
    let Ok(runners) = scan_runners(&runners_dir) else {
        return;
    };
    // Without looking for running games first: mostly nothing would move.
    if moves(&games, &runners, |_| false).is_empty() {
        return;
    }
    // The processes show a game that outlived its Laufzeit, the lock one
    // that is still starting, or runs outside of what can be seen here.
    let visible = games_with_processes();
    let is_running =
        |id| Some(id) != starting && (visible.contains(&id) || launch_locked_elsewhere(id));
    // The config is only written when something changes.
    if moves(&games, &runners, is_running).is_empty() {
        return;
    }
    let result = update_config(app, |config| {
        let moves = moves(&config.games, &runners, is_running);
        apply(&mut config.games, &moves);
        Ok(())
    });
    if let Err(e) = result {
        eprintln!("Laufzeit: could not move games to the newest runner: {e}");
    }
}

/// Sets every Proton game nobody chose a runner for to the newest one of its
/// family; how many. Those on one of the runners in `keep` stay on it from
/// now on. A prefix must be free of games with a runner of their own.
fn set_to_latest(games: &mut [Game], runners: &[Runner], keep: &[String]) -> usize {
    let is_proton = |game: &Game| {
        runners
            .iter()
            .any(|r| r.id == game.runner_id && r.kind == RunnerKind::Proton)
    };
    for game in games.iter_mut() {
        if game.runner_choice == RunnerChoice::Unknown && keep.contains(&game.runner_id) {
            game.runner_choice = RunnerChoice::Fixed;
        }
    }
    let mut count = 0;
    for index in free_prefixes(games).into_iter().flatten() {
        let game = &mut games[index];
        if game.runner_choice == RunnerChoice::Unknown && is_proton(game) {
            game.runner_choice = RunnerChoice::Latest;
            count += 1;
        }
    }
    count
}

/// Every Proton game takes the newest Proton from now on, except those with
/// a runner chosen for them and those on a runner in `keep`; how many were
/// changed.
#[tauri::command(async)]
pub fn use_latest_runners(app: AppHandle, keep: Vec<String>) -> Result<usize, AppError> {
    let runners_dir = app.state::<ConfigState>().locked().runners_dir.clone();
    let runners = scan_runners(&runners_dir)?;
    let count = edit_config(&app, |config| {
        Ok(set_to_latest(&mut config.games, &runners, &keep))
    })?;
    follow_latest(&app, None);
    Ok(count)
}

#[cfg(test)]
mod tests;
