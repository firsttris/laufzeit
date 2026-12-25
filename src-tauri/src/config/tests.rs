use super::*;
use crate::test_util::TestDir;

#[test]
fn the_config_lock_is_held_until_released() {
    let dir = TestDir::new("config-lock");
    let path = dir.join("sub/config.json.lock");
    let held = lock_file(&path).unwrap();
    let other = fs::OpenOptions::new().write(true).open(&path).unwrap();
    assert!(matches!(
        other.try_lock(),
        Err(fs::TryLockError::WouldBlock)
    ));
    drop(held);
    assert!(other.try_lock().is_ok());
}

#[test]
fn migrates_flat_performance_and_overrides() {
    let mut value = json!({
        "runners_dir": "/r",
        "performance": {
            "gamemode_enabled": true,
            "power_profile_enabled": false,
            "inhibit_sleep_enabled": true,
            "vkbasalt_enabled": true,
            "vkbasalt_sharpen": true,
            "vkbasalt_sharpness": 0.6,
            "vkbasalt_smaa": false,
            "vkbasalt_deband": true,
            "gamescope_enabled": true,
            "gamescope_width": 1280,
            "gamescope_height": null,
            "gamescope_fps_limit": 40,
            "gamescope_fullscreen": false
        },
        "games": [{
            "id": "00000000-0000-0000-0000-000000000000",
            "name": "x",
            "exe_path": "/x.exe",
            "prefix_path": "/p",
            "runner_id": "r",
            "overrides": {
                "mangohud_enabled": false,
                "gamemode_enabled": null,
                "vkbasalt": null,
                "gamescope": {
                    "enabled": true, "width": 800, "height": 600,
                    "fps_limit": null, "fullscreen": true
                },
                "proton_options": { "PROTON_ENABLE_HDR": true }
            }
        }]
    });
    migrate(&mut value);
    let config: AppConfig = serde_json::from_value(value).unwrap();

    assert!(config.performance.gamemode_enabled);
    assert!(config.performance.inhibit_sleep_enabled);
    assert!(config.graphics.vkbasalt.enabled);
    assert!((config.graphics.vkbasalt.sharpness - 0.6).abs() < 1e-6);
    assert!(config.graphics.gamescope.enabled);
    assert_eq!(config.graphics.gamescope.width, Some(1280));
    assert_eq!(config.graphics.gamescope.fps_limit, Some(40));

    let overrides = &config.games[0].overrides;
    assert_eq!(overrides.overlay.enabled, Some(false));
    assert!(overrides.performance.gamemode_enabled.is_none());
    assert!(overrides.graphics.vkbasalt.is_none());
    assert_eq!(
        overrides.graphics.gamescope.as_ref().unwrap().width,
        Some(800)
    );
    assert_eq!(overrides.proton.get("PROTON_ENABLE_HDR"), Some(&true));
}

#[test]
fn disk_json_leaves_out_icons() {
    let value = json!({
        "runners_dir": "/r",
        "games": [{
            "id": "00000000-0000-0000-0000-000000000000",
            "name": "x",
            "exe_path": "/x.exe",
            "prefix_path": "/p",
            "runner_id": "r",
            "icon": "data:image/png;base64,AAAA"
        }]
    });
    let config: AppConfig = serde_json::from_value(value).unwrap();
    assert!(config.games[0].icon.is_some());

    let written: Value = serde_json::from_str(&to_disk_json(&config).unwrap()).unwrap();
    assert!(written["games"][0].get("icon").is_none());
    assert_eq!(written["games"][0]["name"], "x");
}

#[test]
fn disk_json_keeps_the_library_organization() {
    let mut config: AppConfig = serde_json::from_value(json!({ "runners_dir": "/r" })).unwrap();
    config.library.create_category("Kinder").unwrap();
    config.library.set_favorite("epic:Fortnite", true);
    config
        .library
        .record_session("epic:Fortnite", 100, std::time::Duration::from_secs(90));

    let written = to_disk_json(&config).unwrap();
    let read: AppConfig = serde_json::from_str(&written).unwrap();
    assert_eq!(read.library, config.library);
    assert_eq!(read.library.activity["epic:Fortnite"].playtime_secs, 90);
}

#[test]
fn leaves_current_shape_alone() {
    let mut value = json!({
        "runners_dir": "/r",
        "graphics": { "gamescope": { "enabled": true } },
        "games": [{
            "id": "00000000-0000-0000-0000-000000000000",
            "name": "x",
            "exe_path": "/x.exe",
            "prefix_path": "/p",
            "runner_id": "r",
            "overrides": { "overlay": { "enabled": true }, "proton": { "A": false } }
        }]
    });
    let before = value.clone();
    migrate(&mut value);
    assert_eq!(value, before);
}

#[test]
fn a_process_holding_the_config_lock_gets_it_again() {
    let dir = TestDir::new("config-lock-shared");
    let path = dir.join("config.json.lock");
    let held = Mutex::new(Weak::new());
    let first = lock_shared(&held, &path).unwrap();
    let second = lock_shared(&held, &path).unwrap();
    let other = fs::OpenOptions::new().write(true).open(&path).unwrap();
    drop(first);
    assert!(other.try_lock().is_err());
    drop(second);
    assert!(other.try_lock().is_ok());
}

#[test]
fn a_change_waits_for_the_one_before_it_in_the_same_process() {
    static CHANGING: Mutex<()> = Mutex::new(());
    static HELD: Mutex<Weak<fs::File>> = Mutex::new(Weak::new());
    let dir = TestDir::new("config-change");
    let path = dir.join("config.json.lock");
    // A restore, say, that takes a while.
    let first = begin_change_at(&CHANGING, &HELD, &path).unwrap();
    let (started, second) = std::sync::mpsc::channel();
    let waiting = std::thread::spawn(move || {
        let _second = begin_change_at(&CHANGING, &HELD, &path).unwrap();
        started.send(()).unwrap();
    });
    assert!(second.recv_timeout(Duration::from_millis(100)).is_err());
    drop(first);
    second.recv_timeout(Duration::from_secs(10)).unwrap();
    waiting.join().unwrap();
}

#[test]
fn a_config_others_could_read_is_closed_before_it_is_saved_again() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TestDir::new("config-close");
    let path = dir.join("config.json");
    fs::write(&path, "{}").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    close_to_others(&path);
    let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn the_config_is_only_readable_by_its_owner() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TestDir::new("config-mode");
    let path = dir.join("config.json");
    fs::create_dir_all(dir.join("")).unwrap();
    let readable = fs::Permissions::from_mode(0o644);
    for file in [&path, &dir.join("config.json.tmp")] {
        fs::write(file, "old").unwrap();
        fs::set_permissions(file, readable.clone()).unwrap();
    }
    write_private_file(&path, b"new").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "new");
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn the_config_from_before_a_new_version_is_kept_once() {
    let dir = TestDir::new("config-before");
    let path = dir.join("config.json");
    // Nothing to keep on the very first start.
    fs::create_dir_all(dir.join("")).unwrap();
    keep_copy_before(&path, "1");
    assert!(!dir.join("config.json.before-1").exists());

    fs::write(&path, "first").unwrap();
    keep_copy_before(&path, "1");
    fs::write(&path, "second").unwrap();
    keep_copy_before(&path, "1");
    assert_eq!(
        fs::read_to_string(dir.join("config.json.before-1")).unwrap(),
        "first"
    );

    for version in ["2", "3", "4", "5"] {
        std::thread::sleep(Duration::from_millis(15));
        keep_copy_before(&path, version);
    }
    let kept = |v: &str| dir.join(format!("config.json.before-{v}")).exists();
    assert!(kept("5") && kept("4") && kept("3"));
    assert!(!kept("2") && !kept("1"));
}

#[test]
fn values_a_newer_version_added_dont_make_the_config_unreadable() {
    let config: AppConfig = serde_json::from_value(json!({
        "runners_dir": "/r",
        "graphics": {
            "gamescope": { "enabled": true, "width": 1280, "filter": "hologram" },
            "vkbasalt": { "enabled": false },
            "mako": { "enabled": true, "multiplier": 3, "mode": "ultra" },
            "launch_monitor": "third"
        },
        "proton": { "options": {}, "fsr4_model": "fp4" }
    }))
    .unwrap();
    assert_eq!(config.graphics.gamescope.filter, None);
    assert_eq!(config.graphics.gamescope.width, Some(1280));
    assert_eq!(config.graphics.mako.multiplier, 3);
    assert_eq!(config.graphics.mako.mode, crate::models::MakoMode::Balanced);
}

#[test]
fn a_store_status_or_artwork_kind_a_newer_version_added_doesnt_either() {
    let game = |id: u8, store: &str| {
        json!({
            "id": format!("00000000-0000-0000-0000-00000000000{id}"),
            "name": "G", "exe_path": "/g.exe", "prefix_path": "/p", "runner_id": "r",
            "artwork": { "hero": "/h.png", "banner": "/b.png" },
            "store": { "store": store, "app_name": "app" }
        })
    };
    let result = |status: &str| {
        json!({
            "status": status, "tested_at": 1, "runner_id": "r", "exe_path": "/g.exe"
        })
    };
    let config: AppConfig = serde_json::from_value(json!({
        "runners_dir": "/r",
        "games": [game(1, "epic"), game(2, "itch")],
        "stores": { "install_dirs": { "gog": "/gog", "itch": "/itch" } },
        "library": { "tested": { "a": result("works"), "b": result("playable") } }
    }))
    .unwrap();
    // What this version knows stays, the rest counts as not set.
    assert!(config.games[0].store.is_some() && config.games[1].store.is_none());
    assert_eq!(config.games[0].artwork.len(), 1);
    assert_eq!(config.stores.install_dirs.len(), 1);
    assert_eq!(config.library.tested.keys().collect::<Vec<_>>(), ["a"]);
}

#[test]
fn a_linked_config_stays_a_link() {
    let dir = TestDir::new("linked-config");
    fs::create_dir_all(dir.join("dotfiles")).unwrap();
    fs::write(dir.join("dotfiles/laufzeit.json"), "old").unwrap();
    let path = dir.join("config.json");
    std::os::unix::fs::symlink("dotfiles/laufzeit.json", &path).unwrap();
    write_private_file(&path, b"new").unwrap();
    assert!(path.is_symlink());
    let written = fs::read_to_string(dir.join("dotfiles/laufzeit.json")).unwrap();
    assert_eq!(written, "new");
}
