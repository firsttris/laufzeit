//! What a launch runs, and with which variables: worked out from the game,
//! its settings and what the system has, without starting or asking anything.

use std::path::{Path, PathBuf};

use super::launch_env::{
    add_game_env, keep_dxvk_frame_rate, keep_inherited_preload, mako_layer_switches,
};
use super::processes::GAME_ID_VAR;
use crate::commands::graphics::{gamescope_command, mako_env};
use crate::commands::graphics_cards::GraphicsCard;
use crate::commands::launch_problem;
use crate::commands::stores::StoreLaunch;
use crate::error::AppError;
use crate::models::{split_launch_args, EffectiveSettings, Game, RunnerKind};

type EnvVars = Vec<(String, String)>;

/// What a launch could use, as found right before it. A wrapper whose
/// program or service isn't there would exit at once and take the whole
/// launch down with it, since it's the process that gets started.
#[derive(Debug, Default, Clone)]
pub(super) struct Available {
    /// Gamescope is installed, and Laufzeit doesn't run inside one already:
    /// nesting it again is pointless and often broken.
    pub(super) gamescope: bool,
    pub(super) mangoapp: bool,
    /// MAKO's launcher; `None` when it's off or not installed.
    pub(super) mako: Option<PathBuf>,
    pub(super) power_profiles: bool,
    /// systemd-inhibit. In a Flatpak the Inhibit portal does the same.
    pub(super) inhibit_sleep: bool,
    /// A daemon that sets priorities itself, which GameMode would fight.
    pub(super) competing_scheduler: bool,
}

pub(super) struct PlanInput<'a> {
    pub(super) game: &'a Game,
    pub(super) settings: &'a EffectiveSettings,
    pub(super) runner_kind: RunnerKind,
    /// umu-run or wine.
    pub(super) runner_binary: &'a Path,
    /// What the prefix and the store set up.
    pub(super) env: EnvVars,
    /// How the store starts the game, for one installed from there.
    pub(super) store: Option<&'a StoreLaunch>,
    pub(super) available: Available,
    /// The settings files of MangoHud and vkBasalt, when they're on.
    pub(super) mangohud_conf: Option<PathBuf>,
    pub(super) vkbasalt_conf: Option<PathBuf>,
    /// The graphics card the settings name, if it's in the computer.
    pub(super) gpu: Option<GraphicsCard>,
    /// Laufzeit's own environment.
    pub(super) inherited: &'a dyn Fn(&str) -> Option<String>,
}

#[derive(Debug)]
pub(super) struct LaunchPlan {
    /// The wrappers, outermost first, and the runner's binary.
    pub(super) command: Vec<String>,
    pub(super) env: EnvVars,
    pub(super) exe_path: PathBuf,
    pub(super) game_args: Vec<String>,
    /// For the launch's log: what was asked for but left out.
    pub(super) notes: Vec<&'static str>,
}

fn var(key: &str, value: impl Into<String>) -> (String, String) {
    (key.to_string(), value.into())
}

/// Puts `wrapper` around what's to be run so far.
fn wrap(command: &mut Vec<String>, wrapper: impl IntoIterator<Item = impl Into<String>>) {
    command.splice(0..0, wrapper.into_iter().map(Into::into));
}

pub(super) fn plan(input: PlanInput) -> Result<LaunchPlan, AppError> {
    let PlanInput {
        game,
        settings,
        runner_kind,
        runner_binary,
        mut env,
        store,
        available,
        mangohud_conf,
        vkbasalt_conf,
        gpu,
        inherited,
    } = input;
    let performance = &settings.performance;
    let graphics = &settings.graphics;
    let mut notes = Vec::new();

    // Gamescope goes outermost. It's a Vulkan program itself, so the
    // implicit-layer switches meant for the game would also load MangoHud
    // and vkBasalt into gamescope, drawing the overlay and applying the
    // effects a second time on its output. With gamescope, those only go to
    // the command inside it, and MangoHud preferably runs as gamescope's own
    // `--mangoapp`.
    let use_gamescope = graphics.gamescope.enabled && available.gamescope;
    let use_mangoapp = use_gamescope && mangohud_conf.is_some() && available.mangoapp;
    let mut layers: EnvVars = Vec::new();

    if let Some(conf) = mangohud_conf {
        // Also read by mangoapp, which gamescope starts with its own env.
        env.push(var("MANGOHUD_CONFIGFILE", conf.display().to_string()));
        if !use_mangoapp {
            layers.push(var("MANGOHUD", "1"));
        }
    }
    if let Some(conf) = vkbasalt_conf {
        layers.push(var("ENABLE_VKBASALT", "1"));
        layers.push(var("VKBASALT_CONFIG_FILE", conf.display().to_string()));
    }
    let mut game_only_env = EnvVars::new();
    if use_gamescope {
        game_only_env = layers;
    } else {
        env.extend(layers);
    }

    // GameMode writes niceness and the CPU governor directly, which fights a
    // competing scheduler daemon. The power profile stands in then, which
    // doesn't touch niceness at all.
    let scheduler_conflict = performance.gamemode_enabled && available.competing_scheduler;
    let use_power_profile =
        (performance.power_profile_enabled || scheduler_conflict) && available.power_profiles;
    if scheduler_conflict {
        notes.push(if use_power_profile {
            "[laufzeit] GameMode skipped: a competing scheduler daemon is active, using the performance power profile instead\n"
        } else {
            "[laufzeit] GameMode skipped: a competing scheduler daemon is active, and powerprofilesctl is not available\n"
        });
    } else if performance.gamemode_enabled {
        env.push(var("LD_PRELOAD", "libgamemodeauto.so.0"));
    }

    let mako = available.mako.filter(|_| graphics.mako.enabled);
    if mako.is_some() {
        env.extend(mako_env(&graphics.mako));
    } else if graphics.mako.enabled {
        notes.push("[laufzeit] Frame generation skipped: MAKO Renderer isn't installed\n");
    }

    // Otherwise DXVK tells the game there's no HDR.
    if use_gamescope && graphics.gamescope.hdr {
        env.push(var("DXVK_HDR", "1"));
    }

    if let Some(gpu) = gpu {
        env.extend(gpu.env());
    } else if graphics.gpu.is_some() {
        notes.push("[laufzeit] The chosen graphics card isn't there; the drivers pick one\n");
    }

    // Before the game's own env vars, so a hand-written entry for the same
    // variable still wins. Wine runners don't read these names at all.
    if runner_kind == RunnerKind::Proton {
        env.extend(game.umu_env());
        env.extend(settings.proton_env());
    }
    add_game_env(&mut env, &game.env_vars);
    launch_problem::yield_to_proton_log(&mut env);
    if runner_kind == RunnerKind::Wine {
        keep_dxvk_frame_rate(&mut env, inherited("DXVK_CONFIG"));
    }
    if mako.is_some() {
        let (switches, vkbasalt_dropped) = mako_layer_switches(&env, &game_only_env, inherited);
        if vkbasalt_dropped {
            notes.push("[laufzeit] vkBasalt skipped: MAKO can't run it together with MangoHud\n");
        }
        // Where they override everything else: `game_only_env` goes through
        // `env` in front of the game.
        if use_gamescope {
            game_only_env.extend(switches);
        } else {
            env.extend(switches);
        }
    }
    keep_inherited_preload(&mut env, inherited("LD_PRELOAD"));
    // Last, so a hand-written entry can't replace it: finding the game's
    // processes depends on it.
    env.retain(|(key, _)| key != GAME_ID_VAR);
    env.push(var(GAME_ID_VAR, game.id.to_string()));

    // From the inside out.
    let mut command = vec![runner_binary.display().to_string()];
    // Innermost, so its layer only gets into the game.
    if let Some(mako) = &mako {
        wrap(&mut command, [&mako.display().to_string(), "--"]);
    }
    // Holds the desktop at the "performance" profile for exactly as long as
    // the launch runs, even if it crashes: the hold lives on the D-Bus
    // connection it opens.
    if use_power_profile {
        // No `--` separator: `launch`'s `arguments` is an argparse
        // `REMAINDER` positional, which the upstream examples feed straight
        // after the named options rather than behind an explicit `--`.
        wrap(
            &mut command,
            [
                "powerprofilesctl",
                "launch",
                "--profile",
                "performance",
                "--reason",
                "Laufzeit: game running",
                "--appid",
                "laufzeit",
            ],
        );
    }
    if performance.inhibit_sleep_enabled && available.inhibit_sleep {
        wrap(
            &mut command,
            [
                "systemd-inhibit",
                "--mode=block",
                "--who=Laufzeit",
                "--why=A game is running",
                "--what=idle:sleep",
                "--",
            ],
        );
    }
    wrap(&mut command, split_launch_args(&game.commands.wrapper)?);
    // Opens its own nested compositor session; everything else runs in it.
    if use_gamescope {
        if !game_only_env.is_empty() {
            let vars = game_only_env.iter().map(|(k, v)| format!("{k}={v}"));
            wrap(&mut command, std::iter::once("env".to_string()).chain(vars));
        }
        wrap(
            &mut command,
            gamescope_command(&graphics.gamescope, use_mangoapp)?,
        );
    }

    // Per-game exe arguments (PortProton calls these `LAUNCH_PARAMETERS`),
    // e.g. `--launcher-skip -dx11`. A store game's own arguments go before
    // them and the account's after, as the store's tool orders them.
    let mut game_args = store.map_or_else(Vec::new, |launch| launch.game_args.clone());
    game_args.extend(split_launch_args(&game.launch_args)?);
    game_args.extend(store.iter().flat_map(|launch| launch.account_args.clone()));

    Ok(LaunchPlan {
        command,
        env,
        exe_path: store
            .map_or(&game.exe_path, |launch| &launch.exe_path)
            .clone(),
        game_args,
        notes,
    })
}

#[cfg(test)]
mod tests;
