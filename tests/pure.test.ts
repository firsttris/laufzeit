import { describe, expect, it } from "vitest";
import { prettifyExeName } from "#lib/gameName.ts";
import { formatEnvVars, invalidEnvLines, parseEnvVars } from "#lib/envVars.ts";
import { numberIn, sameBlock, sameFields } from "#lib/settings.ts";
import { loadAll } from "#lib/load.ts";
import { backendError, setLocale } from "#lib/i18n/index.svelte.ts";
import { prefixRunner } from "#lib/stores/runners.ts";
import type { Game } from "#lib/types.ts";

describe("prettifyExeName", () => {
  it("turns exe file names into titles", () => {
    expect(prettifyExeName("SomeGameTitle.exe")).toBe("Some Game Title");
    expect(prettifyExeName("DOOMEternal.EXE")).toBe("DOOM Eternal");
    expect(prettifyExeName("witcher3_launcher.exe")).toBe("witcher 3 launcher");
    expect(prettifyExeName("Game-Of.The_Year")).toBe("Game Of The Year");
    expect(prettifyExeName("  Already Clean  ")).toBe("Already Clean");
  });
});

describe("env vars", () => {
  it("parses one KEY=value per line", () => {
    expect(parseEnvVars("DXVK_HUD=fps\n\n  WINEDLLOVERRIDES = d3d11=n,b \nnot a var\n=nokey\nEMPTY=")).toEqual({
      DXVK_HUD: "fps",
      WINEDLLOVERRIDES: "d3d11=n,b",
      EMPTY: "",
    });
  });

  it("round-trips through the text form", () => {
    const vars = { A: "1", B: "x=y" };
    expect(parseEnvVars(formatEnvVars(vars))).toEqual(vars);
  });
});

describe("override folding", () => {
  it("compares numbers with a tolerance and everything else exactly", () => {
    expect(sameFields({ a: 0.1 + 0.2, b: "x" }, { a: 0.3, b: "x" })).toBe(true);
    expect(sameFields({ a: 1, b: "x" }, { a: 1, b: "y" })).toBe(false);
    expect(sameFields({ a: null }, { a: null })).toBe(true);
  });

  it("treats two disabled blocks as the same whatever their values", () => {
    const gamescope = { enabled: false, width: 1920, fullscreen: true };
    expect(sameBlock(gamescope, { enabled: false, width: 1280, fullscreen: false })).toBe(true);
    expect(sameBlock({ ...gamescope, enabled: true }, { enabled: true, width: 1280, fullscreen: true })).toBe(false);
    expect(sameBlock({ ...gamescope, enabled: true }, { ...gamescope, enabled: true })).toBe(true);
  });
});

describe("numberIn", () => {
  it("brings a typed number into the field's range", () => {
    const typed = (valueAsNumber: number) => numberIn({ valueAsNumber, min: "1", max: "365" });
    expect([typed(7), typed(2.4), typed(9999), typed(-5), typed(0), typed(Number.NaN)]).toEqual([7, 2, 365, 1, 1, 1]);
  });
});

describe("loadAll", () => {
  it("waits for every load and rejects with the first failure", async () => {
    let finished = false;
    const slow = new Promise((resolve) =>
      setTimeout(() => {
        finished = true;
        resolve(true);
      }, 10),
    );
    await expect(loadAll(Promise.reject("first"), slow, Promise.reject("second"))).rejects.toBe("first");
    expect(finished).toBe(true);
    await expect(loadAll(Promise.resolve(1))).resolves.toBeUndefined();
  });
});

describe("backendError", () => {
  it("renders structured errors in the current language", () => {
    setLocale("en");
    expect(backendError({ code: "prefix_in_use", game_name: "Doom" })).toBe("“Doom” is still running in this prefix. Close the game first.");
    setLocale("de");
    expect(backendError({ code: "prefix_in_use", game_name: "Doom" })).toBe("„Doom“ läuft noch in diesem Prefix. Beende das Spiel zuerst.");
  });

  it("passes plain strings through and shows unknown codes as data", () => {
    expect(backendError("Could not read X")).toBe("Could not read X");
    expect(backendError({ code: "from_a_newer_backend", x: 1 })).toBe('{"code":"from_a_newer_backend","x":1}');
    expect(backendError(null)).toBe("");
    expect(backendError(undefined)).toBe("");
  });
});

describe("prefixRunner", () => {
  const game = (prefix_path: string, runner_id: string) => ({ prefix_path, runner_id }) as Game;

  it("picks the runner all of a prefix's games agree on", () => {
    const games = [game("/a", "wine-11"), game("/a", "wine-11"), game("/b", "ge-proton")];
    expect(prefixRunner(games, "/a")).toBe("wine-11");
    expect(prefixRunner([...games, game("/a", "ge-proton")], "/a")).toBe("");
    expect(prefixRunner(games, "/unused")).toBe("");
  });
});

describe("invalid environment variable lines", () => {
  it("are those without a name and a value", () => {
    expect(invalidEnvLines("DXVK_HUD=fps\n\n  A = b=c \nEMPTY=\n")).toEqual([]);
    expect(invalidEnvLines("DXVK_HUD fps\n=nokey\nMY VAR=1\nOK=1")).toEqual(["DXVK_HUD fps", "=nokey", "MY VAR=1"]);
  });
});
