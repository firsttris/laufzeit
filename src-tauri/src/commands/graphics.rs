use crate::error::AppError;
use std::fs;
use std::path::PathBuf;

use tauri::{AppHandle, Manager, State};

use crate::config::{edit_config, ConfigState};
use crate::env::{self, Env};
use crate::host_env::is_flatpak;
use crate::lock::LockExt;
use crate::models::{
    split_launch_args, GamescopeFilter, GamescopeSettings, GraphicsConfig, MakoMode, MakoSettings,
    VkBasaltSettings,
};

/// One file per game, since vkBasalt settings can be overridden per game
/// (see `GraphicsOverrides`) — a shared file would let a second game's launch
/// rewrite the effects of one that's still running.
pub(crate) fn vkbasalt_conf_path(app: &AppHandle, game_id: &str) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve data directory: {e}"))?
        .join("vkbasalt")
        .join(format!("{game_id}.conf")))
}

/// Builds a vkBasalt.conf (see https://github.com/DadSchoorse/vkBasalt) from
/// the app's settings. Unlike MangoHud's boolean-by-presence format, vkBasalt
/// needs an explicit `effects = ` chain (colon-separated, applied in that
/// order) plus each active effect's own parameters — so, unlike
/// `mangohud::render_conf`, this always writes the enabled effects' tuning
/// values rather than just their presence.
///
/// Only vkBasalt's builtin effects (`cas`, `dls`, `fxaa`, `smaa`, `lut`) are
/// used: any other name in `effects` is looked up as a ReShade shader whose
/// path the config has to provide, and fails without one.
fn render_vkbasalt_conf(settings: &VkBasaltSettings) -> String {
    let mut effects = Vec::new();
    if settings.sharpen {
        effects.push("cas");
    }
    if settings.smaa {
        effects.push("smaa");
    }

    let mut lines = vec![format!("effects = {}", effects.join(":"))];

    if settings.sharpen {
        lines.push(format!("casSharpness = {}", settings.sharpness));
    }
    if settings.smaa {
        lines.push("smaaEdgeDetection = luma".to_string());
        lines.push("smaaThreshold = 0.05".to_string());
        lines.push("smaaMaxSearchSteps = 32".to_string());
        lines.push("smaaMaxSearchStepsDiag = 16".to_string());
        lines.push("smaaCornerRounding = 25".to_string());
    }

    lines.push("enableOnLaunch = True".to_string());
    lines.join("\n") + "\n"
}

/// Writes this game's `vkBasalt.conf` from the given settings and returns
/// its path, for `launch_game` to point `VKBASALT_CONFIG_FILE` at.
/// Regenerated on every launch — same rationale as
/// `mangohud::ensure_mangohud_conf`.
pub fn ensure_vkbasalt_conf(
    app: &AppHandle,
    game_id: &str,
    settings: &VkBasaltSettings,
) -> Result<PathBuf, String> {
    let path = vkbasalt_conf_path(app, game_id)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
    }
    fs::write(&path, render_vkbasalt_conf(settings))
        .map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    Ok(path)
}

/// gamescope's own command line up to and including the `--`.
///
/// gamescope exits when it's given a width without a height, so a lone width
/// is left out; from a lone height it works out a 16:9 width itself.
///
/// The user's own options come last and win: gamescope takes the last one.
pub(crate) fn gamescope_command(
    settings: &GamescopeSettings,
    mangoapp: bool,
) -> Result<Vec<String>, AppError> {
    let mut command = vec!["gamescope".to_string()];
    let mut size = |width_flag: &str, height_flag: &str, width: Option<u32>, height| {
        let Some(height): Option<u32> = height else {
            return;
        };
        if let Some(width) = width {
            command.extend([width_flag.to_string(), width.to_string()]);
        }
        command.extend([height_flag.to_string(), height.to_string()]);
    };
    size("-w", "-h", settings.width, settings.height);
    size("-W", "-H", settings.output_width, settings.output_height);

    if let Some(filter) = settings.filter {
        let name = match filter {
            GamescopeFilter::Fsr => "fsr",
            GamescopeFilter::Nis => "nis",
            GamescopeFilter::Linear => "linear",
            GamescopeFilter::Pixel => "pixel",
            GamescopeFilter::Nearest | GamescopeFilter::Integer => "nearest",
        };
        if filter == GamescopeFilter::Integer {
            command.extend(["-S".to_string(), "integer".to_string()]);
        }
        command.extend(["-F".to_string(), name.to_string()]);
        if matches!(filter, GamescopeFilter::Fsr | GamescopeFilter::Nis) {
            if let Some(sharpness) = settings.sharpness {
                let value = 20_u8.saturating_sub(sharpness);
                command.extend(["--sharpness".to_string(), value.to_string()]);
            }
        }
    }
    if let Some(fps) = settings.fps_limit {
        command.extend(["-r".to_string(), fps.to_string()]);
    }
    if settings.fullscreen {
        command.push("-f".to_string());
    }
    for (on, option) in [
        (settings.hdr, "--hdr-enabled"),
        (settings.adaptive_sync, "--adaptive-sync"),
        (settings.grab_cursor, "--force-grab-cursor"),
        (mangoapp, "--mangoapp"),
    ] {
        if on {
            command.push(option.to_string());
        }
    }
    command.extend(split_launch_args(&settings.extra_args)?);
    command.push("--".to_string());
    Ok(command)
}

/// MAKO's launcher, which loads its Vulkan layer into the command it's given:
/// on `PATH` (the Arch package), or in `~/.local/bin`, where MAKO's installer
/// puts it and which not every desktop has on `PATH`. In a Flatpak, MAKO
/// needs a runtime extension instead, so there's none.
pub(crate) fn mako_launcher() -> Option<PathBuf> {
    if is_flatpak() {
        return None;
    }
    mako_launcher_in(&env::process)
}

fn mako_launcher_in(env: Env) -> Option<PathBuf> {
    let on_path = env("PATH")
        .map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .unwrap_or_default();
    let local_bin = env("HOME").map(|home| PathBuf::from(home).join(".local/bin"));
    on_path
        .into_iter()
        .chain(local_bin)
        .map(|dir| dir.join("mako-launch"))
        .find(|path| path.is_file())
}

/// Whether MAKO is there to use, for the settings to say so if it isn't.
#[tauri::command]
pub fn mako_available() -> bool {
    mako_launcher().is_some()
}

/// Laufzeit's MAKO settings as MAKO's environment-only configuration, which
/// stands in for a profile in its `conf.toml`, so that file stays the user's.
pub(crate) fn mako_env(settings: &MakoSettings) -> Vec<(String, String)> {
    let mode = match settings.mode {
        MakoMode::Quality => "quality",
        MakoMode::Balanced => "balanced",
        MakoMode::Performance => "performance",
        MakoMode::ExtraPerformance => "extra-performance",
    };
    [
        ("MAKO_ENV", "1".to_string()),
        ("MAKO_FRAME_GENERATION_MODEL", "mako-fg".to_string()),
        (
            "MAKO_MULTIPLIER",
            settings.multiplier.clamp(2, 5).to_string(),
        ),
        ("MAKO_FG_MODE", mode.to_string()),
    ]
    .map(|(name, value)| (name.to_string(), value))
    .to_vec()
}

#[tauri::command]
pub fn get_graphics_config(state: State<ConfigState>) -> Result<GraphicsConfig, AppError> {
    let config = state.locked();
    Ok(config.graphics.clone())
}

#[tauri::command(async)]
pub fn save_graphics_config(
    app: AppHandle,
    config: GraphicsConfig,
) -> Result<GraphicsConfig, AppError> {
    edit_config(&app, |app_config| {
        app_config.graphics = config;
        Ok(app_config.graphics.clone())
    })
}

#[cfg(test)]
mod tests;
