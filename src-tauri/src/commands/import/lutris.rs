//! Lutris' games: the list is in its database (`pga.db` in the data
//! folder), and how each one starts in a YAML file of its own
//! (`games/<configpath>.yml` in the config folder, or in the data folder
//! where there is no config folder).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};
use serde_yaml_ng::Value;

use super::{Found, Homes, Launcher};
use crate::models::split_launch_args;

const FLATPAK: &str = "net.lutris.Lutris";

/// A row of the database.
struct Row {
    slug: String,
    name: String,
    directory: String,
    config: String,
    playtime_hours: f64,
    last_played: Option<i64>,
    service: Option<String>,
}

pub(super) fn games(homes: &Homes) -> Vec<Found> {
    let folders = [
        (homes.data.join("lutris"), homes.config.join("lutris")),
        (
            homes.flatpak(FLATPAK, "data/lutris"),
            homes.flatpak(FLATPAK, "config/lutris"),
        ),
    ];
    folders
        .iter()
        .flat_map(|(data, config)| {
            let rows = rows(&data.join("pga.db")).unwrap_or_else(|e| {
                eprintln!("Could not read Lutris' games in {}: {e}", data.display());
                Vec::new()
            });
            rows.into_iter()
                .filter_map(|row| found(homes, &[config, data], row))
        })
        .collect()
}

fn rows(database: &Path) -> rusqlite::Result<Vec<Row>> {
    if !database.is_file() {
        return Ok(Vec::new());
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let database = Connection::open_with_flags(database, flags)?;
    // Lutris may be running, and writing to it right now.
    database.busy_timeout(Duration::from_secs(2))?;
    // `SELECT *`, as an older Lutris' database lacks some of the columns.
    let mut query = database.prepare("SELECT * FROM games WHERE installed = 1")?;
    let rows = query.query_map([], |row| {
        let string = |name: &str| row.get::<_, Option<String>>(name).ok().flatten();
        Ok((string("runner").as_deref() == Some("wine")).then(|| Row {
            slug: string("slug").unwrap_or_default(),
            name: string("name").unwrap_or_default(),
            directory: string("directory").unwrap_or_default(),
            config: string("configpath").unwrap_or_default(),
            playtime_hours: row
                .get::<_, Option<f64>>("playtime")
                .ok()
                .flatten()
                .unwrap_or(0.0),
            last_played: row.get::<_, Option<i64>>("lastplayed").ok().flatten(),
            service: string("service"),
        }))
    })?;
    rows.filter_map(Result::transpose).collect()
}

fn string(value: &Value, key: &str) -> Option<String> {
    match value.get(key)? {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        // A variable's `1`, or a version that looks like a number.
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(on) => Some(on.to_string()),
        _ => None,
    }
}

fn pairs(value: Option<&Value>) -> Vec<(String, String)> {
    let map = value.and_then(Value::as_mapping);
    map.into_iter()
        .flatten()
        .filter_map(|(key, _)| {
            let key = key.as_str()?;
            Some((key.to_string(), string(value?, key).unwrap_or_default()))
        })
        .collect()
}

/// The prefix an exe is in, for a game whose settings don't say.
fn prefix_around(exe: &Path) -> Option<PathBuf> {
    exe.ancestors()
        .find(|dir| dir.ends_with("drive_c"))
        .and_then(Path::parent)
        .map(Path::to_path_buf)
}

fn found(homes: &Homes, folders: &[&PathBuf], row: Row) -> Option<Found> {
    // A name, never a path to elsewhere.
    if row.name.is_empty() || row.config.is_empty() || row.config.contains('/') {
        return None;
    }
    let config = folders
        .iter()
        .find_map(|dir| fs::read_to_string(dir.join(format!("games/{}.yml", row.config))).ok())?;
    let config: Value = serde_yaml_ng::from_str(&config).ok()?;
    let game = config.get("game")?;

    let exe = homes.expand(&string(game, "exe")?);
    let exe = if exe.is_absolute() {
        exe
    } else if row.directory.is_empty() {
        return None;
    } else {
        homes.expand(&row.directory).join(exe)
    };
    let prefix = string(game, "prefix")
        .map(|prefix| homes.expand(&prefix))
        .or_else(|| prefix_around(&exe))
        // Wine's own default.
        .unwrap_or_else(|| homes.home.join(".wine"));

    let wine = config.get("wine");
    let mut env_vars: HashMap<String, String> =
        pairs(config.get("system").and_then(|system| system.get("env")))
            .into_iter()
            .collect();
    let overrides: Vec<String> = pairs(wine.and_then(|wine| wine.get("overrides")))
        .into_iter()
        .map(|(dll, order)| format!("{dll}={order}"))
        .collect();
    if !overrides.is_empty() {
        let all = env_vars.entry("WINEDLLOVERRIDES".to_string()).or_default();
        if !all.is_empty() {
            all.push(';');
        }
        all.push_str(&overrides.join(";"));
    }

    Some(Found {
        key: format!("lutris:{}:{}", row.slug, row.config),
        launcher: Launcher::Lutris,
        name: row.name,
        exe_path: exe,
        prefix_path: prefix,
        runner: wine.and_then(|wine| string(wine, "version")),
        env_vars,
        launch_args: string(game, "args")
            .filter(|args| split_launch_args(args).is_ok())
            .unwrap_or_default(),
        umu_id: None,
        store: match row.service.as_deref() {
            Some("egs") => Some("Epic Games"),
            Some("gog") => Some("GOG"),
            Some("amazon") => Some("Amazon Games"),
            _ => None,
        },
        playtime_secs: (row.playtime_hours.max(0.0) * 3600.0).round() as u64,
        last_played: row.last_played.and_then(|at| u64::try_from(at).ok()),
    })
}
