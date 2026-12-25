//! Heroic's games: `~/.config/heroic`, or the same in its Flatpak. What's
//! installed is in a file per store, in the format of the tool Heroic uses
//! for it; the games' settings are in `GamesConfig/<app name>.json`, with
//! the defaults for what's not in there in `config.json`.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{Found, Homes, Launcher};
use crate::commands::stores::amazon::join_args;
use crate::commands::stores::{amazon, gog};
use crate::models::split_launch_args;

const FLATPAK: &str = "com.heroicgameslauncher.hgl";

/// An installed game, before its settings.
struct Installed {
    app_name: String,
    title: String,
    dir: PathBuf,
    exe: PathBuf,
    args: String,
    store: Option<&'static str>,
}

pub(super) fn games(homes: &Homes) -> Vec<Found> {
    [
        homes.config.join("heroic"),
        homes.flatpak(FLATPAK, "config/heroic"),
    ]
    .iter()
    .flat_map(|dir| {
        let installed = [epic(dir), gog(dir), amazon(dir), sideloaded(dir)];
        installed
            .into_iter()
            .flatten()
            .map(|game| with_settings(homes, dir, game))
    })
    .collect()
}

fn read(path: &Path) -> Value {
    fs::read_to_string(path)
        .ok()
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

fn string<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str().filter(|text| !text.is_empty())
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn for_windows(game: &Value) -> bool {
    string(game, "platform").is_none_or(|p| p.to_lowercase().starts_with("win"))
        && game.get("is_dlc").and_then(Value::as_bool) != Some(true)
}

/// An exe inside the game's folder, found the way Windows does.
fn inside(dir: &Path, exe: &str) -> PathBuf {
    gog::case_insensitive(&dir.join(exe.trim_start_matches(['/', '\\']).replace('\\', "/")))
}

fn epic(heroic: &Path) -> Vec<Installed> {
    let installed = read(&heroic.join("legendaryConfig/legendary/installed.json"));
    let games = installed.as_object().into_iter().flatten();
    games
        .filter(|(_, game)| for_windows(game))
        .filter_map(|(app_name, game)| {
            let dir = PathBuf::from(string(game, "install_path")?);
            Some(Installed {
                app_name: app_name.clone(),
                title: string(game, "title")?.to_string(),
                exe: inside(&dir, string(game, "executable")?),
                args: string(game, "launch_parameters")
                    .unwrap_or_default()
                    .to_string(),
                dir,
                store: Some("Epic Games"),
            })
        })
        .collect()
}

fn gog(heroic: &Path) -> Vec<Installed> {
    list(&read(&heroic.join("gog_store/installed.json"))["installed"])
        .iter()
        .filter(|game| for_windows(game))
        .filter_map(|game| {
            let app_name = string(game, "appName")?;
            let dir = PathBuf::from(string(game, "install_path")?);
            let info = fs::read_to_string(gog::info_file(&dir, app_name)).ok()?;
            let launch = gog::parse_play_task(&info, &dir).ok()?;
            let info: Value = serde_json::from_str(&info).ok()?;
            Some(Installed {
                app_name: app_name.to_string(),
                title: string(&info, "name")?.to_string(),
                exe: launch.exe_path,
                args: join_args(&launch.game_args),
                dir,
                store: Some("GOG"),
            })
        })
        .collect()
}

fn amazon(heroic: &Path) -> Vec<Installed> {
    let nile = heroic.join("nile_config/nile");
    let library = read(&nile.join("library.json"));
    let title_of = |id: &str| {
        let product = list(&library)
            .iter()
            .filter_map(|entry| entry.get("product"))
            .find(|product| string(product, "id") == Some(id))?;
        string(product, "title").map(str::to_string)
    };
    list(&read(&nile.join("installed.json")))
        .iter()
        .filter_map(|game| {
            let id = string(game, "id")?;
            let dir = PathBuf::from(string(game, "path")?);
            let fuel = fs::read_to_string(dir.join("fuel.json")).ok()?;
            let fuel = amazon::parse_fuel(&fuel).ok()?;
            let args: Vec<String> = list(&fuel["Main"]["Args"])
                .iter()
                .filter_map(|arg| arg.as_str().map(str::to_string))
                .collect();
            Some(Installed {
                app_name: id.to_string(),
                title: title_of(id)
                    .or_else(|| Some(dir.file_name()?.to_string_lossy().into_owned()))?,
                exe: gog::case_insensitive(&amazon::fuel_exe(&fuel, &dir)?),
                args: join_args(&args),
                dir,
                store: Some("Amazon Games"),
            })
        })
        .collect()
}

/// The games the user added to Heroic themselves.
fn sideloaded(heroic: &Path) -> Vec<Installed> {
    list(&read(&heroic.join("sideload_apps/library.json"))["games"])
        .iter()
        .filter(|game| for_windows(&game["install"]))
        .filter_map(|game| {
            let exe = PathBuf::from(string(&game["install"], "executable")?);
            Some(Installed {
                app_name: string(game, "app_name")?.to_string(),
                title: string(game, "title")?.to_string(),
                dir: exe.parent()?.to_path_buf(),
                exe,
                args: String::new(),
                store: None,
            })
        })
        .collect()
}

fn with_settings(homes: &Homes, heroic: &Path, game: Installed) -> Found {
    let own = read(&heroic.join(format!("GamesConfig/{}.json", game.app_name)));
    let own = &own[&game.app_name];
    let defaults = &read(&heroic.join("config.json"))["defaultSettings"];
    let setting = |key: &str| string(own, key).or_else(|| string(defaults, key));

    let exe = string(own, "targetExe").map_or(game.exe, |exe| {
        let exe = homes.expand(exe);
        if exe.is_absolute() {
            exe
        } else {
            game.dir.join(exe)
        }
    });
    let options = own
        .get("enviromentOptions") // Heroic's spelling.
        .or_else(|| defaults.get("enviromentOptions"));
    let env_vars = options
        .map_or(&[][..], list)
        .iter()
        .filter_map(|option| {
            let value = option.get("value")?.as_str()?;
            Some((string(option, "key")?.to_string(), value.to_string()))
        })
        .collect();
    let args = [Some(game.args.as_str()), setting("launcherArgs")]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|args| !args.is_empty() && split_launch_args(args).is_ok())
        .collect::<Vec<_>>()
        .join(" ");
    let runner = own
        .get("wineVersion")
        .or_else(|| defaults.get("wineVersion"))
        .and_then(|version| runner_name(Path::new(string(version, "bin")?)));
    let played = &read(&heroic.join("store/timestamp.json"))[&game.app_name];

    Found {
        key: format!("heroic:{}", game.app_name),
        launcher: Launcher::Heroic,
        name: game.title,
        exe_path: exe,
        prefix_path: setting("winePrefix").map_or_else(
            || homes.home.join("Games/Heroic/Prefixes/default"),
            |prefix| homes.expand(prefix),
        ),
        runner,
        env_vars,
        launch_args: args,
        umu_id: setting("umuGameId").map(str::to_string),
        store: game.store,
        // Heroic counts minutes.
        playtime_secs: played["totalPlayed"].as_f64().unwrap_or(0.0) as u64 * 60,
        last_played: string(played, "lastPlayed").and_then(seconds),
    }
}

/// `…/GE-Proton9-20/proton` and `…/wine-ge-8-26/bin/wine` → the build's name.
fn runner_name(bin: &Path) -> Option<String> {
    let dir = bin.parent()?;
    let dir = if dir.ends_with("bin") {
        dir.parent()?
    } else {
        dir
    };
    Some(dir.file_name()?.to_string_lossy().into_owned())
}

/// `2026-10-18T09:30:00.000Z`, or the like without the letters, in seconds
/// since the Unix epoch.
pub(crate) fn seconds(iso: &str) -> Option<u64> {
    let number = |range: std::ops::Range<usize>| iso.get(range)?.parse::<i64>().ok();
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let time = number(11..13)? * 3600 + number(14..16)? * 60 + number(17..19)?;
    // Howard Hinnant's days_from_civil, the way back of `backup::civil`.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    u64::try_from((era * 146_097 + day_of_era - 719_468) * 86_400 + time).ok()
}
