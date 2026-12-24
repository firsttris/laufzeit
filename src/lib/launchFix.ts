import { inputOf } from "#lib/quickSettings.ts";
import type { Game, GameInput, Runner } from "#lib/types.ts";

// What a click can do about a failed start (see `commands::launch_problem`
// for how the causes are found).

export type LaunchFix = { kind: "packages"; packages: string[] } | { kind: "opengl" };

const OPENGL = "PROTON_USE_WINED3D";

/** The fix for a launch's error, or null where it takes more than a click. */
export function launchFix(error: unknown, game: Game, runners: Runner[]): LaunchFix | null {
  if (typeof error !== "object" || error === null || !("code" in error)) return null;
  if (error.code === "game_library_missing" && "packages" in error) {
    return { kind: "packages", packages: String(error.packages).split(" ") };
  }
  if (error.code === "game_needs_dotnet") return { kind: "packages", packages: ["dotnet48"] };
  // Only Proton has the switch, and once it's on it wasn't the answer.
  const proton = runners.find((runner) => runner.id === game.runner_id)?.kind === "proton";
  if (error.code === "game_needs_vulkan" && proton && !game.overrides.proton[OPENGL]) return { kind: "opengl" };
  return null;
}

export function withOpenGl(game: Game): GameInput {
  return { ...inputOf(game), overrides: { ...game.overrides, proton: { ...game.overrides.proton, [OPENGL]: true } } };
}
