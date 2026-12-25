use super::*;
use crate::test_util::TestDir;

#[test]
fn renders_enabled_vkbasalt_effects_in_order() {
    let settings = VkBasaltSettings {
        enabled: true,
        sharpen: true,
        sharpness: 0.65,
        smaa: true,
    };

    assert_eq!(
        render_vkbasalt_conf(&settings),
        "effects = cas:smaa\ncasSharpness = 0.65\nsmaaEdgeDetection = luma\nsmaaThreshold = 0.05\nsmaaMaxSearchSteps = 32\nsmaaMaxSearchStepsDiag = 16\nsmaaCornerRounding = 25\nenableOnLaunch = True\n"
    );
}

#[test]
fn omits_disabled_vkbasalt_effects() {
    let settings = VkBasaltSettings {
        enabled: false,
        sharpen: false,
        sharpness: 0.4,
        smaa: false,
    };

    assert_eq!(
        render_vkbasalt_conf(&settings),
        "effects = \nenableOnLaunch = True\n"
    );
}

fn gamescope_line(settings: GamescopeSettings) -> String {
    gamescope_command(&settings, false).unwrap().join(" ")
}

#[test]
fn gamescope_scales_the_games_size_to_the_output() {
    assert_eq!(
        gamescope_line(GamescopeSettings {
            width: Some(1280),
            height: Some(720),
            output_width: Some(2560),
            output_height: Some(1440),
            filter: Some(GamescopeFilter::Fsr),
            sharpness: Some(18),
            fps_limit: Some(60),
            fullscreen: true,
            ..GamescopeSettings::default()
        }),
        "gamescope -w 1280 -h 720 -W 2560 -H 1440 -F fsr --sharpness 2 -r 60 -f --"
    );
    assert_eq!(
        gamescope_command(&GamescopeSettings::default(), true)
            .unwrap()
            .join(" "),
        "gamescope --mangoapp --"
    );
}

#[test]
fn gamescope_gets_no_lone_width_and_sharpness_only_where_it_counts() {
    assert_eq!(
        gamescope_line(GamescopeSettings {
            width: Some(1280),
            output_height: Some(1440),
            filter: Some(GamescopeFilter::Integer),
            sharpness: Some(5),
            ..GamescopeSettings::default()
        }),
        "gamescope -H 1440 -S integer -F nearest --"
    );
}

#[test]
fn mako_is_found_on_path_or_where_its_installer_puts_it() {
    let home = TestDir::new("mako");
    let env = |name: &str| match name {
        "HOME" => Some(home.join("").into_os_string()),
        "PATH" => Some("/nonexistent".into()),
        _ => None,
    };
    assert_eq!(mako_launcher_in(&env), None);
    let launcher = home.join(".local/bin/mako-launch");
    fs::create_dir_all(launcher.parent().unwrap()).unwrap();
    fs::write(&launcher, "").unwrap();
    assert_eq!(mako_launcher_in(&env), Some(launcher));
}

#[test]
fn mako_settings_become_its_environment() {
    let env = mako_env(&MakoSettings {
        enabled: true,
        multiplier: 9,
        mode: MakoMode::ExtraPerformance,
    });
    let value = |name: &str| env.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
    assert_eq!(value("MAKO_ENV"), Some("1"));
    assert_eq!(value("MAKO_FRAME_GENERATION_MODEL"), Some("mako-fg"));
    // MAKO knows 2 to 5.
    assert_eq!(value("MAKO_MULTIPLIER"), Some("5"));
    assert_eq!(value("MAKO_FG_MODE"), Some("extra-performance"));
}

#[test]
fn gamescope_gets_the_users_own_options_last() {
    assert_eq!(
        gamescope_line(GamescopeSettings {
            hdr: true,
            adaptive_sync: true,
            grab_cursor: true,
            extra_args: "--backend sdl -r 60".into(),
            ..GamescopeSettings::default()
        }),
        "gamescope --hdr-enabled --adaptive-sync --force-grab-cursor --backend sdl -r 60 --"
    );
}
