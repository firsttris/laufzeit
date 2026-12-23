import { expect, test, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { groupByKind, latestPlan, matchesRunnerFilter, matchesRunnerQuery, runnerEntries } from "#lib/runnerView.ts";
import type { Game, Runner } from "#lib/types.ts";

const runner = (name: string, kind: Runner["kind"] = "proton"): Runner => ({ id: name, name, path: `/r/${name}`, kind, family: "", latest: false });
const game = (name: string, runner_id: string) => ({ id: name, name, runner_id }) as Game;

const entries = runnerEntries(
  [runner("GE-Proton9-27"), runner("wine-10.12", "wine"), runner("GE-Proton10-4")],
  [game("Portal 10", "GE-Proton9-27"), game("Portal 2", "GE-Proton9-27"), game("Ōkami", "wine-10.12"), game("Gone", "deleted")],
);
const names = (list: typeof entries) => list.map((e) => e.runner.name);

test("runners come newest first, each with its games by name", () => {
  expect(names(entries)).toEqual(["wine-10.12", "GE-Proton10-4", "GE-Proton9-27"]);
  expect(entries[2]!.games.map((g) => g.name)).toEqual(["Portal 2", "Portal 10"]);
});

test("filters keep the used or the unused ones", () => {
  expect(names(entries.filter((e) => matchesRunnerFilter(e, "all")))).toHaveLength(3);
  expect(names(entries.filter((e) => matchesRunnerFilter(e, "used")))).toEqual(["wine-10.12", "GE-Proton9-27"]);
  expect(names(entries.filter((e) => matchesRunnerFilter(e, "unused")))).toEqual(["GE-Proton10-4"]);
});

test("the search finds a runner by its name and by a game on it", () => {
  expect(names(entries.filter((e) => matchesRunnerQuery(e, " proton10")))).toEqual(["GE-Proton10-4"]);
  expect(names(entries.filter((e) => matchesRunnerQuery(e, "okami")))).toEqual(["wine-10.12"]);
  expect(entries.filter((e) => matchesRunnerQuery(e, ""))).toHaveLength(3);
});

test("Proton and Wine are apart, and the most used can come first", () => {
  expect(groupByKind(entries, "name").map((g) => [g.kind, names(g.entries)])).toEqual([
    ["proton", ["GE-Proton10-4", "GE-Proton9-27"]],
    ["wine", ["wine-10.12"]],
  ]);
  expect(names(groupByKind(entries, "games")[0]!.entries)).toEqual(["GE-Proton9-27", "GE-Proton10-4"]);
  expect(groupByKind([entries[0]!], "name").map((g) => g.kind)).toEqual(["wine"]);
});

const chosen = (name: string, runner_id: string, prefix_path: string, runner_choice: Game["runner_choice"] = "unknown") =>
  ({ id: name, name, runner_id, prefix_path, runner_choice }) as Game;

const planOf = (runners: Runner[], games: Game[], keep: string[] = []) => latestPlan(runnerEntries(runners, games), games, new Set(keep));

test("all Proton games nobody chose a runner for go to the newest", () => {
  const runners = [runner("GE-Proton9-27"), runner("GE-Proton10-4"), runner("wine-10.12", "wine")];
  const games = [
    chosen("a", "GE-Proton9-27", "/a"),
    chosen("b", "GE-Proton10-4", "/b"),
    chosen("mine", "GE-Proton9-27", "/shared", "fixed"),
    chosen("beside mine", "GE-Proton10-4", "/shared"),
    chosen("already", "GE-Proton10-4", "/c", "latest"),
    chosen("wine", "wine-10.12", "/d"),
  ];
  const plan = planOf(runners, games);
  expect(plan.groups.map((g) => [g.runner.id, g.games.map((game) => game.name)])).toEqual([
    ["GE-Proton10-4", ["b", "beside mine"]],
    ["GE-Proton9-27", ["a"]],
  ]);
  expect([plan.changing, plan.held]).toEqual([2, 1]);
  expect(planOf(runners, games, ["GE-Proton9-27"]).changing).toBe(1);
});

test("a kept version holds the other games of its prefixes too", () => {
  const games = [chosen("a", "GE-Proton9-27", "/shared"), chosen("b", "GE-Proton10-4", "/shared")];
  const plan = planOf([runner("GE-Proton9-27"), runner("GE-Proton10-4")], games, ["GE-Proton9-27"]);
  expect(plan).toMatchObject({ changing: 0, held: 1 });
});

test("a game fixed to a deleted runner holds its prefix as well", () => {
  const games = [chosen("a", "GE-Proton9-27", "/shared"), chosen("mine", "GE-Proton8-32", "/shared", "fixed")];
  expect(planOf([runner("GE-Proton9-27")], games)).toMatchObject({ changing: 0, held: 1 });
});
