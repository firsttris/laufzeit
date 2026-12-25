import { beforeEach, describe, expect, it, vi } from "vitest";
import { get } from "svelte/store";
import type { Game } from "#lib/types.ts";

const listeners = new Map<string, (event: { payload: unknown }) => void>();
const invoke = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invoke(...args),
  convertFileSrc: (path: string) => `asset://${path}`,
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name: string, handler: (event: { payload: unknown }) => void) => {
    listeners.set(name, handler);
    return () => listeners.delete(name);
  },
}));

const stores = await import("#lib/stores/gameStores.ts");
const { games } = await import("#lib/stores/games.ts");
const { entriesOf } = await import("#lib/libraryView.ts");
const {
  storeGames,
  uninstallStoreGame,
  formatBytes,
  notInstalled,
  storeGameKey,
  storeCoverUrl,
  installStoreGame,
  initStoreEvents,
  storeInstalls,
  storeInstallErrors,
} = stores;

const game = (app_name: string, game_id: string | null = null) => ({
  store: "epic" as const,
  app_name,
  title: app_name,
  cover_path: null,
  game_id,
  update_available: false,
});

function answer(commands: Record<string, (args: Record<string, unknown>) => unknown>) {
  invoke.mockImplementation(async (cmd: string, args: Record<string, unknown>) => {
    if (cmd in commands) return commands[cmd]!(args);
    // The refreshes after an install.
    if (cmd === "list_games" || cmd === "list_store_games" || cmd === "list_prefixes" || cmd === "list_partial_installs") return [];
    throw new Error(`unexpected ${cmd}`);
  });
}

beforeEach(() => {
  invoke.mockReset();
  storeInstalls.set({});
  storeInstallErrors.set({});
});

describe("store helpers", () => {
  it("formats sizes in decimal units", () => {
    expect(formatBytes(0, "en")).toBe("0 B");
    expect(formatBytes(999, "en")).toBe("999 B");
    expect(formatBytes(19_756_849_152, "en")).toBe("19.8 GB");
    expect(formatBytes(240_000_000_000, "en")).toBe("240 GB");
    expect(formatBytes(19_756_849_152, "de")).toBe("19,8 GB");
    expect(formatBytes(null)).toBeNull();
    expect(formatBytes(-1)).toBeNull();
  });

  it("lists only the games not installed yet", () => {
    expect(notInstalled([game("A"), game("B", "id-b")]).map((g) => g.app_name)).toEqual(["A"]);
  });

  it("names the stores", () => {
    expect(stores.storeName("epic")).toBe("Epic Games");
    expect(stores.storeName("gog")).toBe("GOG");
    expect(stores.storeName("amazon")).toBe("Amazon Games");
  });

  it("keys games by store and id", () => {
    expect(storeGameKey("epic", "Fortnite")).toBe("epic:Fortnite");
  });

  it("loads covers through the asset protocol", () => {
    expect(storeCoverUrl({ ...game("A"), cover_path: "/data/artwork/store-epic-A.jpg" })).toBe("asset:///data/artwork/store-epic-A.jpg");
    expect(storeCoverUrl(game("A"))).toBeNull();
  });
});

describe("installing a store game", () => {
  const options = {
    install_dir: "/games",
    prefix_path: null,
    runner_id: "GE-Proton10-4",
    runner_choice: "latest" as const,
    content: { language: null, without_dlc: false },
  };

  it("shows progress while it runs and clears it after", async () => {
    let finish!: (value: unknown) => void;
    answer({ install_store_game: () => new Promise((resolve) => (finish = resolve)) });
    const done = installStoreGame("epic", "Lantern", options);
    expect(get(storeInstalls)).toEqual({ "epic:Lantern": 0 });
    finish({ id: "new" });
    expect(await done).toEqual({ id: "new" });
    expect(get(storeInstalls)).toEqual({});
    expect(invoke).toHaveBeenCalledWith("install_store_game", {
      store: "epic",
      appName: "Lantern",
      options,
    });
  });

  it("keeps a failure for the card", async () => {
    const error = { code: "store_install_failed", message: "no space", log_path: "/l.txt" };
    answer({
      install_store_game: () => {
        throw error;
      },
    });
    expect(await installStoreGame("epic", "Lantern", options)).toBeNull();
    expect(get(storeInstallErrors)).toEqual({ "epic:Lantern": error });
  });

  it("doesn't treat a cancel as a failure", async () => {
    answer({
      install_store_game: () => {
        throw { code: "store_install_cancelled" };
      },
    });
    expect(await installStoreGame("epic", "Lantern", options)).toBeNull();
    expect(get(storeInstallErrors)).toEqual({});
  });
});

describe("installs of one store", () => {
  const options = {
    install_dir: "/games",
    prefix_path: null,
    runner_id: "GE-Proton10-4",
    runner_choice: "latest" as const,
    content: { language: null, without_dlc: false },
  };
  const started = () => invoke.mock.calls.filter(([cmd]) => cmd === "install_store_game").map(([, args]) => args.appName);

  function installsByHand() {
    const finish: Record<string, () => void> = {};
    answer({
      install_store_game: ({ appName }) => new Promise<void>((resolve) => (finish[appName as string] = resolve)),
      cancel_store_install: () => null,
    });
    return finish;
  }

  it("run one after another, other stores' alongside", async () => {
    const finish = installsByHand();
    const a = installStoreGame("epic", "A", options);
    const b = installStoreGame("epic", "B", options);
    const c = installStoreGame("gog", "C", options);
    expect(started()).toEqual(["A", "C"]);
    expect(get(stores.storeQueue)).toEqual(["epic:B"]);
    expect(Object.keys(get(storeInstalls))).toEqual(["epic:A", "epic:B", "gog:C"]);
    finish.A!();
    await a;
    await vi.waitFor(() => expect(started()).toEqual(["A", "C", "B"]));
    expect(get(stores.storeQueue)).toEqual([]);
    finish.B!();
    finish.C!();
    await Promise.all([b, c]);
    expect(get(storeInstalls)).toEqual({});
  });

  it("can be cancelled while they wait", async () => {
    const finish = installsByHand();
    const a = installStoreGame("epic", "A", options);
    const b = installStoreGame("epic", "B", options);
    await stores.cancelStoreInstall("epic", "B");
    expect(await b).toBeNull();
    expect(invoke).not.toHaveBeenCalledWith("cancel_store_install", expect.anything());
    expect(Object.keys(get(storeInstalls))).toEqual(["epic:A"]);
    finish.A!();
    await a;
    expect(started()).toEqual(["A"]);
  });

  it("aren't started twice", async () => {
    const finish = installsByHand();
    const a = installStoreGame("epic", "A", options);
    expect(await installStoreGame("epic", "A", options)).toBeNull();
    expect(Object.keys(get(storeInstalls))).toEqual(["epic:A"]);
    finish.A!();
    await a;
    expect(started()).toEqual(["A"]);
  });
});

describe("install events", () => {
  it("pick up installs a reloaded window didn't start, and their end", async () => {
    answer({
      list_store_installs: () => [{ store: "epic", app_name: "Ashen", percent: 42 }],
    });
    await initStoreEvents();
    await vi.waitFor(() => expect(get(storeInstalls)).toEqual({ "epic:Ashen": 42 }));

    listeners.get("store-install-progress")!({
      payload: { store: "epic", app_name: "Ashen", percent: 60 },
    });
    // Progress for an install this window doesn't know of is ignored.
    listeners.get("store-install-progress")!({
      payload: { store: "epic", app_name: "Other", percent: 10 },
    });
    expect(get(storeInstalls)).toEqual({ "epic:Ashen": 60 });

    listeners.get("store-install-finished")!({ payload: { store: "epic", app_name: "Ashen" } });
    expect(get(storeInstalls)).toEqual({});
  });
});

describe("a game that is installed or uninstalled", () => {
  // Its page is open meanwhile, and closes when the library doesn't have it.
  function watchLibrary() {
    const seen: string[] = [];
    const look = () => seen.push(entriesOf(get(games), get(storeGames)).find((entry) => entry.key === "epic:Lantern")?.kind ?? "gone");
    const stops = [games.subscribe(look), storeGames.subscribe(look)];
    return { seen, stop: () => stops.map((stop) => stop()) };
  }
  const installed = { id: "lantern", name: "Lantern", store: { store: "epic", app_name: "Lantern" } };
  const slowly = async (value: unknown) => {
    await new Promise((resolve) => setTimeout(resolve, 5));
    return value;
  };

  it("never leaves the library in between", async () => {
    games.set([]);
    storeGames.set([game("Lantern")]);
    const library = watchLibrary();
    answer({
      install_store_game: () => installed,
      list_games: () => slowly([installed]),
      list_store_games: () => [game("Lantern", "lantern")],
    });
    await installStoreGame("epic", "Lantern", {} as Parameters<typeof installStoreGame>[2]);
    expect(library.seen.at(-1)).toBe("game");

    answer({
      uninstall_store_game: () => null,
      list_games: () => [],
      list_store_games: () => slowly([game("Lantern")]),
    });
    await uninstallStoreGame("lantern");
    library.stop();
    expect(library.seen.at(-1)).toBe("store");
    expect(library.seen).not.toContain("gone");
  });
});

describe("updates", () => {
  const installed = { id: "g1", name: "Lantern", store: { store: "epic", app_name: "Lantern" } } as unknown as Game;

  beforeEach(() => {
    storeInstalls.set({});
    storeInstallErrors.set({});
  });

  it("knows the installed games with an update", () => {
    storeGames.set([{ ...game("Lantern", "g1"), update_available: true }, game("Ashen", "g2")]);
    expect([...get(stores.storeUpdates)]).toEqual(["g1"]);
  });

  it("asks every store, and still shows what the others found when one fails", async () => {
    const asked: unknown[] = [];
    invoke.mockImplementation(async (command: string, args: { store: string }) => {
      if (command === "check_store_updates") {
        asked.push(args);
        if (args.store === "gog") throw "offline";
        return args.store === "epic";
      }
      return [{ ...game("Lantern", "g1"), update_available: true }];
    });
    storeGames.set([]);
    await expect(stores.checkStoreUpdates(true)).rejects.toBe("offline");
    expect(asked).toHaveLength(3);
    expect(get(stores.storeUpdates).size).toBe(1);
    // In the background it's no news.
    await stores.checkStoreUpdates();
  });

  it("asks again every hour while Laufzeit runs on", async () => {
    vi.useFakeTimers();
    invoke.mockReset().mockResolvedValue(false);
    const asked = (command: string) => invoke.mock.calls.filter(([cmd]) => cmd === command);
    const stop = stores.watchStoreUpdates();
    expect(asked("check_store_updates")).toHaveLength(3);
    expect(asked("sync_due_store_library")).toHaveLength(3);
    await vi.advanceTimersByTimeAsync(2 * 60 * 60 * 1000);
    expect(asked("check_store_updates")).toHaveLength(9);
    expect(asked("check_store_updates").at(-1)).toEqual(["check_store_updates", { store: "amazon", force: false }]);
    expect(asked("sync_due_store_library")).toHaveLength(9);
    // Nothing was due, so the lists shown stay.
    expect(asked("list_store_games")).toHaveLength(0);
    stop();
    await vi.advanceTimersByTimeAsync(60 * 60 * 1000);
    expect(asked("check_store_updates")).toHaveLength(9);
    vi.useRealTimers();
  });

  it("shows games bought meanwhile, also when another store can't be reached", async () => {
    invoke.mockReset().mockImplementation(async (command: string, args: { store: string }) => {
      if (command === "sync_due_store_library") {
        if (args.store === "epic") throw "offline";
        return args.store === "gog";
      }
      return command === "list_store_games" ? [game("Bought")] : [];
    });
    storeGames.set([]);
    await stores.syncDueStoreLibraries();
    expect(get(storeGames).map(({ app_name }) => app_name)).toEqual(["Bought"]);
  });

  it("tries the same again after a failed repair", async () => {
    const actions: unknown[] = [];
    invoke.mockImplementation(async (command: string, args: { action: string }) => {
      if (command !== "maintain_store_game") return [];
      actions.push(args.action);
      if (actions.length === 1) throw "broken";
    });
    await stores.maintainStoreGame(installed, "repair");
    expect(get(storeInstallErrors)["epic:Lantern"]).toBe("broken");
    await stores.maintainStoreGame(installed);
    expect(actions).toEqual(["repair", "repair"]);
    expect(get(storeInstallErrors)["epic:Lantern"]).toBeUndefined();
    expect(get(storeInstalls)).toEqual({});
  });
});
