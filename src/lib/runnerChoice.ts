import type { Game, RunnerChoice } from "#lib/types.ts";

// A game's runner as one value for a picker: the runner's id, or with the
// prefix below, "always the newest of that runner's family".

const LATEST = "latest:";

type Chosen = Pick<Game, "runner_id" | "runner_choice">;

export const latestValue = (runnerId: string): string => LATEST + runnerId;

export const isLatestValue = (value: string): boolean => value.startsWith(LATEST);

export const runnerIdOf = (value: string): string => (isLatestValue(value) ? value.slice(LATEST.length) : value);

export function runnerValue({ runner_id, runner_choice }: Chosen): string {
  return runner_choice === "latest" ? latestValue(runner_id) : runner_id;
}

/** The game's fields for a picked value; as `before` when nothing else was picked. */
export function runnerFields(value: string, before?: Chosen): { runner_id: string; runner_choice: RunnerChoice } {
  if (before && value === runnerValue(before)) return { runner_id: before.runner_id, runner_choice: before.runner_choice };
  return { runner_id: runnerIdOf(value), runner_choice: isLatestValue(value) ? "latest" : "fixed" };
}
