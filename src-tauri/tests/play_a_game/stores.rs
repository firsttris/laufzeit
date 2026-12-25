//! Games from the stores and from other launchers. The stores' tools are
//! stand-ins too, which keep the "cloud" in a folder.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::{json, Value};

use super::{give_to_nobody, is_root, runs, wait_until, Home};

/// Legendary 0.21.1's `sync-saves`, with its rules for which side is newer.
/// The cloud's save is `cloud/save`, its date the file's.
const LEGENDARY: &str = r#"#!/usr/bin/env python3
import json, os, shutil, sys, time
config = os.environ["LEGENDARY_CONFIG_PATH"]
if "launch" in sys.argv:
    game = os.path.dirname(config).split("/data/")[0] + "/games/quail"
    print(json.dumps({"game_executable": "quail.exe", "game_directory": game}))
    sys.exit()
if "sync-saves" not in sys.argv:
    sys.exit("not part of the stand-in")
app, option = sys.argv[3], sys.argv[4:]
installed = json.load(open(f"{config}/installed.json"))
game = installed[app]
if not game["save_path"]:
    game["save_path"] = os.environ["WINEPREFIX"] + "/drive_c/users/steamuser/Saved Games/Quail"
    os.makedirs(game["save_path"], exist_ok=True)
local, cloud = game["save_path"] + "/save", f"{config}/cloud/save"
date = lambda path: os.path.getmtime(path) if os.path.exists(path) else None
here, there = date(local), date(cloud)
say = lambda text: print("[cli] INFO: " + text, file=sys.stderr)
if len(option) == 2 and os.path.exists(f"{config}/hold"):
    open(f"{config}/working.new", "w").write(str(os.getpid()))
    os.rename(f"{config}/working.new", f"{config}/working")
    while os.path.exists(f"{config}/hold"):
        time.sleep(0.1)
dates = lambda: [say(f"- {side} save date: {time.strftime('%Y-%m-%d %H:%M:%S', time.localtime(when)) if when else 'N/A'}") for side, when in (("Cloud", there), ("Local", here))]
force = "--force-upload" in option or "--force-download" in option
def finish(source, dest, text):
    if source == cloud and os.path.exists(f"{config}/full"):
        say("Downloading remote savegame...")
        open(dest, "w").write("ha")
        sys.exit("OSError: [Errno 28] No space left on device")
    shutil.copy2(source, dest)
    say(text)
if here is None and there is None:
    say("No cloud or local savegame found.")
elif here and there and abs(here - there) < 60 and not force:
    say('Save game for "Quail" is up to date, skipping...')
elif "--force-download" in option or ("--force-upload" not in option and there and (not here or there > here)):
    say('Cloud save for "Quail" is newer:'); dates()
    if "--skip-download" not in option:
        finish(cloud, local, "Successfully completed savegame download.")
else:
    say('Local save for "Quail" is newer'); dates()
    if "--skip-upload" not in option:
        finish(local, cloud, "Finished uploading savegame.")
json.dump(installed, open(f"{config}/installed.json", "w"))
"#;

/// Legendary 0.21.1 with a game `Quail` and its DLC `QuailDlc`, whose
/// version in the store is `2`. While `offline` is there, only the list of
/// updates still arrives.
const LEGENDARY_DLC: &str = r#"#!/usr/bin/env python3
import json, os, sys
config, args = os.environ["LEGENDARY_CONFIG_PATH"], sys.argv[1:]
installed = json.load(open(f"{config}/installed.json"))
def install(app):
    if app not in installed and "--update-only" in args:
        sys.exit(f'[cli] ERROR: Update requested for "{app}", but app not installed!')
    installed[app] = {**installed["Quail"], "app_name": app, "version": "2"}
    json.dump(installed, open(f"{config}/installed.json", "w"))
if "--tsv" in args:
    print("App name\tApp title\tInstalled version\tAvailable version\tUpdate available")
    for app, game in installed.items():
        print(f"{app}\t{app}\t{game['version']}\t2\t{game['version'] != '2'}")
elif "list-installed" in args:
    print(json.dumps(list(installed.values())))
elif os.path.exists(f"{config}/offline"):
    print("[Core] ERROR: HTTP request for login failed: ConnectionError(...)", file=sys.stderr)
    sys.exit("[cli] ERROR: Login failed! Cannot continue with download process.")
elif installed.get(args[2], {}).get("version") != "2":
    install(args[2])
    if args[2] == "Quail" and "--skip-dlcs" not in args:
        install("QuailDlc")
"#;

/// An update or repair that goes on for as long as `hold` is there.
const GOGDL: &str = r#"#!/bin/sh
hold="$GOGDL_CONFIG_PATH/hold"
touch "$GOGDL_CONFIG_PATH/working"
for _ in $(seq 600); do [ -e "$hold" ] && sleep 0.1; done
"#;

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn minutes_from_now(minutes: i64) -> SystemTime {
    let distance = Duration::from_secs(minutes.unsigned_abs() * 60);
    if minutes < 0 {
        SystemTime::now() - distance
    } else {
        SystemTime::now() + distance
    }
}

impl Home {
    /// Writes a save, last changed `minutes` from now.
    fn save(&self, path: &Path, content: &str, minutes: i64) {
        write(path, content);
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(minutes_from_now(minutes)).unwrap();
        self.hand_over();
    }

    fn hand_over(&self) {
        if is_root() {
            give_to_nobody(self.dir.path());
        }
    }

    fn tool(&self, name: &str, script: &str) {
        let path = self.data(&format!("helpers/{name}"));
        write(&path, script);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A library with one game, installed from `store`.
    fn with_store_game(store: &str) -> Self {
        let home = Home::new();
        let dir = home.path("games/quail");
        write(&dir.join("quail.exe"), "");
        let config = json!({
            "runners_dir": home.data("runners"),
            "prefixes": [],
            "games": [{
                "id": "6f2c1a3e-0000-4000-8000-000000000001",
                "name": "Quail",
                "exe_path": dir.join("quail.exe"),
                "prefix_path": home.path("a"),
                "runner_id": "stand-in",
                "store": { "store": store, "app_name": "Quail", "install_path": dir },
            }],
        });
        write(
            &home.path("config/com.tristan.laufzeit/config.json"),
            &config.to_string(),
        );
        home.hand_over();
        home
    }

    /// The same from Epic, with cloud saves and two prefixes, `a` and `b`.
    fn with_cloud_saves() -> Self {
        let home = Self::with_store_game("epic");
        home.tool("legendary-0.21.1", LEGENDARY);
        let config = home.data("stores/epic/legendary");
        let installed = json!({ "Quail": { "title": "Quail", "save_path": null } });
        write(&config.join("installed.json"), &installed.to_string());
        let folder = json!({ "CloudSaveFolder": { "value": "{UserSavedGames}/Quail" } });
        let metadata = json!({ "metadata": { "customAttributes": folder } });
        write(&config.join("metadata/Quail.json"), &metadata.to_string());
        fs::create_dir_all(config.join("cloud")).unwrap();
        for prefix in ["a", "b"] {
            write(&home.path(prefix).join("user.reg"), "");
            fs::create_dir_all(home.path(prefix).join("drive_c/users/steamuser")).unwrap();
        }
        home.hand_over();
        home
    }

    /// The same from Epic, at `version`, with a DLC that isn't installed.
    fn with_new_dlc(version: &str) -> Self {
        let home = Self::with_store_game("epic");
        home.tool("legendary-0.21.1", LEGENDARY_DLC);
        let config = home.data("stores/epic/legendary");
        let installed = json!({ "Quail": { "app_name": "Quail", "version": version,
            "install_path": home.path("games/quail"), "executable": "quail.exe" } });
        write(&config.join("installed.json"), &installed.to_string());
        let assets = json!({ "Windows": [{ "app_name": "QuailDlc", "catalog_item_id": "dlc" }] });
        write(&config.join("assets.json"), &assets.to_string());
        let metadata = json!({ "metadata": { "dlcItemList": [{ "id": "dlc" }] } });
        write(&config.join("metadata/Quail.json"), &metadata.to_string());
        let library = json!([{ "app_name": "Quail", "title": "Quail", "cover_url": null }]);
        let library_file = home.data("stores/epic/library.json");
        write(&library_file, &library.to_string());
        home.hand_over();
        home
    }

    fn cloud_save(&self) -> PathBuf {
        self.data("stores/epic/legendary/cloud/save")
    }

    fn sync(&self) -> Value {
        self.json(&["game", "saves", "sync", "quail"])
    }
}

fn save_in(prefix: PathBuf) -> PathBuf {
    prefix.join("drive_c/users/steamuser/Saved Games/Quail/save")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

#[test]
fn the_command_line_syncs_the_saves() {
    let home = Home::with_cloud_saves();
    home.save(&save_in(home.path("a")), "one", 0);
    let mut sync = home.start(&["game", "saves", "sync", "quail"]);
    wait_until("the saves are in the cloud, or it failed", || {
        let errors = read(&home.path("stderr"));
        let panicked = errors.lines().find(|line| line.contains("panicked"));
        assert_eq!(panicked, None, "{errors}");
        sync.0.try_wait().unwrap().is_some()
    });
    assert_eq!(read(&home.cloud_save()), "one");
}

#[test]
fn a_restored_save_isnt_undone_by_the_next_sync() {
    let home = Home::with_cloud_saves();
    let save = save_in(home.path("a"));
    home.save(&save, "before the boss", -60);
    home.json(&["game", "saves", "backup", "quail"]);
    home.save(&save, "after the boss", 0);
    assert_eq!(home.sync(), "uploaded");

    home.json(&["game", "saves", "restore", "quail", "1"]);
    assert_eq!(read(&save), "before the boss");
    let result = home.sync();
    assert_eq!(read(&save), "before the boss", "the sync said {result}");
    assert_eq!(result, "conflict");
}

#[test]
fn a_game_back_in_its_first_prefix_syncs_the_saves_there() {
    let home = Home::with_cloud_saves();
    let (a, b) = (home.path("a"), home.path("b"));
    let move_to = |prefix: &Path| {
        home.json(&[
            "game",
            "edit",
            "quail",
            "--prefix",
            prefix.to_str().unwrap(),
        ])
    };
    home.save(&save_in(a.clone()), "one", -60);
    assert_eq!(home.sync(), "uploaded");
    move_to(&b);
    assert_eq!(home.sync(), "downloaded");
    assert_eq!(read(&save_in(b)), "one");

    move_to(&a);
    home.save(&save_in(a), "two", 10);
    assert_eq!(home.sync(), "uploaded");
    assert_eq!(read(&home.cloud_save()), "two");
}

#[test]
fn saves_changed_on_both_sides_since_a_sync_that_found_none_are_a_conflict() {
    let home = Home::with_cloud_saves();
    let save = save_in(home.path("a"));
    assert_eq!(home.sync(), "up_to_date");
    home.save(&save, "played here", 10);
    home.save(&home.cloud_save(), "played elsewhere", 20);
    let result = home.sync();
    assert_eq!(read(&save), "played here", "the sync said {result}");
    assert_eq!(result, "conflict");
}

#[test]
fn a_save_that_only_half_arrived_doesnt_replace_the_clouds() {
    let home = Home::with_cloud_saves();
    let save = save_in(home.path("a"));
    home.save(&save, "one", -60);
    assert_eq!(home.sync(), "uploaded");
    home.save(&home.cloud_save(), "played elsewhere", -10);
    let full = home.data("stores/epic/legendary/full");
    write(&full, "");
    let failed = home.run(&["game", "saves", "sync", "quail"]);
    assert!(!failed.status.success());
    assert_eq!(read(&save), "ha");

    fs::remove_file(full).unwrap();
    let result = home.sync();
    let cloud = read(&home.cloud_save());
    assert_eq!(cloud, "played elsewhere", "the sync said {result}");
    assert_eq!(result, "conflict");
}

#[test]
fn a_games_update_brings_its_new_dlc() {
    let home = Home::with_new_dlc("1");
    home.json(&["store", "update", "quail"]);
    let installed = read(&home.data("stores/epic/legendary/installed.json"));
    assert!(installed.contains("QuailDlc"), "{installed}");
}

#[test]
fn dlc_that_lacked_a_connection_is_still_an_update() {
    let home = Home::with_new_dlc("2");
    let offline = home.data("stores/epic/legendary/offline");
    write(&offline, "");
    // Legendary finds nothing to do for the game before it needs a login.
    let tool = LEGENDARY_DLC.replace(
        "elif os.path.exists",
        "elif args[2] != 'Quail' and os.path.exists",
    );
    home.tool("legendary-0.21.1", &tool);
    home.hand_over();
    home.run(&["store", "update", "quail"]);
    fs::remove_file(offline).unwrap();

    let updates = home.json(&["store", "update", "--check"]);
    assert!(updates.to_string().contains("Quail"), "{updates}");
    home.json(&["store", "update", "quail"]);
    let updates = home.json(&["store", "update", "--check"]);
    assert!(!updates.to_string().contains("Quail"), "{updates}");
}

/// A game whose saves are on their way to the cloud after it was stopped, and
/// the process of the tool that brings them there.
fn stopped_and_syncing(home: &Home) -> (super::Running, u32) {
    let id = "6f2c1a3e-0000-4000-8000-000000000001";
    home.json(&["game", "saves", "cloud", id, "on"]);
    let (launch, _) = home.launch("quail", "a");
    home.save(&save_in(home.path("a")), "one", 0);
    let tool = home.data("stores/epic/legendary");
    write(&tool.join("hold"), "");
    home.hand_over();
    home.json(&["game", "stop", "quail"]);
    wait_until("the upload starts", || tool.join("working").exists());
    let pid = read(&tool.join("working")).trim().parse().unwrap();
    (launch, pid)
}

#[test]
fn quitting_lets_the_saves_reach_the_cloud() {
    let home = Home::with_cloud_saves();
    let (launch, _) = stopped_and_syncing(&home);
    home.signal("game launch quail", libc::SIGTERM);
    std::thread::sleep(Duration::from_secs(1));
    fs::remove_file(home.data("stores/epic/legendary/hold")).unwrap();
    launch.finish();
    assert_eq!(read(&home.cloud_save()), "one");
    assert_eq!(home.sync(), "up_to_date");
}

#[test]
fn a_sync_that_hangs_ends_with_laufzeit() {
    let home = Home::with_cloud_saves();
    let (launch, tool) = stopped_and_syncing(&home);
    home.signal("game launch quail", libc::SIGTERM);
    launch.finish();
    assert!(!runs(tool), "the store's tool goes on");
}

#[test]
fn a_game_isnt_uninstalled_while_its_repaired() {
    let home = Home::with_store_game("gog");
    home.tool("gogdl-1.4.1", GOGDL);
    let info = home.path("games/quail/goggame-Quail.info");
    write(&info, "{}");
    let tool = home.data("stores/gog/gogdl");
    write(&tool.join("hold"), "");
    home.hand_over();

    let _repair = home.start(&["store", "repair", "quail"]);
    wait_until("the repair starts", || tool.join("working").exists());
    let uninstall = home.run(&["store", "uninstall", "quail"]);
    fs::remove_file(tool.join("hold")).unwrap();
    assert!(info.is_file(), "deleted while gogdl works on it");
    assert!(!uninstall.status.success());
}

/// gogdl 1.4.1 with a game in English and German. It installs any language it
/// knows, without a word when the game doesn't have it.
const GOGDL_INSTALL: &str = r#"#!/usr/bin/env python3
import json, os, sys
args = sys.argv[1:]
if "auth" in args:
    print(json.dumps({"access_token": "a", "refresh_token": "r", "user_id": "1"}))
elif "info" in args:
    size = {"download_size": 1, "disk_size": 1}
    print(json.dumps({"size": {"*": size}, "dlcs": [], "folder_name": "Quail",
        "languages": ["en-US", "de-DE"], "dependencies": []}))
elif "download" in args:
    game = args[args.index("--path") + 1] + "/Quail"
    os.makedirs(game, exist_ok=True)
    open(f"{game}/quail.exe", "w").close()
    open(f"{game}/lang", "w").write(args[args.index("--lang") + 1])
    task = {"isPrimary": True, "type": "FileTask", "path": "quail.exe"}
    json.dump({"gameId": "1", "playTasks": [task]}, open(f"{game}/goggame-1.info", "w"))
"#;

#[test]
fn a_gog_game_isnt_installed_in_a_language_it_lacks() {
    let home = Home::new();
    home.tool("gogdl-1.4.1", GOGDL_INSTALL);
    let library = json!([{ "app_name": "1", "title": "Quail", "cover_url": null }]);
    write(&home.data("stores/gog/library.json"), &library.to_string());
    home.hand_over();
    let dir = home.path("games");
    let install = |language| {
        home.run(&[
            "store",
            "install",
            "quail",
            "--dir",
            dir.to_str().unwrap(),
            "--runner",
            "stand-in",
            "--language",
            language,
        ])
    };
    let french = install("fr-FR");
    let said = home.all_output(&french);
    assert!(!french.status.success(), "installed: {said}");
    assert!(said.contains("de-DE, en-US"), "{said}");
    let german = install("de-DE");
    assert!(german.status.success(), "{}", home.all_output(&german));
    assert_eq!(read(&dir.join("Quail/lang")), "de-DE");
}

#[test]
fn a_game_two_launchers_have_is_taken_over_once() {
    let home = Home::new();
    let exe = home.path("games/quake.exe");
    let heroic = json!({ "games": [{ "app_name": "quake", "title": "Quake", "install": {
        "executable": exe, "platform": "Windows" } }] });
    write(
        &home.path("config/heroic/sideload_apps/library.json"),
        &heroic.to_string(),
    );
    let lutris = home.path("data/lutris");
    write(
        &lutris.join("games/quake-1.yml"),
        &format!("game:\n  exe: {}\n", exe.display()),
    );
    rusqlite::Connection::open(lutris.join("pga.db"))
        .unwrap()
        .execute_batch(
            "CREATE TABLE games (name TEXT, slug TEXT, runner TEXT, installed INTEGER, configpath TEXT);
             INSERT INTO games VALUES ('Quake', 'quake', 'wine', 1, 'quake-1');",
        )
        .unwrap();
    home.hand_over();

    home.json(&["game", "import", "--all"]);
    let games = home.json(&["game", "list"]);
    assert_eq!(games.as_array().unwrap().len(), 1, "{games}");
}
