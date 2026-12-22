import { get } from "svelte/store";
import { beforeEach, expect, test, vi } from "vitest";

const handlers = new Map<string, (event: { payload: unknown }) => void>();
const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name: string, handler: (event: { payload: unknown }) => void) => {
    handlers.set(name, handler);
    return () => {};
  },
}));

import { actionError, attempt } from "#lib/stores/actionError.ts";
import { initRunnerDownloadEvents, runnerDownloadState, runners } from "#lib/stores/runners.ts";

beforeEach(() => {
  invoke.mockReset();
});

test("a click that works takes the last one's error away", async () => {
  await attempt(() => Promise.reject("boom"));
  expect(get(actionError)).toBe("boom");
  await attempt(async () => {});
  expect(get(actionError)).toBeNull();
});

test("a downloaded runner is done once it's in the list, not before", async () => {
  let answer: (list: unknown[]) => void = () => {};
  invoke.mockImplementation(() => new Promise((resolve) => (answer = resolve)));
  initRunnerDownloadEvents();
  handlers.get("runner-download-progress")?.({ payload: { tag: "GE-1", downloaded: 5, total: 5 } });
  handlers.get("runner-download-done")?.({ payload: { tag: "GE-1" } });
  expect(get(runnerDownloadState)["GE-1"]?.done).toBe(false);
  answer([{ id: "GE-1", name: "GE-1", kind: "proton", path: "/x" }]);
  await vi.waitFor(() => expect(get(runnerDownloadState)["GE-1"]?.done).toBe(true));
  expect(get(runners)).toHaveLength(1);
});
