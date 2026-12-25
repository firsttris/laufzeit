import { compareNames } from "#lib/compareNames.ts";
import { searchText } from "#lib/libraryView.ts";
import { newestFirst } from "#lib/stores/runners.ts";
import type { Game, Runner } from "#lib/types.ts";

// What the runners page shows: each runner with the games on it, by kind,
// filtered and sorted. Kept free of Svelte so it can be tested.

export type RunnerFilter = "all" | "used" | "unused";
export type RunnerSort = "name" | "games";

export interface RunnerEntry {
  runner: Runner;
  /** The games that use it, by name. */
  games: Game[];
}

export interface RunnerGroup {
  kind: Runner["kind"];
  entries: RunnerEntry[];
}

/** Each runner, the newest first, with its games. */
export function runnerEntries(runners: Runner[], games: Game[]): RunnerEntry[] {
  const byRunner = Map.groupBy(games, (game) => game.runner_id);
  return newestFirst(runners).map((runner) => ({
    runner,
    games: (byRunner.get(runner.id) ?? []).toSorted((a, b) => compareNames(a.name, b.name)),
  }));
}

export function matchesRunnerFilter(entry: RunnerEntry, filter: RunnerFilter): boolean {
  return filter === "all" || (filter === "used") === entry.games.length > 0;
}

/** By the runner's name or the name of a game on it. */
export function matchesRunnerQuery(entry: RunnerEntry, query: string): boolean {
  const wanted = searchText(query.trim());
  return [entry.runner.name, ...entry.games.map((g) => g.name)].some((name) => searchText(name).includes(wanted));
}

/** Proton and Wine apart, Proton first; a kind without any is left out. */
export function groupByKind(entries: RunnerEntry[], sort: RunnerSort): RunnerGroup[] {
  const sorted = sort === "games" ? entries.toSorted((a, b) => b.games.length - a.games.length) : entries;
  return (["proton", "wine"] as const)
    .map((kind) => ({ kind, entries: sorted.filter((e) => e.runner.kind === kind) }))
    .filter((group) => group.entries.length > 0);
}

// --- All games to the newest version ---

export interface LatestPlan {
  /** Proton games nobody chose a runner for, by the runner they have. */
  groups: RunnerEntry[];
  /** How many of them change, with the runners in `keep` left alone. */
  changing: number;
  /** How many stay because their prefix has a game with a runner of its own. */
  held: number;
}

/** What `use_latest_runners` would do (see `commands::latest_runners`). */
export function latestPlan(entries: RunnerEntry[], games: Game[], keep: ReadonlySet<string>): LatestPlan {
  const groups = entries
    .filter((entry) => entry.runner.kind === "proton")
    .map(({ runner, games }) => ({ runner, games: games.filter((game) => game.runner_choice === "unknown") }))
    .filter((group) => group.games.length > 0);
  // Of all games: one set to a runner that was deleted holds its prefix too.
  const fixed = new Set(games.filter((g) => g.runner_choice === "fixed" || (g.runner_choice === "unknown" && keep.has(g.runner_id))).map((g) => g.prefix_path));
  const candidates = groups.filter((group) => !keep.has(group.runner.id)).flatMap((group) => group.games);
  const held = candidates.filter((game) => fixed.has(game.prefix_path)).length;
  return { groups, changing: candidates.length - held, held };
}
