import { get } from "svelte/store";
import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
const listen = vi.fn(async (name: string, handler: (event: { payload: unknown }) => void) => {
  void name;
  void handler;
  return () => {};
});
vi.mock("@tauri-apps/api/event", () => ({
  listen: (name: string, handler: (event: { payload: unknown }) => void) => listen(name, handler),
}));

const { cloudStates, enableCloudSaves, initCloudSaves, syncCloudSaves } = await import("#lib/stores/cloudSaves.ts");

const answer = (sync: () => unknown) =>
  invoke.mockImplementation(async (command: string) => (command === "sync_cloud_saves" ? sync() : command === "list_games" ? [] : null));
const fail = (code: string) => () => {
  throw { code };
};
const turnedOn = () => invoke.mock.calls.some(([command, args]) => command === "set_cloud_saves" && args.on);

beforeEach(() => {
  invoke.mockReset();
  cloudStates.set({});
});

describe("cloud saves", () => {
  it("are turned on after a first sync", async () => {
    answer(() => "conflict");
    await enableCloudSaves("g");
    expect(turnedOn()).toBe(true);
    expect(get(cloudStates).g).toEqual({ busy: false, result: "conflict" });
  });

  it("stay off for a game that has none", async () => {
    answer(fail("cloud_saves_unsupported"));
    await enableCloudSaves("g");
    expect(turnedOn()).toBe(false);
    expect(get(cloudStates).g.error).toEqual({ code: "cloud_saves_unsupported" });
  });

  it("wait for the first launch without a prefix, without an error", async () => {
    answer(fail("prefix_not_set_up"));
    await enableCloudSaves("g");
    expect(turnedOn()).toBe(true);
    expect(get(cloudStates).g).toEqual({ busy: false });
  });

  it("are turned on without a connection too, saying so", async () => {
    answer(fail("store_command_failed"));
    await enableCloudSaves("g");
    expect(turnedOn()).toBe(true);
    expect(get(cloudStates).g.error).toBeTruthy();
  });

  it("settle a conflict with the side that was picked", async () => {
    answer(() => "uploaded");
    await syncCloudSaves("g", "local");
    expect(invoke).toHaveBeenCalledWith("sync_cloud_saves", { id: "g", keep: "local" });
    expect(get(cloudStates).g.result).toBe("uploaded");
  });

  it("tell of a sync around a launch, listening once", () => {
    initCloudSaves();
    initCloudSaves();
    expect(listen).toHaveBeenCalledTimes(1);
    listen.mock.calls[0][1]({ payload: { id: "g", result: null, error: { code: "x" } } });
    expect(get(cloudStates).g).toEqual({ busy: false, result: undefined, error: { code: "x" } });
  });
});
