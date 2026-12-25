use super::*;
use serde_json::{json, Value};

fn game(extra: Value) -> Game {
    let mut game = json!({
        "id": "6f2c1a3e-0000-4000-8000-000000000001", "name": "Quake",
        "exe_path": "/g/quake.exe", "prefix_path": "/p", "runner_id": "r",
    });
    let fields = extra.as_object().unwrap().clone();
    game.as_object_mut().unwrap().extend(fields);
    serde_json::from_value(game).unwrap()
}

/// Everything off, whatever the defaults are.
fn settings(change: impl FnOnce(&mut EffectiveSettings)) -> EffectiveSettings {
    let mut settings = game(json!({})).overrides.resolve(
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &Default::default(),
    );
    settings.performance.gamemode_enabled = false;
    settings.performance.power_profile_enabled = false;
    settings.performance.inhibit_sleep_enabled = false;
    settings.graphics.gamescope.enabled = false;
    settings.graphics.mako.enabled = false;
    change(&mut settings);
    settings
}

fn input<'a>(game: &'a Game, settings: &'a EffectiveSettings) -> PlanInput<'a> {
    PlanInput {
        game,
        settings,
        runner_kind: RunnerKind::Wine,
        runner_binary: Path::new("/r/bin/wine"),
        env: vec![var("WINEPREFIX", "/p")],
        store: None,
        available: Available {
            gamescope: true,
            mangoapp: true,
            mako: Some("/usr/bin/mako".into()),
            power_profiles: true,
            inhibit_sleep: true,
            competing_scheduler: false,
        },
        mangohud_conf: None,
        vkbasalt_conf: None,
        gpu: None,
        inherited: &|_| None,
    }
}

fn value<'a>(env: &'a [(String, String)], key: &str) -> Option<&'a str> {
    env.iter()
        .rev()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

#[test]
fn a_plain_game_runs_with_the_runner_alone() {
    let (game, settings) = (
        game(json!({ "launch_args": "-dx11 \"two words\"" })),
        settings(|_| {}),
    );
    let plan = plan(input(&game, &settings)).unwrap();
    assert_eq!(plan.command, ["/r/bin/wine"]);
    assert_eq!(plan.game_args, ["-dx11", "two words"]);
    assert_eq!(plan.exe_path, Path::new("/g/quake.exe"));
    assert_eq!(value(&plan.env, "WINEPREFIX"), Some("/p"));
    assert_eq!(value(&plan.env, "LD_PRELOAD"), None);
    assert!(plan.notes.is_empty());
}

#[test]
fn the_wrappers_go_around_each_other_in_order() {
    let game = game(json!({}));
    let settings = settings(|s| {
        s.performance.power_profile_enabled = true;
        s.performance.inhibit_sleep_enabled = true;
        s.graphics.gamescope.enabled = true;
        s.graphics.mako.enabled = true;
    });
    let plan = plan(input(&game, &settings)).unwrap();
    let at = |name: &str| plan.command.iter().position(|part| part == name).unwrap();
    assert_eq!(plan.command[0], "gamescope");
    let order = [
        at("gamescope"),
        at("systemd-inhibit"),
        at("powerprofilesctl"),
        at("/usr/bin/mako"),
        at("/r/bin/wine"),
    ];
    assert!(order.is_sorted(), "{:?}", plan.command);
    assert_eq!(plan.command.last().unwrap(), "/r/bin/wine");
}

#[test]
fn what_isnt_there_is_left_out() {
    let game = game(json!({}));
    let settings = settings(|s| {
        s.performance.power_profile_enabled = true;
        s.performance.inhibit_sleep_enabled = true;
        s.graphics.gamescope.enabled = true;
        s.graphics.mako.enabled = true;
    });
    let plan = plan(PlanInput {
        available: Available::default(),
        ..input(&game, &settings)
    })
    .unwrap();
    assert_eq!(plan.command, ["/r/bin/wine"]);
    assert_eq!(plan.notes.len(), 1);
    assert!(plan.notes[0].contains("MAKO Renderer isn't installed"));
}

#[test]
fn layers_get_into_the_game_but_not_into_gamescope() {
    let game = game(json!({}));
    let with = |gamescope: bool, mangoapp: bool| {
        let settings = settings(|s| s.graphics.gamescope.enabled = gamescope);
        let mut input = input(&game, &settings);
        input.available.mangoapp = mangoapp;
        input.mangohud_conf = Some("/c/hud.conf".into());
        input.vkbasalt_conf = Some("/c/vkb.conf".into());
        plan(input).unwrap()
    };

    let alone = with(false, true);
    assert_eq!(value(&alone.env, "MANGOHUD"), Some("1"));
    assert_eq!(value(&alone.env, "ENABLE_VKBASALT"), Some("1"));
    assert_eq!(alone.command, ["/r/bin/wine"]);

    let inside = with(true, false);
    assert_eq!(value(&inside.env, "MANGOHUD"), None);
    assert_eq!(value(&inside.env, "ENABLE_VKBASALT"), None);
    assert_eq!(
        value(&inside.env, "MANGOHUD_CONFIGFILE"),
        Some("/c/hud.conf")
    );
    let env = inside.command.iter().position(|part| part == "env");
    assert_eq!(
        inside.command[env.unwrap()..],
        [
            "env",
            "MANGOHUD=1",
            "ENABLE_VKBASALT=1",
            "VKBASALT_CONFIG_FILE=/c/vkb.conf",
            "/r/bin/wine"
        ]
    );

    // Gamescope draws the overlay itself then.
    let mangoapp = with(true, true);
    assert!(mangoapp.command.contains(&"--mangoapp".to_string()));
    assert!(!mangoapp.command.contains(&"MANGOHUD=1".to_string()));
}

#[test]
fn gamemode_gives_way_to_another_scheduler() {
    let game = game(json!({}));
    let settings = settings(|s| s.performance.gamemode_enabled = true);
    let with = |competing_scheduler: bool, power_profiles: bool| {
        let mut input = input(&game, &settings);
        input.available.competing_scheduler = competing_scheduler;
        input.available.power_profiles = power_profiles;
        plan(input).unwrap()
    };

    let normal = with(false, true);
    assert_eq!(
        value(&normal.env, "LD_PRELOAD"),
        Some("libgamemodeauto.so.0")
    );
    assert_eq!(normal.command, ["/r/bin/wine"]);

    let profile = with(true, true);
    assert_eq!(value(&profile.env, "LD_PRELOAD"), None);
    assert_eq!(profile.command[0], "powerprofilesctl");
    assert!(profile.notes[0].contains("using the performance power profile"));

    let neither = with(true, false);
    assert_eq!(neither.command, ["/r/bin/wine"]);
    assert!(neither.notes[0].contains("not available"));
}

#[test]
fn a_games_own_variables_win_except_for_its_marker() {
    let game = game(json!({ "env_vars": {
        "WINEPREFIX": "/other", "LAUFZEIT_GAME_ID": "x", "LD_PRELOAD": "own.so",
    } }));
    let settings = settings(|s| s.performance.gamemode_enabled = true);
    let plan = plan(PlanInput {
        inherited: &|name| (name == "LD_PRELOAD").then(|| "steam.so".to_string()),
        ..input(&game, &settings)
    })
    .unwrap();
    assert_eq!(value(&plan.env, "WINEPREFIX"), Some("/other"));
    assert_eq!(
        value(&plan.env, "LD_PRELOAD"),
        Some("libgamemodeauto.so.0:own.so:steam.so")
    );
    let markers: Vec<_> = plan.env.iter().filter(|(k, _)| k == GAME_ID_VAR).collect();
    assert_eq!(markers, [&var(GAME_ID_VAR, game.id.to_string())]);
}

#[test]
fn a_store_game_starts_as_its_store_says() {
    let game = game(json!({ "launch_args": "-mine" }));
    let settings = settings(|_| {});
    let store = StoreLaunch {
        exe_path: "/g/store.exe".into(),
        game_args: vec!["-game".into()],
        account_args: vec!["-token".into()],
        working_dir: "/g".into(),
        env: Vec::new(),
    };
    let plan = plan(PlanInput {
        store: Some(&store),
        ..input(&game, &settings)
    })
    .unwrap();
    assert_eq!(plan.exe_path, Path::new("/g/store.exe"));
    assert_eq!(plan.game_args, ["-game", "-mine", "-token"]);
}

#[test]
fn the_wrapper_runs_inside_gamescope_around_the_rest() {
    let game = game(json!({ "commands": { "wrapper": "obs-gamecapture \"a b\"" } }));
    let settings = settings(|s| {
        s.graphics.gamescope.enabled = true;
        s.performance.inhibit_sleep_enabled = true;
    });
    let command = plan(input(&game, &settings)).unwrap().command;
    let at = |name: &str| command.iter().position(|part| part == name).unwrap();
    assert_eq!(command[at("obs-gamecapture") + 1], "a b");
    assert!(at("gamescope") < at("obs-gamecapture"));
    assert!(at("obs-gamecapture") < at("systemd-inhibit"));
}

#[test]
fn a_graphics_card_that_is_gone_is_noted() {
    let game = game(json!({}));
    let settings = settings(|s| s.graphics.gpu = Some("0000:03:00.0".into()));
    assert_eq!(plan(input(&game, &settings)).unwrap().notes.len(), 1);
    let card = GraphicsCard {
        id: "0000:03:00.0".into(),
        name: "AMD".into(),
        nvidia: false,
    };
    let there = plan(PlanInput {
        gpu: Some(card),
        ..input(&game, &settings)
    })
    .unwrap();
    assert!(there.notes.is_empty());
    assert_eq!(value(&there.env, "DRI_PRIME"), Some("pci-0000_03_00_0"));
}

/// DXVK tells a game of HDR only when asked to (`DXVK_HDR`).
#[test]
fn gamescopes_hdr_reaches_the_game() {
    let hdr = |gamescope: bool, own: Value| {
        let game = game(json!({ "env_vars": own }));
        let settings = settings(|s| {
            s.graphics.gamescope.enabled = gamescope;
            s.graphics.gamescope.hdr = true;
        });
        let env = plan(input(&game, &settings)).unwrap().env;
        value(&env, "DXVK_HDR").map(str::to_string)
    };
    assert_eq!(hdr(true, json!({})).as_deref(), Some("1"));
    assert_eq!(hdr(true, json!({ "DXVK_HDR": "0" })).as_deref(), Some("0"));
    assert_eq!(hdr(false, json!({})), None);
}
