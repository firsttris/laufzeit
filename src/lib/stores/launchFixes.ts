import { get, writable } from "svelte/store";
import { type LaunchFix, withOpenGl } from "#lib/launchFix.ts";
import { launchGame, updateGame } from "#lib/stores/games.ts";
import { installWinetricksVerbs } from "#lib/stores/winetricks.ts";
import type { Game } from "#lib/types.ts";

export interface LaunchFixState {
  /** What's being done right now. */
  busy: LaunchFix["kind"] | null;
  /** The failed start it's for, and why the fix failed too. */
  error: unknown;
  failed?: unknown;
}

/** The fixes tried for failed starts, by game: the button that started one may be gone by its end. */
export const launchFixes = writable<Record<string, LaunchFixState>>({});

/** Does what helps against a failed start and starts the game again; once at a time for each game. */
export async function applyLaunchFix(game: Game, fix: LaunchFix, error: unknown): Promise<void> {
  if (get(launchFixes)[game.id]?.busy) return;
  const set = (state: LaunchFixState) => launchFixes.update((all) => ({ ...all, [game.id]: state }));
  set({ busy: fix.kind, error });
  try {
    if (fix.kind === "packages") await installWinetricksVerbs(game.prefix_path, game.runner_id, fix.packages);
    else await updateGame(game.id, withOpenGl(game));
    await launchGame(game.id);
    launchFixes.update(({ [game.id]: _, ...others }) => others);
  } catch (e) {
    set({ busy: null, error, failed: e });
  }
}
