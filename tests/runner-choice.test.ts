import { expect, test } from "vitest";
import { runnerFields, runnerIdOf, runnerValue } from "#lib/runnerChoice.ts";

const before = { runner_id: "GE-Proton10-4", runner_choice: "unknown" as const };

test("a picked version is fixed, the newest follows", () => {
  expect(runnerFields("GE-Proton9-27", before)).toEqual({ runner_id: "GE-Proton9-27", runner_choice: "fixed" });
  expect(runnerFields("latest:GE-Proton10-4", before)).toEqual({ runner_id: "GE-Proton10-4", runner_choice: "latest" });
  expect(runnerFields("GE-Proton10-4")).toEqual({ runner_id: "GE-Proton10-4", runner_choice: "fixed" });
});

test("saving without picking a runner decides nothing", () => {
  expect(runnerFields(runnerValue(before), before)).toEqual(before);
  const latest = { ...before, runner_choice: "latest" as const };
  expect(runnerFields(runnerValue(latest), latest)).toEqual(latest);
});

test("the runner's id is known either way", () => {
  expect(runnerIdOf("latest:GE-Proton10-4")).toBe("GE-Proton10-4");
  expect(runnerIdOf("wine-11.0")).toBe("wine-11.0");
});
