use super::amazon::Nile;
use super::download::run_install;
use super::epic::Legendary;
use super::install::*;
use super::install_defaults::*;
use super::launch::*;
use super::library::*;
use super::partial::*;
use super::running::*;
use super::sync::{read_left_out, split_known};
use super::tools::*;
use super::uninstall::*;
use crate::config::AppConfig;
use crate::error::AppError;
use crate::lock::LockExt;
use crate::models::{Game, PrefixInfo, StoreKind, StoreLink, StoresConfig};
use crate::test_util::TestDir;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn entry(app_name: &str, title: &str, cover: Option<&str>) -> StoreLibraryEntry {
    StoreLibraryEntry {
        app_name: app_name.to_string(),
        title: title.to_string(),
        cover_url: cover.map(str::to_string),
    }
}

fn game(id: &str, store: Option<(StoreKind, &str)>) -> Game {
    let mut game: Game = serde_json::from_value(serde_json::json!({
        "id": id,
        "name": "A game",
        "exe_path": "/g/game.exe",
        "prefix_path": "/p",
        "runner_id": "r",
    }))
    .unwrap();
    game.store = store.map(|(store, app_name)| StoreLink {
        store,
        app_name: app_name.to_string(),
        install_path: None,
        prerequisites: Vec::new(),
        cloud_saves: false,
        content: Default::default(),
    });
    game
}

const INSTALLED_ID: &str = "6f2c1a3e-0000-4000-8000-000000000001";

#[test]
fn joins_the_library_with_the_installed_games() {
    let entries = [
        entry("Lantern", "Hollow Lantern", None),
        entry("Ashen", "Ashen Road", None),
    ];
    let games = [
        game(INSTALLED_ID, Some((StoreKind::Epic, "Lantern"))),
        // A game added by hand with the same name is no store game.
        game("6f2c1a3e-0000-4000-8000-000000000002", None),
    ];
    let listed = store_games(StoreKind::Epic, &entries, &games, &BTreeSet::new(), None);
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].game_id.as_deref(), Some(INSTALLED_ID));
    assert_eq!(listed[0].title, "Hollow Lantern");
    assert_eq!(listed[1].game_id, None);
    assert!(listed.iter().all(|g| g.cover_path.is_none()));
}

#[test]
fn shows_a_cover_once_it_is_cached() {
    let artwork = TestDir::new("artwork");
    let entries = [
        entry(
            "Lantern",
            "Hollow Lantern",
            Some("https://cdn1.epicgames.com/a.jpg?h=600"),
        ),
        entry(
            "Ashen",
            "Ashen Road",
            Some("https://cdn1.epicgames.com/b.png"),
        ),
        entry("Iron", "Iron Vale", None),
    ];
    fs::write(artwork.join("store-epic-Lantern.jpg"), b"jpg").unwrap();
    let listed = store_games(
        StoreKind::Epic,
        &entries,
        &[],
        &BTreeSet::new(),
        Some(&artwork),
    );
    assert_eq!(
        listed[0].cover_path.as_deref(),
        Some(artwork.join("store-epic-Lantern.jpg").to_str().unwrap())
    );
    // Not downloaded (yet), or none at all.
    assert_eq!(listed[1].cover_path, None);
    assert_eq!(listed[2].cover_path, None);
}

#[test]
fn cover_files_live_in_the_artwork_folder() {
    let path = cover_cache_path(
        Path::new("/data/artwork"),
        StoreKind::Epic,
        &entry(
            "../../etc/passwd",
            "x",
            Some("https://cdn1.epicgames.com/a.webp"),
        ),
    )
    .unwrap();
    assert_eq!(
        path,
        PathBuf::from("/data/artwork/store-epic-______etc_passwd.webp")
    );
    assert_eq!(
        cover_cache_path(Path::new("/a"), StoreKind::Epic, &entry("X", "x", None)),
        None
    );
}

#[test]
fn file_names_keep_only_safe_characters() {
    assert_eq!(file_safe("Fortnite"), "Fortnite");
    assert_eq!(file_safe("a1b2-c_d"), "a1b2-c_d");
    assert_eq!(file_safe("a b/c.d"), "a_b_c_d");
}

#[test]
fn the_library_cache_survives_a_round_trip() {
    let entries = vec![entry(
        "Lantern",
        "Hollow Lantern",
        Some("https://cdn1.epicgames.com/a.jpg"),
    )];
    let raw = serde_json::to_vec(&entries).unwrap();
    let back: Vec<StoreLibraryEntry> = serde_json::from_slice(&raw).unwrap();
    assert_eq!(back, entries);
    // An entry from before covers were cached still reads.
    let old: Vec<StoreLibraryEntry> =
        serde_json::from_str(r#"[{"app_name":"A","title":"B"}]"#).unwrap();
    assert_eq!(old[0].cover_url, None);
}

#[test]
fn a_game_from_before_stores_has_none() {
    let game = game(INSTALLED_ID, None);
    assert_eq!(game.store, None);
    let linked: Game = serde_json::from_value(serde_json::json!({
        "id": INSTALLED_ID,
        "name": "A game",
        "exe_path": "/g/game.exe",
        "prefix_path": "/p",
        "runner_id": "r",
        "store": { "store": "epic", "app_name": "Lantern" },
    }))
    .unwrap();
    let link = linked.store.unwrap();
    assert_eq!(link.store, StoreKind::Epic);
    assert!(link.prerequisites.is_empty());
    assert_eq!(link.install_path, None);
}

#[test]
fn an_installed_store_game_is_added_once() {
    let mut config: AppConfig =
        serde_json::from_value(serde_json::json!({ "runners_dir": "/r" })).unwrap();
    let first = game(
        "3f1c2a52-9a43-4f53-9a8e-1b2c3d4e5f60",
        Some((StoreKind::Gog, "1")),
    );
    add_installed(&mut config, &first).unwrap();
    assert_eq!(config.games.len(), 1);
    assert!(config.library.activity["gog:1"].added_at.is_some());
    // The same store entry, installed by another Laufzeit meanwhile.
    let second = game(
        "9b0e8a11-0000-4000-8000-000000000001",
        Some((StoreKind::Gog, "1")),
    );
    assert!(add_installed(&mut config, &second).is_err());
    assert_eq!(config.games.len(), 1);
}

#[test]
fn a_stores_install_lock_is_held_across_processes_and_names_the_game() {
    let dir = TestDir::new("install-lock");
    let path = dir.join("stores/gog/install.lock");
    let held = claim_install_lock(&path, "1207658924").unwrap().unwrap();
    // A second open file stands for another process: flock locks are per
    // open file, so it can't take it either.
    assert_eq!(
        claim_install_lock(&path, "other").unwrap().unwrap_err(),
        "1207658924"
    );
    drop(held);
    assert!(claim_install_lock(&path, "other").unwrap().is_ok());
}

#[test]
fn a_store_games_prerequisites_are_marked_installed_in_the_given_config() {
    let mut config: AppConfig =
        serde_json::from_value(serde_json::json!({ "runners_dir": "/r" })).unwrap();
    let mut with_prereqs = game(
        "3f1c2a52-9a43-4f53-9a8e-1b2c3d4e5f60",
        Some((StoreKind::Gog, "1")),
    );
    with_prereqs.store.as_mut().unwrap().prerequisites =
        serde_json::from_value(serde_json::json!([
            { "name": "VC++", "path": "redist/vcredist.exe", "installed": false }
        ]))
        .unwrap();
    let id = with_prereqs.id;
    config.games.push(with_prereqs);
    // A change made meanwhile by another process, in the config read now.
    config
        .library
        .create_category("Added during launch")
        .unwrap();
    mark_installed(&mut config, id);
    assert!(config.games[0].store.as_ref().unwrap().prerequisites[0].installed);
    assert_eq!(config.library.categories.len(), 1);
    // An unknown game changes nothing.
    mark_installed(&mut config, uuid::Uuid::new_v4());
}

#[test]
fn the_stores_folder_is_closed_to_other_users() {
    use std::os::unix::fs::PermissionsExt;
    let dir = crate::test_util::TestDir::new("stores-mode");
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let new = dir.join("data/stores");
    make_private_dir(&new);
    assert_eq!(mode(&new), 0o700);
    fs::set_permissions(&new, fs::Permissions::from_mode(0o755)).unwrap();
    make_private_dir(&new);
    assert_eq!(mode(&new), 0o700);
}

fn cached(app_name: &str, cover: bool) -> StoreLibraryEntry {
    StoreLibraryEntry {
        app_name: app_name.into(),
        title: app_name.into(),
        cover_url: cover.then(|| "https://images.gog.com/x.jpg".into()),
    }
}

#[test]
fn a_sync_only_looks_up_games_it_does_not_know() {
    let known = vec![cached("1", true), cached("2", false), cached("gone", true)];
    let ids = ["1", "2", "3"].map(String::from).to_vec();
    let (entries, unknown) = split_known(known, ids);
    let names: Vec<_> = entries.iter().map(|e| e.app_name.as_str()).collect();
    assert_eq!(names, ["1"]);
    assert_eq!(unknown, ["2", "3"]);
}

#[test]
fn recognizes_a_full_disk_in_every_tools_words() {
    for log in [
        "[cli] FATAL: Not enough available disk space! 12.00 GiB < 40.00 GiB",
        "Unable to proceed, Not enough disk space",
        "ERROR [IM]:\t Not enough space available",
        "OSError: [Errno 28] No space left on device",
    ] {
        assert!(disk_full(log), "{log}");
    }
    // Only a warning: the install goes on.
    assert!(!disk_full(
        "WARNING: Potentially not enough available disk space!"
    ));
}

#[test]
fn notes_the_one_folder_an_install_made() {
    let dirs = |names: &[&str]| -> BTreeSet<PathBuf> {
        names
            .iter()
            .map(|name| Path::new("/g").join(name))
            .collect()
    };
    let mut partial = BTreeMap::new();
    let own = Some(Path::new("/g/New"));
    note_partial(
        &mut partial,
        "a",
        own,
        &dirs(&["Old"]),
        &dirs(&["Old", "New"]),
    );
    assert_eq!(partial["a"], Path::new("/g/New"));
    // Going on with it later makes no folder; it's still the same one.
    note_partial(&mut partial, "a", own, &dirs(&["New"]), &dirs(&["New"]));
    assert_eq!(partial["a"], Path::new("/g/New"));
}

#[test]
fn never_notes_a_folder_something_else_made_meanwhile() {
    let dirs = |names: &[&str]| -> BTreeSet<PathBuf> {
        names
            .iter()
            .map(|name| Path::new("/g").join(name))
            .collect()
    };
    let mut partial = BTreeMap::new();
    // Failed before it made its folder, while the user copied one there.
    let own = Some(Path::new("/g/Own"));
    note_partial(&mut partial, "a", own, &dirs(&[]), &dirs(&["Backup"]));
    note_partial(&mut partial, "a", None, &dirs(&[]), &dirs(&["Backup"]));
    assert!(partial.is_empty());
    // Both made one: its own is the one to delete.
    note_partial(
        &mut partial,
        "a",
        own,
        &dirs(&[]),
        &dirs(&["Backup", "Own"]),
    );
    assert_eq!(partial["a"], Path::new("/g/Own"));
    // A game folder two levels deep goes with the one above it.
    let deep = Some(Path::new("/g/Studio/Game"));
    note_partial(&mut partial, "b", deep, &dirs(&[]), &dirs(&["Studio"]));
    assert_eq!(partial["b"], Path::new("/g/Studio"));
}

#[test]
fn a_games_folder_goes_with_everything_in_it() {
    let dir = TestDir::new("delete-game");
    let game = dir.join("Game");
    fs::create_dir_all(game.join("data/deep")).unwrap();
    fs::write(game.join("data/deep/a.pak"), "x").unwrap();
    fs::write(game.join("game.exe"), "x").unwrap();
    let info = game.join("goggame-1.info");
    fs::write(&info, "{}").unwrap();
    let elsewhere = dir.join("saves");
    fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, game.join("saves")).unwrap();
    delete_game_dir(&game, &info, &[]).unwrap();
    assert!(!game.exists());
    assert!(elsewhere.is_dir());
}

#[test]
fn tells_the_free_space_of_a_folder_yet_to_be_made() {
    let dir = TestDir::new("free-space");
    assert!(free_disk_space(dir.join("not/yet")).is_some());
    assert_eq!(free_disk_space(PathBuf::from("relative")), None);
}

/// A stand-in for a store's tool. Written by a process of its own: one this
/// one had open for writing can't be started while another test forks.
fn fake_tool(path: &Path, script: &str) {
    let status = std::process::Command::new("sh")
        .args(["-c", r#"printf %s "$1" > "$0" && chmod +x "$0""#])
        .arg(path)
        .arg(format!("#!/bin/sh\n{script}"))
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn epic_forgets_a_game_whose_files_are_gone_before_installing_it_again() {
    let dir = TestDir::new("epic-forget");
    let legendary = Legendary {
        binary: dir.join("legendary"),
        config_dir: dir.join("config"),
    };
    let game_dir = dir.join("Game");
    fs::create_dir_all(&game_dir).unwrap();
    fs::write(game_dir.join("a.exe"), "x").unwrap();
    let calls = dir.join("calls");
    fake_tool(
        &legendary.binary,
        &format!(
            r#"echo "$@" >> '{}'
echo '[{{"app_name": "Lantern", "install_path": "{}", "executable": "a.exe"}}]'"#,
            calls.display(),
            game_dir.display()
        ),
    );
    let uninstalled = || {
        fs::read_to_string(&calls)
            .unwrap_or_default()
            .lines()
            .any(|line| line.contains("uninstall Lantern") && line.contains("--keep-files"))
    };
    tauri::async_runtime::block_on(async {
        forget_missing_epic(&legendary, "Lantern").await;
        assert!(!uninstalled(), "its files are there");
        fs::remove_dir_all(&game_dir).unwrap();
        forget_missing_epic(&legendary, "Lantern").await;
        assert!(uninstalled());
    });
}

#[test]
fn amazon_forgets_a_game_whose_files_are_gone_before_installing_it_again() {
    let dir = TestDir::new("amazon-forget");
    let nile = Nile {
        binary: dir.join("nile"),
        config_dir: dir.join("config"),
    };
    let game_dir = dir.join("Game");
    fs::create_dir_all(&game_dir).unwrap();
    fs::create_dir_all(nile.files_dir()).unwrap();
    fs::write(
        nile.files_dir().join("installed.json"),
        serde_json::json!([{ "id": "amzn1", "path": game_dir }]).to_string(),
    )
    .unwrap();
    let calls = dir.join("calls");
    fake_tool(
        &nile.binary,
        &format!(r#"echo "$@" >> '{}'"#, calls.display()),
    );
    let called = || fs::read_to_string(&calls).unwrap_or_default();
    tauri::async_runtime::block_on(async {
        forget_missing_amazon(&nile, "amzn1").await;
        assert_eq!(called(), "", "its files are there");
        fs::remove_dir_all(&game_dir).unwrap();
        forget_missing_amazon(&nile, "amzn1").await;
        assert_eq!(called(), "uninstall amzn1\n");
    });
}

#[test]
fn a_leftover_folder_with_something_of_the_library_in_it_is_kept() {
    let dir = TestDir::new("leftover-in-use");
    let leftover = dir.join("disk/Jotun");
    fs::create_dir_all(leftover.join("pfx")).unwrap();
    fs::write(leftover.join("jotun.exe"), "x").unwrap();
    std::os::unix::fs::symlink(dir.join("disk"), dir.join("Games")).unwrap();
    let empty: AppConfig =
        serde_json::from_value(serde_json::json!({ "runners_dir": "/r" })).unwrap();
    assert!(!in_library(&empty, &leftover));

    let mut added = empty.clone();
    added.games.push(game(INSTALLED_ID, None));
    added.games[0].exe_path = leftover.join("jotun.exe");
    assert!(in_library(&added, &leftover));
    // The same folder by another way.
    assert!(in_library(&added, &dir.join("Games/Jotun")));

    let mut prefix = empty.clone();
    prefix.prefixes.push(PrefixInfo {
        path: leftover.join("pfx"),
    });
    assert!(in_library(&prefix, &leftover));
}

#[test]
fn uninstalling_keeps_a_prefix_inside_the_games_folder() {
    let dir = TestDir::new("delete-game-prefix");
    let game = dir.join("Game");
    let saves = game.join("pfx/drive_c/users/steamuser/save.dat");
    fs::create_dir_all(saves.parent().unwrap()).unwrap();
    fs::write(&saves, "x").unwrap();
    fs::write(game.join("game.exe"), "x").unwrap();
    let info = game.join("goggame-1.info");
    fs::write(&info, "{}").unwrap();
    // A folder that is a prefix itself can't be told apart from the game.
    assert!(delete_game_dir(&game, &info, std::slice::from_ref(&game)).is_err());
    assert!(saves.is_file() && info.is_file());
    // One around the game (installed into its drive_c) is no reason to stay.
    delete_game_dir(&game, &info, &[game.join("pfx"), dir.to_path_buf()]).unwrap();
    assert!(saves.is_file());
    assert!(!info.exists() && !game.join("game.exe").exists());
}

#[test]
fn an_unfinished_install_is_continued_where_it_is() {
    let config: StoresConfig =
        serde_json::from_value(serde_json::json!({ "install_dirs": { "gog": "/new" } })).unwrap();
    let dir = TestDir::new("continue");
    let left = dir.join("Jotun");
    let partial = BTreeMap::from([("1".to_string(), left.clone())]);
    let proposed = |app_name| proposed_install_dir(&config, &partial, StoreKind::Gog, app_name);
    // Deleted by hand meanwhile: nothing to go on with.
    assert_eq!(proposed("1"), Some("/new".into()));
    fs::create_dir(&left).unwrap();
    assert_eq!(proposed("1"), Some(dir.to_path_buf()));
    assert_eq!(proposed("2"), Some("/new".into()));
}

#[test]
fn no_install_starts_once_laufzeit_ends_them() {
    let installs = StoreInstalls::default();
    let slot = installs.start(&(StoreKind::Epic, "A".into())).ok().unwrap();
    std::thread::scope(|scope| {
        let ending = scope.spawn(|| tauri::async_runtime::block_on(installs.end_all()));
        while !installs.0.locked().values().all(|i| i.cancelled) {
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(slot);
        // The window starts the next one waiting as soon as one ends.
        assert!(installs.start(&(StoreKind::Epic, "B".into())).is_err());
        ending.join().unwrap();
    });
}

/// Runs `script` as a store's tool would run, and returns what became of it
/// and the progress a reloaded window would see.
fn install_by(script: &str, percent: f64) -> (Result<(), AppError>, f64, String) {
    let dir = TestDir::new("run-install");
    let log = dir.join("log");
    fs::write(&log, "").unwrap();
    let installs = StoreInstalls::default();
    let key = (StoreKind::Gog, "1".to_string());
    let _slot = installs.start(&key).ok().unwrap();
    installs.0.locked().get_mut(&key).unwrap().percent = percent;
    let mut command = tokio::process::Command::new("sh");
    command.args(["-c", script]);
    let result =
        tauri::async_runtime::block_on(run_install(command, "sh", &log, &installs, &key, &|_| {}));
    let percent = installs.0.locked()[&key].percent;
    (result, percent, fs::read_to_string(&log).unwrap())
}

#[test]
fn a_tools_output_is_followed_past_a_line_that_is_not_utf8() {
    let (result, percent, log) = install_by(
        r"printf 'Writing Caf\351.pak\n'; sleep 0.3; echo '= Progress: 50.00 1/2'; echo done",
        0.0,
    );
    result.unwrap();
    assert_eq!(percent, 50.0);
    assert!(log.contains("Writing Caf\u{fffd}.pak") && log.contains("done"));
}

#[test]
fn progress_does_not_start_over_with_the_redistributables() {
    let (result, percent, _) = install_by("echo '= Progress: 3.00 1/30'", 100.0);
    result.unwrap();
    assert_eq!(percent, 100.0);
}

#[test]
fn reads_where_a_game_goes_from_the_log() {
    let log = "[cli] INFO: Preparing download\n[Core] INFO: Install path: /g/Hollow Lantern\n";
    assert_eq!(logged_install_path(log), Some("/g/Hollow Lantern".into()));
    assert_eq!(logged_install_path("[cli] ERROR: Login failed!"), None);
    let dir = TestDir::new("log-path");
    let log = dir.join("log");
    fs::write(&log, "").unwrap();
    log_install_path(&log, Path::new("/g/Jotun"));
    let written = fs::read_to_string(&log).unwrap();
    assert_eq!(logged_install_path(&written), Some("/g/Jotun".into()));
}

#[test]
fn an_update_shows_on_the_installed_game_only() {
    let entries = [
        entry("Lantern", "Hollow Lantern", None),
        entry("Ashen", "Ashen Road", None),
    ];
    let games = [game(INSTALLED_ID, Some((StoreKind::Epic, "Lantern")))];
    // Ashen was uninstalled since the last look.
    let outdated = ["Lantern".to_string(), "Ashen".to_string()].into();
    let listed = store_games(StoreKind::Epic, &entries, &games, &outdated, None);
    assert!(listed[0].update_available);
    assert!(!listed[1].update_available);
}

#[test]
fn a_line_rewritten_in_place_is_progress_and_only_logged_once() {
    let (result, percent, log) = install_by(
        r"printf 'Verification progress: 1/4 (25.0%%)\t\rVerification progress: 2/4 (50.0%%)\t\r'; printf 'Verification progress: 3/4 (75.0%%)\t\nplain\r\nlast'",
        0.0,
    );
    assert!(result.is_ok());
    assert_eq!(percent, 75.0);
    assert_eq!(log.matches("Verification").count(), 1, "{log}");
    assert!(log.contains("plain\nlast\n"), "{log}");
}

#[test]
fn what_gog_doesnt_show_is_asked_about_once_a_month() {
    let dir = TestDir::new("left-out");
    let path = dir.join("left-out.json");
    let day = 24 * 60 * 60;
    assert!(read_left_out(&path, 100 * day).is_empty());
    fs::write(&path, format!(r#"{{"1":{},"2":{}}}"#, 60 * day, 90 * day)).unwrap();
    let left_out = read_left_out(&path, 100 * day);
    assert_eq!(left_out.keys().collect::<Vec<_>>(), ["2"]);
}

#[test]
fn no_connection_isnt_an_expired_login() {
    let offline = "[Core] ERROR: HTTP request for login failed: ConnectionError(MaxRetryError(\"…\")), please try again later.\n[cli] CRITICAL: Login failed, cannot continue!";
    let error = |store, message: Option<String>| command_failed(store, message.unwrap());
    assert!(matches!(
        error(StoreKind::Epic, super::epic::error_message(offline)),
        AppError::StoreUnreachable { .. }
    ));
    let expired = "[Core] ERROR: Stored credentials are no longer valid! Please login again.\n[cli] CRITICAL: Login failed, cannot continue!";
    assert!(matches!(
        error(StoreKind::Epic, super::epic::error_message(expired)),
        AppError::StoreNotConnected { .. }
    ));
    let revoked = "ERROR [AUTH_MANAGER]:\tFailed to refresh the token <Response [400]>\nERROR [LIBRARY]:\tThere was an error getting versions";
    assert!(matches!(
        error(StoreKind::Amazon, super::amazon::error_message(revoked)),
        AppError::StoreNotConnected { .. }
    ));
}

#[test]
fn a_cancelled_tool_that_hangs_is_ended() {
    let dir = TestDir::new("hangs");
    let log = dir.join("log");
    fs::write(&log, "").unwrap();
    let installs = StoreInstalls::default();
    let key = (StoreKind::Gog, "1".to_string());
    let _slot = installs.start(&key).ok().unwrap();
    installs.0.locked().get_mut(&key).unwrap().cancelled = true;
    let mut command = tokio::process::Command::new("sh");
    command.args(["-c", "trap '' TERM; while :; do sleep 0.2; done"]);
    let run = run_install(command, "sh", &log, &installs, &key, &|_| {});
    let result = tauri::async_runtime::block_on(async {
        tokio::time::timeout(Duration::from_secs(30), run).await
    });
    assert!(matches!(result, Ok(Err(AppError::StoreInstallCancelled))));
}
