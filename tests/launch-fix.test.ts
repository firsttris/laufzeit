import { get } from "svelte/store";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { launchFix, withOpenGl } from "#lib/launchFix.ts";
import type { Game, Runner } from "#lib/types.ts";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
const { applyLaunchFix, launchFixes } = await import("#lib/stores/launchFixes.ts");

const game = { id: "g", runner_id: "GE", overrides: { proton: { OTHER: true } } } as unknown as Game;
const runners = [{ id: "GE", kind: "proton" }] as Runner[];

describe("launchFix", () => {
  it("installs what a missing library is in", () => {
    const error = { code: "game_library_missing", library: "XAudio2_7.dll", packages: "xact xact_x64" };
    expect(launchFix(error, game, runners)).toEqual({ kind: "packages", packages: ["xact", "xact_x64"] });
    expect(launchFix({ code: "game_needs_dotnet" }, game, runners)).toEqual({ kind: "packages", packages: ["dotnet48"] });
  });

  it("offers OpenGL once, and only where the runner can do it", () => {
    const error = { code: "game_needs_vulkan" };
    expect(launchFix(error, game, runners)).toEqual({ kind: "opengl" });
    expect(launchFix(error, game, [{ id: "GE", kind: "wine" }] as Runner[])).toBeNull();
    const changed = withOpenGl(game);
    expect(changed.overrides.proton).toEqual({ OTHER: true, PROTON_USE_WINED3D: true });
    expect(launchFix(error, { ...game, ...changed }, runners)).toBeNull();
  });

  it("offers nothing for any other error", () => {
    for (const error of [null, "Game exited with status 1", { code: "game_disk_full" }, { code: "game_exe_missing", path: "/x" }]) {
      expect(launchFix(error, game, runners)).toBeNull();
    }
  });
});

describe("applyLaunchFix", () => {
  const error = { code: "game_needs_dotnet" };
  const fix = { kind: "packages" as const, packages: ["dotnet48"] };
  const calls = (command: string) => invoke.mock.calls.filter(([name]) => name === command).length;

  beforeEach(() => {
    invoke.mockReset();
    launchFixes.set({});
  });

  it("runs once, however often its button comes back", async () => {
    let installed!: () => void;
    invoke.mockImplementation(async (command: string) => {
      if (command === "install_winetricks_verbs") await new Promise<void>((resolve) => (installed = resolve));
    });
    const first = applyLaunchFix(game, fix, error);
    expect(get(launchFixes).g).toMatchObject({ busy: "packages" });
    await applyLaunchFix(game, fix, error);
    expect(calls("install_winetricks_verbs")).toBe(1);
    installed();
    await first;
    expect(calls("launch_game")).toBe(1);
    expect(get(launchFixes)).toEqual({});
  });

  it("keeps why it failed, and can be tried again", async () => {
    const other = { ...game, id: "h" };
    invoke.mockRejectedValueOnce("no network");
    await applyLaunchFix(other, fix, error);
    expect(get(launchFixes).h).toEqual({ busy: null, error, failed: "no network" });
    expect(calls("launch_game")).toBe(0);
    invoke.mockResolvedValue(undefined);
    await applyLaunchFix(other, fix, error);
    expect(calls("launch_game")).toBe(1);
  });
});
