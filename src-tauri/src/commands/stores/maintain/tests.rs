use std::collections::BTreeSet;

use super::updates::*;
use super::*;
use crate::models::Game;

const ID: &str = "6f2c1a3e-0000-4000-8000-000000000001";

fn prerequisite(path: &str, installed: bool) -> StorePrerequisites {
    StorePrerequisites {
        name: path.to_string(),
        path: path.to_string(),
        args: "/q".to_string(),
        installed,
    }
}

fn config(exe: &Path, dir: &Path, prerequisites: Vec<StorePrerequisites>) -> AppConfig {
    let mut game: Game = serde_json::from_value(serde_json::json!({
        "id": ID,
        "name": "Hollow Lantern",
        "exe_path": exe,
        "prefix_path": "/p",
        "runner_id": "r",
    }))
    .unwrap();
    game.store = Some(StoreLink {
        store: StoreKind::Gog,
        app_name: "42".to_string(),
        install_path: Some(dir.to_path_buf()),
        prerequisites,
        cloud_saves: false,
        content: Default::default(),
    });
    let mut config: AppConfig = serde_json::from_value(serde_json::json!({
        "runners_dir": "/r",
        "prefixes": [],
        "games": [],
    }))
    .unwrap();
    config.games.push(game);
    config
}

#[test]
fn looks_for_updates_once_a_day_unless_asked() {
    let day = 24 * 60 * 60;
    assert!(should_check(0, 100 * day, false));
    assert!(should_check(99 * day, 100 * day, false));
    assert!(!should_check(100 * day - 60, 100 * day, false));
    assert!(should_check(100 * day - 60, 100 * day, true));
    // The clock was set back.
    assert!(should_check(200 * day, 100 * day, false));
}

#[test]
fn only_games_with_their_files_there_are_asked_about() {
    let dir = tempfile::tempdir().unwrap();
    let there = config(Path::new("/g"), dir.path(), Vec::new());
    assert_eq!(installed_links(&there, StoreKind::Gog).len(), 1);
    assert!(installed_links(&there, StoreKind::Epic).is_empty());
    let gone = config(Path::new("/g"), Path::new("/not/connected"), Vec::new());
    assert!(installed_links(&gone, StoreKind::Gog).is_empty());
}

#[test]
fn what_has_an_update_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("stores/gog/updates.json");
    assert_eq!(read_updates(&path), Updates::default());
    let updates = Updates {
        refused_dlc: BTreeSet::new(),
        checked: 5,
        outdated: ["42".to_string()].into(),
    };
    write_updates(&path, &updates).unwrap();
    assert_eq!(read_updates(&path), updates);
}

#[test]
fn an_installed_gog_build_comes_from_the_manifest_then_the_games_folder() {
    let dir = tempfile::tempdir().unwrap();
    let link = installed_links(
        &config(Path::new("/g"), dir.path(), Vec::new()),
        StoreKind::Gog,
    )
    .remove(0);
    let manifests = dir.path().join("manifests");
    assert_eq!(gog_installed_build(&manifests, &link), None);
    fs::write(dir.path().join("goggame-42.info"), r#"{"buildId": "1"}"#).unwrap();
    assert_eq!(gog_installed_build(&manifests, &link).as_deref(), Some("1"));
    fs::create_dir(&manifests).unwrap();
    fs::write(manifests.join("42"), r#"{"buildId": "2", "version": 2}"#).unwrap();
    assert_eq!(gog_installed_build(&manifests, &link).as_deref(), Some("2"));
}

#[test]
fn an_update_keeps_what_ran_already_and_the_users_exe() {
    let dir = tempfile::tempdir().unwrap();
    let (mods, new) = (dir.path().join("mods.exe"), dir.path().join("new.exe"));
    fs::write(&new, "").unwrap();
    let id = Uuid::parse_str(ID).unwrap();
    let before = vec![prerequisite("vc.exe", true), prerequisite("old.exe", true)];
    let after = vec![
        prerequisite("vc.exe", false),
        prerequisite("dx.exe", false),
        prerequisite("ran.exe", true),
    ];
    let mut changed = config(&mods, dir.path(), before.clone());

    // The exe the game started with is gone in the new version.
    refresh_game(&mut changed, id, &new, after.clone());
    assert_eq!(changed.games[0].exe_path, new);
    assert_eq!(
        changed.games[0].store.as_ref().unwrap().prerequisites,
        [prerequisite("vc.exe", true), prerequisite("dx.exe", false)]
    );

    // One the user picked stays as long as it's there.
    fs::write(&mods, "").unwrap();
    let mut picked = config(&mods, dir.path(), before);
    refresh_game(&mut picked, id, &new, after);
    assert_eq!(picked.games[0].exe_path, mods);
}
