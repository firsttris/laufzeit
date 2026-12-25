use super::*;
use std::path::PathBuf;

fn game(name: &str) -> Game {
    serde_json::from_value(serde_json::json!({
        "id": "6f2c1a3e-0000-4000-8000-000000000001",
        "name": name,
        "exe_path": "/g/game.exe",
        "prefix_path": "/p",
        "runner_id": "r",
    }))
    .unwrap()
}

fn string<'a>(fields: &'a Map, key: &str) -> &'a str {
    match binary_vdf::get(fields, key) {
        Some(Value::String(s)) => s,
        other => panic!("{key}: {other:?}"),
    }
}

#[test]
fn app_id_is_stable_and_marked_non_steam() {
    let id = game("x").id;
    assert_eq!(shortcut_app_id(id), shortcut_app_id(id));
    assert!(shortcut_app_id(id) & 0x8000_0000 != 0);
}

fn native_launch() -> OwnLaunch {
    OwnLaunch {
        program: PathBuf::from("/apps/laufzeit"),
        args: Vec::new(),
        start_dir: PathBuf::from("/apps"),
    }
}

#[test]
fn a_flatpak_shortcut_runs_flatpak() {
    let env = crate::env::fake(&[
        ("FLATPAK_ID", "io.github.firsttris.Laufzeit"),
        ("HOME", "/home/u"),
    ]);
    let launch = own_launch(&env).unwrap();
    let mut shortcuts = Map::new();
    let g = game("x");
    upsert_shortcut(&mut shortcuts, &g, 42, &launch, None);

    let Value::Map(fields) = &shortcuts[0].1 else {
        panic!()
    };
    assert_eq!(string(fields, "Exe"), "\"flatpak\"");
    assert_eq!(string(fields, "StartDir"), "\"/home/u\"");
    assert_eq!(
        string(fields, "LaunchOptions"),
        "run io.github.firsttris.Laufzeit --run 6f2c1a3e-0000-4000-8000-000000000001"
    );
    // Found again by its id, also after an export from the native build.
    assert_eq!(find_shortcut(&shortcuts, g.id), Some(0));
}

#[test]
fn adds_then_updates_the_same_entry() {
    let other: Map = vec![("AppName".into(), Value::String("Other".into()))];
    let mut shortcuts: Map = vec![("5".into(), Value::Map(other))];
    let launch = native_launch();

    let first = game("Old");
    upsert_shortcut(&mut shortcuts, &first, 42, &launch, None);
    assert_eq!(shortcuts.len(), 2);
    assert_eq!(shortcuts[0].0, "0");
    assert_eq!(shortcuts[1].0, "1");

    // The user hid it in Steam and starts it with GameMode; a rename in
    // Laufzeit keeps that.
    let Value::Map(fields) = &mut shortcuts[1].1 else {
        panic!()
    };
    assert_eq!(
        string(fields, "LaunchOptions"),
        "--run 6f2c1a3e-0000-4000-8000-000000000001"
    );
    binary_vdf::set(fields, "IsHidden", Value::Int(1));
    let own = "gamemoderun %command% --run 6f2c1a3e-0000-4000-8000-000000000001";
    binary_vdf::set(fields, "LaunchOptions", Value::String(own.into()));
    let renamed = game("New");
    assert_eq!(existing_app_id(&shortcuts, renamed.id), Some(42));
    upsert_shortcut(
        &mut shortcuts,
        &renamed,
        42,
        &launch,
        Some(Path::new("/i.png")),
    );

    assert_eq!(shortcuts.len(), 2);
    let Value::Map(fields) = &shortcuts[1].1 else {
        panic!()
    };
    assert_eq!(string(fields, "AppName"), "New");
    assert_eq!(string(fields, "Exe"), "\"/apps/laufzeit\"");
    assert_eq!(string(fields, "StartDir"), "\"/apps\"");
    assert_eq!(string(fields, "icon"), "/i.png");
    assert_eq!(string(fields, "LaunchOptions"), own);
    assert_eq!(binary_vdf::get(fields, "IsHidden"), Some(&Value::Int(1)));
}

#[test]
fn removes_only_the_games_entry() {
    let other: Map = vec![("AppName".into(), Value::String("Other".into()))];
    let mut shortcuts: Map = vec![("0".into(), Value::Map(other))];
    let g = game("x");
    upsert_shortcut(&mut shortcuts, &g, 42, &native_launch(), None);
    shortcuts.swap(0, 1);

    assert_eq!(remove_entry(&mut shortcuts, g.id), Some(Some(42)));
    assert_eq!(shortcuts.len(), 1);
    assert_eq!(shortcuts[0].0, "0");
    assert_eq!(remove_entry(&mut shortcuts, g.id), None);
}

#[test]
fn relinks_only_entries_prefixr_made() {
    let g = game("Quake");
    let mut other = game("Other");
    other.id = Uuid::parse_str("6f2c1a3e-0000-4000-8000-000000000002").unwrap();
    let prefixr = OwnLaunch {
        program: PathBuf::from("flatpak"),
        args: vec!["run".into(), "io.github.firsttris.Prefixr".into()],
        start_dir: PathBuf::from("/home/u"),
    };
    let mut shortcuts = Map::new();
    upsert_shortcut(&mut shortcuts, &g, 42, &prefixr, None);
    upsert_shortcut(&mut shortcuts, &other, 43, &native_launch(), None);
    if let Value::Map(fields) = &mut shortcuts[0].1 {
        binary_vdf::set(fields, "AppName", Value::String("Renamed in Steam".into()));
    }

    assert!(relink_entries(
        &mut shortcuts,
        &[g.clone(), other.clone()],
        &native_launch()
    ));

    let Value::Map(fields) = &shortcuts[0].1 else {
        panic!()
    };
    assert_eq!(string(fields, "Exe"), "\"/apps/laufzeit\"");
    assert_eq!(string(fields, "StartDir"), "\"/apps\"");
    assert_eq!(
        string(fields, "LaunchOptions"),
        "--run 6f2c1a3e-0000-4000-8000-000000000001"
    );
    assert_eq!(string(fields, "AppName"), "Renamed in Steam");
    // Nothing left to do.
    assert!(!relink_entries(
        &mut shortcuts,
        &[g, other],
        &native_launch()
    ));
}

/// Switching between the Flatpak and another build changes how Laufzeit is
/// started; the user's own additions stay around that.
#[test]
fn an_export_from_another_build_starts_that_one() {
    let g = game("x");
    let flatpak = OwnLaunch {
        program: PathBuf::from("flatpak"),
        args: vec!["run".into(), "io.github.firsttris.Laufzeit".into()],
        start_dir: PathBuf::from("/home/u"),
    };
    let run = format!("--run {}", g.id);
    let in_flatpak = format!("run io.github.firsttris.Laufzeit {run}");
    for own in ["", "gamemoderun %command% "] {
        for (launch, before, after) in [
            (&native_launch(), &in_flatpak, &run),
            (&flatpak, &run, &in_flatpak),
        ] {
            let options = Value::String(format!("{own}{before}"));
            let entry = vec![("LaunchOptions".into(), options)];
            let mut shortcuts: Map = vec![("0".into(), Value::Map(entry))];
            upsert_shortcut(&mut shortcuts, &g, 42, launch, None);
            let Value::Map(fields) = &shortcuts[0].1 else {
                panic!()
            };
            assert_eq!(string(fields, "LaunchOptions"), format!("{own}{after}"));
        }
    }
}
