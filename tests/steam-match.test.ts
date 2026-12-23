import { beforeEach, describe, expect, it, vi } from "vitest";
import { get } from "svelte/store";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invoke(...args),
  convertFileSrc: (p: string) => p,
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const meta = await import("#lib/stores/libraryMeta.ts");
const { getGameInfo, scoreGrade, steamAppAt, steamAppOf, steamStudioUrl, steamTagUrl } = await import("#lib/stores/gameInfo.ts");
import type { Compatibility, LibraryConfig } from "#lib/types.ts";

const library = (steam_apps: Record<string, number | null>): LibraryConfig => ({
  categories: [],
  favorites: [],
  hidden: [],
  activity: {},
  tested: {},
  steam_apps,
});
const compat = (id: number | null): Compatibility => ({ umu_id: id && `umu-${id}`, umu_store: null, protondb_tier: null, steam_app_id: id }) as Compatibility;

beforeEach(() => {
  invoke.mockReset();
  meta.compatibility.set({});
});

describe("which game on Steam it is", () => {
  it("is what the user said, then what the UMU id says", () => {
    expect(steamAppOf(library({ a: 2 }), compat(1), "a")).toBe(2);
    expect(steamAppOf(library({ a: null }), compat(1), "a")).toBeNull();
    expect(steamAppOf(library({}), compat(1), "a")).toBe(1);
    expect(steamAppOf(library({}), compat(null), "a")).toBeUndefined();
    expect(steamAppOf(library({}), undefined, "a")).toBeUndefined();
  });

  it("tells a game that isn't on Steam from one to look for", async () => {
    invoke.mockResolvedValue(null);
    await getGameInfo("Dispatch", null, null, null, "de");
    expect(invoke).toHaveBeenLastCalledWith("get_game_info", expect.objectContaining({ steamAppId: null, onSteam: false }));
    await getGameInfo("Dispatch", undefined, null, null, "de");
    expect(invoke).toHaveBeenLastCalledWith("get_game_info", expect.objectContaining({ steamAppId: null, onSteam: true }));
  });

  it("is told by a store page's address", () => {
    expect(steamAppAt("https://store.steampowered.com/app/2592160")).toBe(2592160);
    expect(steamAppAt("https://www.gog.com/game/dispatch")).toBeNull();
    expect(steamAppAt(null)).toBeNull();
  });

  it("brings the new game's rating at once, and takes the old one's away", async () => {
    meta.compatibility.set({ a: compat(1), b: compat(5) });
    const found: Record<string, unknown> = {
      set_steam_game: library({ a: 2 }),
      list_games: [],
      get_compatibility: { a: compat(2) },
    };
    invoke.mockImplementation(async (command: string) => found[command]);
    await meta.setSteamGame("a", 2);
    expect(invoke).toHaveBeenCalledWith("set_steam_game", { key: "a", appId: 2 });
    expect(get(meta.libraryMeta).steam_apps).toEqual({ a: 2 });
    expect(get(meta.compatibility)).toEqual({ a: compat(2), b: compat(5) });

    found.get_compatibility = {};
    await meta.setSteamGame("a", null);
    expect(get(meta.compatibility)).toEqual({ b: compat(5) });
  });

  it("keeps the picked game's rating when an earlier lookup answers late", async () => {
    let answerLate = (_: unknown) => {};
    const late = new Promise((resolve) => (answerLate = resolve));
    // The whole library's ratings, asked for before the choice.
    invoke.mockImplementation(async (_: string, args: { protondb?: boolean }) => (args.protondb ? late : { c: compat(1), d: compat(5) }));
    const wholeLibrary = meta.refreshCompatibility(["c", "d"]);
    await vi.waitFor(() => expect(invoke).toHaveBeenCalledTimes(2));

    const found: Record<string, unknown> = { set_steam_game: library({ c: 2 }), list_games: [], get_compatibility: { c: compat(2) } };
    invoke.mockImplementation(async (command: string) => found[command]);
    await meta.setSteamGame("c", 2);

    const rated = { ...compat(5), protondb_tier: "gold" };
    answerLate({ c: compat(1), d: rated });
    await wholeLibrary;
    expect(get(meta.compatibility)).toEqual({ c: compat(2), d: rated });
  });
});

describe("what's thought of a game", () => {
  it("is graded with Metacritic's limits", () => {
    expect([75, 74, 50, 49].map(scoreGrade)).toEqual(["good", "mixed", "mixed", "bad"]);
  });

  it("links to studios and tags whatever is in their names", () => {
    expect(steamStudioUrl("developer", "Thick & Thin")).toBe("https://store.steampowered.com/search/?developer=Thick+%26+Thin");
    expect(steamTagUrl("Hack & Slash", "de")).toBe("https://store.steampowered.com/tags/de/Hack%20%26%20Slash/");
  });
});
