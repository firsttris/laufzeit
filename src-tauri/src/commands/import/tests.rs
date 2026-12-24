use super::*;
use crate::test_util::TestDir;
use serde_json::json;

fn homes(dir: &Path) -> Homes {
    Homes {
        home: dir.to_path_buf(),
        config: dir.join(".config"),
        data: dir.join(".local/share"),
    }
}

fn write(path: &Path, content: impl ToString) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content.to_string()).unwrap();
}

fn runner(id: &str) -> Runner {
    serde_json::from_value(json!({
        "id": id, "name": id, "path": format!("/r/{id}"), "kind": "proton", "family": "GE-Proton", "latest": false,
    }))
    .unwrap()
}

/// A Heroic with one game of each kind.
fn heroic(home: &Path) -> PathBuf {
    let heroic = home.join(".config/heroic");
    let games = home.join("Games/Heroic");
    write(
        &heroic.join("config.json"),
        json!({ "defaultSettings": {
            "winePrefix": "~/Games/Heroic/Prefixes/shared",
            "wineVersion": { "bin": "/t/proton/GE-Proton9-1/proton", "type": "proton" },
            "enviromentOptions": [{ "key": "DEFAULT", "value": "1" }],
        }}),
    );
    write(
        &heroic.join("legendaryConfig/legendary/installed.json"),
        json!({
            "Quail": {
                "title": "Quail Quest", "install_path": games.join("Quail"),
                "executable": "Bin/Quail.exe", "launch_parameters": "-epic", "platform": "Windows",
                "is_dlc": false,
            },
            "Addon": {
                "title": "Addon", "install_path": games.join("Quail"),
                "executable": "Bin/Quail.exe", "platform": "Windows", "is_dlc": true,
            },
            "Gone": {
                "title": "Gone", "install_path": games.join("Gone"),
                "executable": "gone.exe", "platform": "Windows", "is_dlc": false,
            },
        }),
    );
    // Epic says `Bin`, the disk `bin`.
    write(&games.join("Quail/bin/Quail.exe"), "");
    write(
        &heroic.join("GamesConfig/Quail.json"),
        json!({
            "Quail": {
                "winePrefix": home.join("Games/Heroic/Prefixes/Quail"),
                "wineVersion": { "bin": "/t/wine/wine-ge-8-26/bin/wine", "type": "wine" },
                "enviromentOptions": [{ "key": "DXVK_ASYNC", "value": "1" }],
                "launcherArgs": "-windowed",
                "umuGameId": "umu-42",
            },
            "version": "v0",
        }),
    );
    std::fs::create_dir_all(home.join("Games/Heroic/Prefixes/Quail/pfx/drive_c")).unwrap();
    write(
        &heroic.join("store/timestamp.json"),
        json!({ "Quail": { "lastPlayed": "2026-10-18T08:30:00.000Z", "totalPlayed": 90 } }),
    );

    write(
        &heroic.join("gog_store/installed.json"),
        json!({ "installed": [
            { "appName": "123", "platform": "windows", "install_path": games.join("Gog") },
            { "appName": "124", "platform": "linux", "install_path": games.join("Native") },
        ]}),
    );
    write(
        &games.join("Gog/goggame-123.info"),
        json!({ "name": "Gog Game", "playTasks": [
            { "isPrimary": true, "type": "FileTask", "path": "g.exe", "arguments": "-a \"b c\"" },
        ]}),
    );
    write(&games.join("Gog/g.exe"), "");

    write(
        &heroic.join("nile_config/nile/installed.json"),
        json!([{ "id": "amzn1", "path": games.join("Amazon") }]),
    );
    write(
        &heroic.join("nile_config/nile/library.json"),
        json!([{ "product": { "id": "amzn1", "title": "Prime Game" } }]),
    );
    write(
        &games.join("Amazon/fuel.json"),
        r#"{ "Main": { "Command": "a.exe", "Args": ["-x"], } }"#,
    );
    write(&games.join("Amazon/a.exe"), "");

    write(
        &heroic.join("sideload_apps/library.json"),
        json!({ "games": [
            { "app_name": "side1", "title": "My Game", "install": {
                "executable": home.join("mine/game.exe"), "platform": "Windows" } },
            { "app_name": "web", "title": "A Website", "browserUrl": "https://x", "install": {
                "platform": "Browser" } },
        ]}),
    );
    write(&home.join("mine/game.exe"), "");
    heroic
}

#[test]
fn finds_heroics_games_with_their_settings() {
    let home = TestDir::new("import-heroic");
    heroic(&home);
    let games = find_games(&homes(&home));
    let names: Vec<_> = games.iter().map(|g| (g.name.as_str(), g.store)).collect();
    assert_eq!(
        names,
        [
            ("Gog Game", Some("GOG")),
            ("My Game", None),
            ("Prime Game", Some("Amazon Games")),
            ("Quail Quest", Some("Epic Games")),
        ]
    );

    let quail = &games[3];
    assert_eq!(quail.key, "heroic:Quail");
    assert_eq!(
        quail.exe_path,
        home.join("Games/Heroic/Quail/bin/Quail.exe")
    );
    // Proton keeps the prefix itself in `pfx`.
    assert_eq!(
        quail.prefix_path,
        home.join("Games/Heroic/Prefixes/Quail/pfx")
    );
    assert_eq!(quail.runner.as_deref(), Some("wine-ge-8-26"));
    assert_eq!(quail.launch_args, "-epic -windowed");
    assert_eq!(quail.umu_id.as_deref(), Some("umu-42"));
    assert_eq!(
        quail.env_vars,
        HashMap::from([("DXVK_ASYNC".into(), "1".into())])
    );
    assert_eq!(quail.playtime_secs, 90 * 60);
    assert_eq!(quail.last_played, Some(1_792_312_200));

    // What isn't set for a game is Heroic's default.
    let gog = &games[0];
    assert_eq!(gog.launch_args, "-a \"b c\"");
    assert_eq!(gog.runner.as_deref(), Some("GE-Proton9-1"));
    assert_eq!(gog.prefix_path, home.join("Games/Heroic/Prefixes/shared"));
    assert_eq!(
        gog.env_vars,
        HashMap::from([("DEFAULT".into(), "1".into())])
    );
}

#[test]
fn finds_the_games_of_a_flatpak() {
    let home = TestDir::new("import-flatpak");
    let native = heroic(&home);
    let own = home.join(".var/app/com.heroicgameslauncher.hgl/config");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::rename(native, own.join("heroic")).unwrap();
    assert_eq!(find_games(&homes(&home)).len(), 4);
}

#[test]
fn finds_lutris_games_with_their_settings() {
    let home = TestDir::new("import-lutris");
    let data = home.join(".local/share/lutris");
    std::fs::create_dir_all(&data).unwrap();
    let database = rusqlite::Connection::open(data.join("pga.db")).unwrap();
    database
        .execute_batch(
            "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, slug TEXT, runner TEXT,
               directory TEXT, installed INTEGER, configpath TEXT, playtime REAL,
               lastplayed INTEGER, service TEXT);
             INSERT INTO games VALUES
               (1, 'Old Game', 'old-game', 'wine', '', 1, 'old-game-1', 1.5, 1700000000, NULL),
               (2, 'Relative', 'relative', 'wine', '~/rel', 1, 'relative-2', NULL, NULL, 'gog'),
               (3, 'Native', 'native', 'linux', '', 1, 'native-3', NULL, NULL, NULL),
               (4, 'Removed', 'removed', 'wine', '', 0, 'old-game-1', NULL, NULL, NULL),
               (5, 'Escaping', 'esc', 'wine', '', 1, '../x', NULL, NULL, NULL),
               (6, 'No file', 'none', 'wine', '', 1, 'none-6', NULL, NULL, NULL);",
        )
        .unwrap();
    let exe = home.join("Games/old/drive_c/Old/old.exe");
    write(&exe, "");
    write(&home.join("rel/rel.exe"), "");
    write(
        &home.join(".config/lutris/games/old-game-1.yml"),
        format!(
            "game:\n  exe: {}\n  args: -skip\nsystem:\n  env:\n    DXVK_HUD: fps\n    N: 1\n\
             wine:\n  version: GE-Proton9-1\n  overrides:\n    winmm: n,b\n",
            exe.display()
        ),
    );
    // Newer versions keep them with the data.
    write(
        &data.join("games/relative-2.yml"),
        "game:\n  exe: rel.exe\n  prefix: ~/pfx\n",
    );

    let games = find_games(&homes(&home));
    let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["Old Game", "Relative"]);
    let old = &games[0];
    // Its settings name no prefix; the exe is in one.
    assert_eq!(old.prefix_path, home.join("Games/old"));
    assert_eq!(old.launch_args, "-skip");
    assert_eq!(old.runner.as_deref(), Some("GE-Proton9-1"));
    assert_eq!(old.playtime_secs, 5400);
    assert_eq!(old.last_played, Some(1_700_000_000));
    assert_eq!(
        old.env_vars,
        HashMap::from([
            ("DXVK_HUD".into(), "fps".into()),
            ("N".into(), "1".into()),
            ("WINEDLLOVERRIDES".into(), "winmm=n,b".into()),
        ])
    );
    let relative = &games[1];
    assert_eq!(relative.exe_path, home.join("rel/rel.exe"));
    assert_eq!(relative.prefix_path, home.join("pfx"));
    assert_eq!(relative.store, Some("GOG"));
}

#[test]
fn without_the_launchers_or_with_broken_files_there_are_none() {
    let home = TestDir::new("import-none");
    assert!(find_games(&homes(&home)).is_empty());
    write(&home.join(".local/share/lutris/pga.db"), "no database");
    write(&home.join(".config/heroic/config.json"), "{");
    write(&home.join(".config/heroic/gog_store/installed.json"), "[]");
    assert!(find_games(&homes(&home)).is_empty());
}

#[test]
fn a_game_already_in_the_library_is_marked() {
    let home = TestDir::new("import-known");
    heroic(&home);
    let known: Game = serde_json::from_value(json!({
        "id": "6f2c1a3e-0000-4000-8000-000000000001", "name": "Mine", "runner_id": "r",
        "exe_path": home.join("mine/game.exe"), "prefix_path": "/p",
    }))
    .unwrap();
    let games = importable(find_games(&homes(&home)), &[known]);
    let marked: Vec<_> = games
        .iter()
        .filter(|game| game.in_library)
        .map(|game| game.name.as_str())
        .collect();
    assert_eq!(marked, ["My Game"]);
}

#[test]
fn a_game_keeps_its_runner_or_gets_the_newest() {
    let home = TestDir::new("import-runner");
    heroic(&home);
    let games = find_games(&homes(&home));
    let gog = &games[0];
    let runners = [runner("GE-Proton9-1"), runner("GE-Proton10-4")];
    assert_eq!(
        runner_for(gog, &runners),
        Ok(("GE-Proton9-1".into(), RunnerChoice::Fixed))
    );
    assert_eq!(
        runner_for(gog, &runners[1..]),
        Ok(("GE-Proton10-4".into(), RunnerChoice::Latest))
    );
    assert!(runner_for(gog, &[]).is_err());
}
