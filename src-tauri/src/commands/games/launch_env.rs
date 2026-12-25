//! The variables a launch adds to or keeps from what's there already.

use std::collections::HashMap;

/// Variables holding a list, with their separator: a game's own value is
/// appended to the one set up for the launch rather than replacing it.
/// Otherwise a hand-written `WINEDLLOVERRIDES` would drop the DXVK/VKD3D
/// overrides (a later entry for the same DLL still wins in wine), and a
/// hand-written `LD_PRELOAD` would drop GameMode.
const LIST_ENV_VARS: &[(&str, &str)] = &[("WINEDLLOVERRIDES", ";"), ("LD_PRELOAD", ":")];

/// Adds a game's own env vars after the ones set up for the launch, so they
/// win — except for `LIST_ENV_VARS`, which are merged.
pub(super) fn add_game_env(env: &mut Vec<(String, String)>, game_vars: &HashMap<String, String>) {
    for (key, value) in game_vars {
        let separator = LIST_ENV_VARS
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, separator)| *separator);
        let existing = env.iter_mut().find(|(k, _)| k == key);
        match (separator, existing) {
            (Some(separator), Some((_, existing))) if !value.is_empty() => {
                existing.push_str(separator);
                existing.push_str(value);
            }
            _ => env.push((key.clone(), value.clone())),
        }
    }
}

/// `MANGOHUD` and `ENABLE_VKBASALT` as MAKO's launcher accepts them, and
/// whether vkBasalt had to give way. The launcher starts nothing at all with
/// both of them on, or with a value other than 0 or 1 (MangoHud itself also
/// knows `dlsym`), wherever they come from: Laufzeit's settings, the game's
/// own variables, or the desktop session Laufzeit runs in.
pub(super) fn mako_layer_switches(
    env: &[(String, String)],
    game_only_env: &[(String, String)],
    inherited: &dyn Fn(&str) -> Option<String>,
) -> (Vec<(String, String)>, bool) {
    let is_on = |name: &str| {
        let value = game_only_env
            .iter()
            .rev()
            .chain(env.iter().rev())
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
            .or_else(|| inherited(name));
        value.is_some_and(|value| !value.is_empty() && value != "0")
    };
    let mangohud = is_on("MANGOHUD");
    let vkbasalt = is_on("ENABLE_VKBASALT");
    let switch = |name: &str, on: bool| (name.to_string(), u8::from(on).to_string());
    (
        vec![
            switch("MANGOHUD", mangohud),
            switch("ENABLE_VKBASALT", vkbasalt && !mangohud),
        ],
        mangohud && vkbasalt,
    )
}

/// DXVK 3.0 removed `DXVK_FRAME_RATE`, which many guides and other
/// launchers' scripts set, in favour of an option in `DXVK_CONFIG`. This adds
/// that option from the variable, as Proton's own script does. Older versions
/// don't know the option and still read the variable, so both stay. A limit
/// in the game's own `DXVK_CONFIG` comes later and wins, as does one in the
/// `DXVK_CONFIG` Laufzeit was started with, which this would otherwise
/// replace.
pub(super) fn keep_dxvk_frame_rate(env: &mut Vec<(String, String)>, inherited: Option<String>) {
    let value_of = |name: &str| {
        env.iter()
            .rev()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    let Some(limit) = value_of("DXVK_FRAME_RATE").and_then(|value| value.parse::<u32>().ok())
    else {
        return;
    };
    let existing = if env.iter().any(|(key, _)| key == "DXVK_CONFIG") {
        value_of("DXVK_CONFIG")
    } else {
        inherited.filter(|value| !value.trim().is_empty())
    };
    let mut config = format!("dxvk.maxFrameRate = {limit}");
    if let Some(existing) = existing {
        config = format!("{config};{existing}");
    }
    env.push(("DXVK_CONFIG".to_string(), config));
}

/// Appends the `LD_PRELOAD` Laufzeit itself was started with to the one set up
/// for the launch, which would otherwise replace it. That's how Steam
/// injects its overlay into a game it started via `--run`, so without this
/// GameMode (or a game's own `LD_PRELOAD`) would switch the overlay off. A
/// launch that doesn't set `LD_PRELOAD` inherits it unchanged anyway, and a
/// game's explicitly empty one still clears it.
pub(super) fn keep_inherited_preload(env: &mut [(String, String)], inherited: Option<String>) {
    let Some(inherited) = inherited.filter(|value| !value.trim().is_empty()) else {
        return;
    };
    // The last entry for a variable is the one the process gets.
    if let Some((_, value)) = env.iter_mut().rev().find(|(key, _)| key == "LD_PRELOAD") {
        if !value.is_empty() {
            value.push(':');
            value.push_str(&inherited);
        }
    }
}

/// Tells Proton's Wayland driver the `monitor` to start on. It goes by the
/// desktop's primary one, whatever X11's is. One the user named stays, also
/// where Laufzeit was started with it (`inherited`).
pub(super) fn set_wayland_monitor(
    env: &mut Vec<(String, String)>,
    monitor: &str,
    inherited: &dyn Fn(&str) -> Option<String>,
) {
    let value_of = |name: &str| {
        let set = env.iter().rev().find(|(key, _)| key == name);
        set.map(|(_, value)| value.clone())
            .or_else(|| inherited(name))
    };
    let on = |name| value_of(name).is_some_and(|value| !value.is_empty() && value != "0");
    let wayland = on("PROTON_ENABLE_WAYLAND") || on("PROTON_USE_WAYLAND");
    let named =
        value_of("PROTON_WAYLAND_MONITOR").or_else(|| value_of("WAYLANDDRV_PRIMARY_MONITOR"));
    if wayland && named.is_none() {
        env.push(("PROTON_WAYLAND_MONITOR".to_string(), monitor.to_string()));
    }
}
