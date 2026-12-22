import { expect, test, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

import { groupByKind, matchesRunnerFilter, matchesRunnerQuery, runnerEntries } from "#lib/runnerView.ts";
import type { Game, Runner } from "#lib/types.ts";

const runner = (name: string, kind: Runner["kind"] = "proton"): Runner => ({ id: name, name, path: `/r/${name}`, kind });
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
