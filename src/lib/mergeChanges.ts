import { sameSettings } from "#lib/unsaved.ts";
import type { GameInput } from "#lib/types.ts";

// A form is filled when it opens and saves the whole thing. What the command
// line changed meanwhile must stay, so only what was changed in the form is
// put on top of what's there now.

type Fields = Record<string, unknown>;

const isFields = (value: unknown): value is Fields => typeof value === "object" && value !== null && !Array.isArray(value);

/** `now` with what's different between `opened` and `edited`, field by field. */
export function mergeChanges<T>(now: T, opened: T, edited: T): T {
  if (sameSettings(opened, edited)) return now;
  if (!isFields(now) || !isFields(opened) || !isFields(edited)) return edited;
  const keys = new Set([...Object.keys(now), ...Object.keys(edited)]);
  const merged = [...keys].map((key) => [key, mergeChanges<unknown>(now[key], opened[key], edited[key])] as const);
  // `undefined`: a variable or switch that was taken out.
  return Object.fromEntries(merged.filter(([, value]) => value !== undefined)) as T;
}

/** A game with what was changed in its form; the fields that only make sense together stay together. */
export function mergeGame(now: GameInput, opened: GameInput, edited: GameInput): GameInput {
  const runner = ({ runner_id, runner_choice }: GameInput) => ({ runner_id, runner_choice });
  const umu = ({ umu_id, umu_store }: GameInput) => ({ umu_id, umu_store });
  return {
    ...mergeChanges(now, opened, edited),
    ...runner(sameSettings(runner(opened), runner(edited)) ? now : edited),
    ...umu(sameSettings(umu(opened), umu(edited)) ? now : edited),
  };
}
