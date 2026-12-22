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
    games: (byRunner.get(runner.id) ?? []).toSorted((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true })),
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
