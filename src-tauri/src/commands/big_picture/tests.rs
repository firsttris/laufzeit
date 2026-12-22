use super::in_game_mode;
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
