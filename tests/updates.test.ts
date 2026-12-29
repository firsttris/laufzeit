import { get } from "svelte/store";
import { beforeEach, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
let onProgress: (event: { payload: { version: string; downloaded: number; total: number | null } }) => void;
const stop = vi.fn();
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (_name: string, handler: typeof onProgress) => {
    onProgress = handler;
    return stop;
  },
}));

const updates = await import("#lib/stores/updates.ts");
const available = { kind: "available", version: "1.0.0", installable: true } as const;

beforeEach(() => {
  invoke.mockReset();
  stop.mockReset();
  updates.update.set({ kind: "unknown" });
  updates.setAutoCheck(true);
});

it("finds a newer version, or says there is none", async () => {
  invoke.mockResolvedValueOnce({ version: "1.0.0", installable: true });
  await updates.checkForUpdate();
  expect(get(updates.update)).toEqual(available);
  invoke.mockResolvedValueOnce(null);
  await updates.checkForUpdate();
  expect(get(updates.update)).toEqual({ kind: "current" });
});

it("keeps a found update when a later check fails", async () => {
  updates.update.set(available);
  invoke.mockRejectedValueOnce("offline");
  await expect(updates.checkForUpdate()).rejects.toBe("offline");
  expect(get(updates.update)).toEqual(available);
});

it("looks by itself only while that's switched on", () => {
  invoke.mockResolvedValue(null);
  updates.setAutoCheck(false);
  updates.watchForUpdates()();
  expect(invoke).not.toHaveBeenCalled();
  updates.setAutoCheck(true);
  updates.watchForUpdates()();
  expect(invoke).toHaveBeenCalledWith("check_for_update");
});

it("shows the download's progress and then waits for the restart", async () => {
  updates.update.set(available);
  let done!: (version: string) => void;
  invoke.mockReturnValueOnce(new Promise<string>((resolve) => (done = resolve)));
  const installing = updates.installUpdate();
  await Promise.resolve();
  onProgress({ payload: { version: "1.0.0", downloaded: 25, total: 100 } });
  expect(get(updates.update)).toEqual({ kind: "installing", version: "1.0.0", percent: 25 });
  // A check in between doesn't disturb it.
  await updates.checkForUpdate();
  expect(invoke).toHaveBeenCalledTimes(1);
  done("1.0.0");
  await installing;
  expect(get(updates.update)).toEqual({ kind: "ready", version: "1.0.0" });
  expect(stop).toHaveBeenCalled();
});

it("names the version that was installed, not the one found a day earlier", async () => {
  updates.update.set(available);
  invoke.mockResolvedValueOnce("1.0.1");
  await updates.installUpdate();
  expect(get(updates.update)).toEqual({ kind: "ready", version: "1.0.1" });
});

it("names the version being downloaded, not the one found a day earlier", async () => {
  updates.update.set(available);
  let done!: (version: string) => void;
  invoke.mockReturnValueOnce(new Promise<string>((resolve) => (done = resolve)));
  const installing = updates.installUpdate();
  await Promise.resolve();
  onProgress({ payload: { version: "1.0.1", downloaded: 25, total: 100 } });
  expect(get(updates.update)).toEqual({ kind: "installing", version: "1.0.1", percent: 25 });
  done("1.0.1");
  await installing;
});

it("offers the update again after it failed", async () => {
  updates.update.set(available);
  invoke.mockRejectedValueOnce({ code: "update_not_authorized" });
  await expect(updates.installUpdate()).rejects.toEqual({ code: "update_not_authorized" });
  expect(get(updates.update)).toEqual(available);
});
