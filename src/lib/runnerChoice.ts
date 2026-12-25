import { compareNames } from "#lib/compareNames.ts";
import type { Game, Runner, RunnerChoice, RunnerRelease } from "#lib/types.ts";

// A game's runner as one value for a picker: the runner's id for a fixed
// version, or with a prefix below "always the newest of its family" or "the
// one it has, which nobody chose".

const LATEST = "latest:";
const UNDECIDED = "undecided:";

export const latestValue = (runnerId: string): string => LATEST + runnerId;

export const isLatestValue = (value: string): boolean => value.startsWith(LATEST);

export const isUndecidedValue = (value: string): boolean => value.startsWith(UNDECIDED);

export const runnerIdOf = (value: string): string => (isLatestValue(value) || isUndecidedValue(value) ? value.slice(value.indexOf(":") + 1) : value);

export function runnerValue({ runner_id, runner_choice }: Pick<Game, "runner_id" | "runner_choice">): string {
  if (runner_choice === "fixed") return runner_id;
  return (runner_choice === "latest" ? LATEST : UNDECIDED) + runner_id;
}

/** What a new game starts out with: always the newest Proton, or the newest Wine without one. */
export function newestRunner(runners: Runner[]): Runner | undefined {
  // By name, its numbers compared as numbers: GE-Proton10-4 is newer than GE-Proton9-27.
  const newest = [...runners].sort((a, b) => compareNames(b.name, a.name));
  return newest.find((runner) => runner.kind === "proton") ?? newest[0];
}

/** The release to recommend to somebody without a runner: the newest finished one its developers stand by. */
export function recommendedRelease(releases: RunnerRelease[]): RunnerRelease | undefined {
  return releases.find((release) => !release.withdrawn && !release.prerelease);
}

export function runnerFields(value: string): { runner_id: string; runner_choice: RunnerChoice } {
  const runner_choice = isLatestValue(value) ? "latest" : isUndecidedValue(value) ? "unknown" : "fixed";
  return { runner_id: runnerIdOf(value), runner_choice };
}
