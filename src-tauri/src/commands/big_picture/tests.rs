use super::{fills_screen, in_game_mode};
use crate::env::fake;

#[test]
fn game_mode_is_a_gamescope_session() {
    assert!(in_game_mode(&fake(&[(
        "GAMESCOPE_WAYLAND_DISPLAY",
        "gamescope-0"
    )])));
    assert!(in_game_mode(&fake(&[("XDG_CURRENT_DESKTOP", "gamescope")])));
    assert!(!in_game_mode(&fake(&[("XDG_CURRENT_DESKTOP", "KDE")])));
    // The Steam Deck's desktop mode, too.
    assert!(!in_game_mode(&fake(&[
        ("SteamDeck", "1"),
        ("XDG_CURRENT_DESKTOP", "KDE"),
        ("GAMESCOPE_WAYLAND_DISPLAY", ""),
    ])));
    assert!(!in_game_mode(&fake(&[])));
}

#[test]
fn the_window_always_fills_the_screen_in_game_mode() {
    let gamescope = fake(&[("XDG_CURRENT_DESKTOP", "gamescope")]);
    // Also in the desktop view, after leaving Big Picture.
    assert!(fills_screen(false, &gamescope));
    assert!(fills_screen(true, &gamescope));
    let desktop = fake(&[("XDG_CURRENT_DESKTOP", "KDE")]);
    assert!(!fills_screen(false, &desktop));
    assert!(fills_screen(true, &desktop));
}
