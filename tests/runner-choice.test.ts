import { expect, test } from "vitest";
import { newestRunner, recommendedRelease, runnerFields, runnerIdOf, runnerValue } from "#lib/runnerChoice.ts";
import type { Runner, RunnerRelease } from "#lib/types.ts";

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

test("a new game starts with the newest Proton, or the newest Wine without one", () => {
  const runner = (name: string, kind: Runner["kind"]) => ({ id: name, name, kind }) as Runner;
  const wine = runner("wine-11.0", "wine");
  expect(newestRunner([runner("GE-Proton9-27", "proton"), wine, runner("GE-Proton10-4", "proton")])?.id).toBe("GE-Proton10-4");
  expect(newestRunner([runner("wine-9.0", "wine"), wine])?.id).toBe("wine-11.0");
  expect(newestRunner([])).toBeUndefined();
});

test("a withdrawn or unfinished release isn't recommended", () => {
  const release = (tag: string, more = {}) => ({ tag, withdrawn: false, prerelease: false, ...more }) as RunnerRelease;
  expect(recommendedRelease([release("3", { prerelease: true }), release("2", { withdrawn: true }), release("1")])?.tag).toBe("1");
  expect(recommendedRelease([])).toBeUndefined();
});
