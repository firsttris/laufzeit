import { describe, expect, it } from "vitest";
import { launchFix, withOpenGl } from "#lib/launchFix.ts";
import type { Game, Runner } from "#lib/types.ts";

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
