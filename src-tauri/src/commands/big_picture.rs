use tauri::WebviewWindow;

use crate::env::{self, Env};
use crate::error::AppError;

#[cfg(test)]
mod tests;

/// Whether Laufzeit runs in Gamescope, the compositor of the Steam Deck's
/// Game Mode and of other couch sessions: there the view for a controller
/// opens by itself.
fn in_game_mode(env: Env) -> bool {
    let set = |key: &str| env(key).is_some_and(|value| !value.is_empty());
    let desktops = env("XDG_CURRENT_DESKTOP").unwrap_or_default();
    set("GAMESCOPE_WAYLAND_DISPLAY")
        || desktops
            .to_string_lossy()
            .split(':')
            .any(|desktop| desktop.eq_ignore_ascii_case("gamescope"))
}

#[tauri::command]
pub fn starts_in_big_picture() -> bool {
    in_game_mode(&env::process)
}

/// Whether the window fills the screen: when it's asked for, and always in
/// Gamescope. That gives only a fullscreen window the size of the screen; any
/// other keeps its shape between black bars, wide ones on an ultrawide screen.
pub(crate) fn fills_screen(asked: bool, env: Env) -> bool {
    asked || in_game_mode(env)
}

/// Fills the screen for the controller's view, and gives it back after.
#[tauri::command]
pub fn set_fullscreen(window: WebviewWindow, fullscreen: bool) -> Result<(), AppError> {
    window
        .set_fullscreen(fills_screen(fullscreen, &env::process))
        .map_err(|err| err.to_string().into())
}
