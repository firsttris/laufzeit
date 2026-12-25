import { sameFields } from "#lib/settings.ts";
import type { Game, GameInput, GraphicsConfig, MangoHudConfig, PerformanceConfig } from "#lib/types.ts";

// The few settings of a game that are switched most, for its page. As in
// the game's dialog, what matches the setting for all games isn't kept as
// the game's own.

export type QuickToggle = "mangohud" | "gamemode" | "gamescope";

export interface GlobalSettings {
  performance: PerformanceConfig;
  graphics: GraphicsConfig;
  overlay: MangoHudConfig;
}

export function isOn({ overrides }: Game, toggle: QuickToggle, all: GlobalSettings): boolean {
  switch (toggle) {
    case "mangohud":
      return overrides.overlay.enabled ?? all.overlay.enabled;
    case "gamemode":
      return overrides.performance.gamemode_enabled ?? all.performance.gamemode_enabled;
    case "gamescope":
      return (overrides.graphics.gamescope ?? all.graphics.gamescope).enabled;
  }
}

/** The game as it is, to save it with a change. */
export function inputOf(game: Game): GameInput {
  const { name, exe_path, prefix_path, runner_id, runner_choice, env_vars, launch_args, commands, notes, umu_id, umu_store, overrides } = game;
  return { name, exe_path, prefix_path, runner_id, runner_choice, env_vars, launch_args, commands, notes, umu_id, umu_store, overrides };
}

export function withToggle(game: Game, toggle: QuickToggle, on: boolean, all: GlobalSettings): GameInput {
  const { performance, graphics, overlay } = game.overrides;
  const overrides = { ...game.overrides };
  if (toggle === "mangohud") {
    overrides.overlay = { ...overlay, enabled: on === all.overlay.enabled ? null : on };
  } else if (toggle === "gamemode") {
    overrides.performance = { ...performance, gamemode_enabled: on === all.performance.gamemode_enabled ? null : on };
  } else {
    // Not `sameBlock`: switched off and on again, the game still has its own resolution.
    const next = { ...(graphics.gamescope ?? all.graphics.gamescope), enabled: on };
    overrides.graphics = { ...graphics, gamescope: sameFields(next, all.graphics.gamescope) ? null : next };
  }
  return { ...inputOf(game), overrides };
}
