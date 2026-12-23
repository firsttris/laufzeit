import { expect, test } from "vitest";
import { runnerFields, runnerIdOf, runnerValue } from "#lib/runnerChoice.ts";

test("a picked version is fixed, the newest follows", () => {
  expect(runnerFields("GE-Proton9-27")).toEqual({ runner_id: "GE-Proton9-27", runner_choice: "fixed" });
  expect(runnerFields("latest:GE-Proton10-4")).toEqual({ runner_id: "GE-Proton10-4", runner_choice: "latest" });
});

test("saving without picking a runner decides nothing", () => {
  for (const runner_choice of ["unknown", "latest", "fixed"] as const) {
    const game = { runner_id: "GE-Proton10-4", runner_choice };
    expect(runnerFields(runnerValue(game))).toEqual(game);
  }
});

test("the version a game has can be picked to fix it", () => {
  expect(runnerValue({ runner_id: "GE-Proton10-4", runner_choice: "unknown" })).not.toBe("GE-Proton10-4");
});

test("the runner's id is known either way", () => {
  expect(runnerIdOf("latest:GE-Proton10-4")).toBe("GE-Proton10-4");
  expect(runnerIdOf("wine-11.0")).toBe("wine-11.0");
});
