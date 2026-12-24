use super::*;
use crate::cli::{Cli, Command, GameCommand};
use clap::Parser;

fn shortcut(name: &str, exe: &str) -> DetectedShortcut {
    DetectedShortcut {
        name: name.to_string(),
        exe_path: exe.to_string(),
    }
}

#[test]
fn the_one_shortcut_names_the_game() {
    let picked = pick_shortcut(
        &[shortcut("Half-Life 2", "/p/drive_c/Games/HL2/hl2.exe")],
        Path::new("/p"),
        "GE-Proton10-7",
    )
    .unwrap();
    assert_eq!(
        picked,
        (
            PathBuf::from("/p/drive_c/Games/HL2/hl2.exe"),
            Some("Half-Life 2".to_string())
        )
    );
}

#[test]
fn no_shortcut_or_several_say_how_to_add_the_game() {
    let none = pick_shortcut(&[], Path::new("/p"), "GE-Proton10-7").unwrap_err();
    assert!(none.contains("/p/drive_c"), "{none}");
    assert!(
        none.contains("laufzeit game add --exe <exe> --prefix /p --runner GE-Proton10-7"),
        "{none}"
    );

    let several = pick_shortcut(
        &[
            shortcut("Game", "/p/drive_c/G/game.exe"),
            shortcut("Game Config", "/p/drive_c/G/config.exe"),
        ],
        Path::new("/p"),
        "r",
    )
    .unwrap_err();
    assert!(several.contains("Game: /p/drive_c/G/game.exe"), "{several}");
    assert!(
        several.contains("Game Config: /p/drive_c/G/config.exe"),
        "{several}"
    );
}

#[test]
fn what_follows_the_double_dash_goes_to_the_installer() {
    let cli = Cli::try_parse_from([
        "laufzeit",
        "game",
        "install",
        "/g/setup.exe",
        "--prefix",
        "/p",
        "--name",
        "Quake",
        "--",
        "/VERYSILENT",
        "/DIR=C:\\Games\\Quake",
        "--prefix",
    ])
    .unwrap();
    let Command::Game(GameCommand::Install(install)) = cli.command else {
        panic!("not game install: {:?}", cli.command);
    };
    assert_eq!(install.prefix, PathBuf::from("/p"));
    assert_eq!(install.name.as_deref(), Some("Quake"));
    assert_eq!(install.runner, None);
    assert_eq!(
        install.installer_args,
        ["/VERYSILENT", "/DIR=C:\\Games\\Quake", "--prefix"]
    );
}
