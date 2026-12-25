import { describe, expect, it } from "vitest";
import { mergeChanges, mergeGame } from "#lib/mergeChanges.ts";
import type { GameInput } from "#lib/types.ts";

const game = (changes: Partial<GameInput> = {}) =>
  ({
    name: "Quake",
    runner_id: "GE-Proton9-27",
    runner_choice: "fixed",
    env_vars: { DXVK_HUD: "fps" },
    notes: "",
    umu_id: null,
    umu_store: null,
    overrides: { performance: { gamemode_enabled: null }, proton: {}, fsr4_model: null },
    ...changes,
  }) as unknown as GameInput;

describe("mergeGame", () => {
  it("keeps what the command line changed while the form was open", () => {
    const now = game({ notes: "Works since GE-Proton10", env_vars: { DXVK_HUD: "fps", MANGOHUD: "1" } });
    const edited = game({ name: "Quake II", env_vars: { DXVK_HUD: "full" } });
    expect(mergeGame(now, game(), edited)).toEqual(game({ name: "Quake II", notes: "Works since GE-Proton10", env_vars: { DXVK_HUD: "full", MANGOHUD: "1" } }));
  });

  it("takes out what the form took out, and only that", () => {
    const now = game({ env_vars: { DXVK_HUD: "fps", MANGOHUD: "1" } });
    expect(mergeGame(now, game(), game({ env_vars: {} })).env_vars).toEqual({ MANGOHUD: "1" });
  });

  it("merges the overrides switch by switch", () => {
    const overrides = (gamemode: boolean | null, proton: Record<string, boolean>) =>
      ({ performance: { gamemode_enabled: gamemode }, proton, fsr4_model: null }) as unknown as GameInput["overrides"];
    const merged = mergeGame(game({ overrides: overrides(null, { A: true }) }), game(), game({ overrides: overrides(true, {}) }));
    expect(merged.overrides).toEqual(overrides(true, { A: true }));
  });

  it("never mixes the runner of one with the choice of the other", () => {
    const now = game({ runner_id: "GE-Proton10-4", runner_choice: "latest" });
    expect(mergeGame(now, game(), game({ runner_id: "wine-10" }))).toMatchObject({ runner_id: "wine-10", runner_choice: "fixed" });
    expect(mergeGame(now, game(), game({ name: "Q" }))).toMatchObject({ runner_id: "GE-Proton10-4", runner_choice: "latest" });
    const matched = game({ umu_id: "umu-1", umu_store: "gog" });
    expect(mergeGame(matched, game(), game({ umu_id: "umu-2" }))).toMatchObject({ umu_id: "umu-2", umu_store: null });
  });
});

describe("mergeChanges, for a settings page", () => {
  it("takes over settings restored meanwhile, but not over what's being edited", () => {
    const opened = { gamemode: false, sleep: false };
    const restored = { gamemode: true, sleep: false };
    expect(mergeChanges(restored, opened, opened)).toEqual(restored);
    expect(mergeChanges(restored, opened, { gamemode: false, sleep: true })).toEqual({ gamemode: true, sleep: true });
  });

  it("fills an empty page with the first settings", () => {
    expect(mergeChanges<object | null>({ gamemode: true }, null, null)).toEqual({ gamemode: true });
  });
});
