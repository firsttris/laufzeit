//! `laufzeit game import`: lists the games Heroic and Lutris have, and takes
//! over the ones named (see `commands::import`).

use clap::Args;
use tauri::{AppHandle, Manager};

use super::{short_id, table, Out};
use crate::commands::import::{import_games, list_importable_games, ImportableGame, Launcher};
use crate::error::AppError;

#[derive(Args, Debug)]
pub(super) struct ImportGames {
    /// The games to take over, by the key or the name the list shows
    games: Vec<String>,
    /// Take over every game that isn't in the library yet
    #[arg(long, conflicts_with = "games")]
    all: bool,
    /// Only those of one launcher
    #[arg(long, value_enum)]
    from: Option<Launcher>,
}

/// The game `query` names: its key, or its name if only one has it.
pub(super) fn find<'a>(
    games: &'a [ImportableGame],
    query: &str,
) -> Result<&'a ImportableGame, String> {
    if let Some(game) = games.iter().find(|game| game.key == query) {
        return Ok(game);
    }
    let named: Vec<&ImportableGame> = games
        .iter()
        .filter(|game| game.name.to_lowercase() == query.to_lowercase())
        .collect();
    match named[..] {
        [game] => Ok(game),
        [] => Err(format!(
            "No game \"{query}\" in Heroic or Lutris; see `laufzeit game import`"
        )),
        _ => Err(format!(
            "Several games are named \"{query}\"; use one of the keys: {}",
            named
                .iter()
                .map(|game| game.key.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

pub(super) fn import_command(app: &AppHandle, out: Out, args: ImportGames) -> Result<(), AppError> {
    let mut games = list_importable_games(app.state())?;
    games.retain(|game| args.from.is_none_or(|from| from == game.launcher));
    if !args.all && args.games.is_empty() {
        return out.print(&games, || {
            if games.is_empty() {
                return "Found no installed Windows games in Heroic or Lutris".to_string();
            }
            let rows: Vec<Vec<String>> = games
                .iter()
                .map(|game| {
                    vec![
                        game.key.clone(),
                        game.name.clone(),
                        if game.in_library { "yes" } else { "no" }.to_string(),
                    ]
                })
                .collect();
            table(&["KEY", "NAME", "IN LIBRARY"], &rows)
        });
    }
    let mut keys = Vec::new();
    if args.all {
        keys.extend(
            games
                .iter()
                .filter(|g| !g.in_library)
                .map(|g| g.key.clone()),
        );
    }
    for query in &args.games {
        let game = find(&games, query)?;
        if game.in_library {
            return Err(format!("\"{}\" is in the library already", game.name).into());
        }
        keys.push(game.key.clone());
    }
    let added = import_games(app.clone(), app.state(), keys)?;
    out.print(&added, || {
        if added.is_empty() {
            return "Nothing new to take over".to_string();
        }
        added
            .iter()
            .map(|game| format!("Added \"{}\" ({})", game.name, short_id(game)))
            .collect::<Vec<_>>()
            .join("\n")
    })
}
