import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { derived, get, writable } from "svelte/store";
import { refreshGames } from "#lib/stores/games.ts";
import { refreshPrefixes } from "#lib/stores/prefixes.ts";
import type {
  Game,
  StoreAccount,
  StoreGame,
  StoreInstallDefaults,
  StoreInstallFinishedPayload,
  StoreInstallOptions,
  StoreInstallProgressPayload,
  StoreKind,
  StoreMaintenance,
  StorePartialInstall,
} from "#lib/types.ts";

// Store accounts (Epic, for now) and their games — see `commands::stores`.
// "Store" here means a game store; the Svelte stores of this file are named
// after what they hold.

export const storeAccounts = writable<StoreAccount[]>([]);
export const storeGames = writable<StoreGame[]>([]);

/** A running install's progress (0–100), by `storeGameKey`. */
export const storeInstalls = writable<Record<string, number>>({});

/** The installs among `storeInstalls` waiting for another of their store, by `storeGameKey`. */
export const storeQueue = writable<string[]>([]);

/** What cancelled and failed installs left on the disk. */
export const storePartials = writable<StorePartialInstall[]>([]);

/** An install's failure, by `storeGameKey`, until it's dismissed or retried. */
export const storeInstallErrors = writable<Record<string, unknown>>({});

export function storeGameKey(store: StoreKind, appName: string): string {
  return `${store}:${appName}`;
}

/** The store's name as people know it. */
export function storeName(store: StoreKind): string {
  switch (store) {
    case "epic":
      return "Epic Games";
    case "gog":
      return "GOG";
    case "amazon":
      return "Amazon Games";
  }
}

/** The store games not installed yet: the ones the library shows besides its own. */
export function notInstalled(games: StoreGame[]): StoreGame[] {
  return games.filter((game) => game.game_id === null);
}

/** "18.4 GB" — decimal units, as stores and file managers show sizes. */
export function formatBytes(bytes: number | null | undefined, locale?: string): string | null {
  if (bytes == null || !Number.isFinite(bytes) || bytes < 0) return null;
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit++;
  }
  const digits = unit === 0 || value >= 100 ? 0 : 1;
  return `${value.toLocaleString(locale, { maximumFractionDigits: digits, minimumFractionDigits: digits })} ${units[unit]}`;
}

/** An asset-protocol URL for a store game's cached cover. */
export function storeCoverUrl(game: StoreGame): string | null {
  return game.cover_path ? convertFileSrc(game.cover_path) : null;
}

export async function refreshStoreAccounts(): Promise<void> {
  storeAccounts.set(await invoke<StoreAccount[]>("list_store_accounts"));
}

export async function refreshStoreGames(): Promise<void> {
  storeGames.set(await invoke<StoreGame[]>("list_store_games"));
}

export async function openStoreLogin(store: StoreKind): Promise<void> {
  await invoke("open_store_login", { store });
}

/**
 * Signs in in a window of Laufzeit's own that takes the code itself, then
 * fetches the account's games. False when the user closed the window.
 */
export async function loginStoreInApp(store: StoreKind): Promise<boolean> {
  const account = await invoke<StoreAccount | null>("login_store_in_app", { store });
  if (!account) return false;
  await refreshStoreAccounts();
  await syncStoreLibrary(store);
  return true;
}

/** Logs in with the pasted code, then fetches the account's games. */
export async function connectStore(store: StoreKind, code: string): Promise<void> {
  await invoke<StoreAccount>("connect_store", { store, code });
  await refreshStoreAccounts();
  await syncStoreLibrary(store);
}

export async function disconnectStore(store: StoreKind): Promise<void> {
  await invoke("disconnect_store", { store });
  await Promise.all([refreshStoreAccounts(), refreshStoreGames()]);
}

export async function syncStoreLibrary(store: StoreKind): Promise<void> {
  await invoke<StoreGame[]>("sync_store_library", { store });
  await Promise.all([refreshStoreGames(), refreshStoreAccounts()]);
}

export async function getStoreInstallDefaults(store: StoreKind, appName: string): Promise<StoreInstallDefaults> {
  return await invoke<StoreInstallDefaults>("get_store_install_defaults", { store, appName });
}

function setProgress(key: string, percent: number | null) {
  storeInstalls.update((installs) => {
    const next = { ...installs };
    if (percent === null) delete next[key];
    else next[key] = percent;
    return next;
  });
}

function setError(key: string, error: unknown) {
  storeInstallErrors.update((errors) => {
    const next = { ...errors };
    if (error === null) delete next[key];
    else next[key] = error;
    return next;
  });
}

export function dismissStoreInstallError(store: StoreKind, appName: string): void {
  setError(storeGameKey(store, appName), null);
}

// The stores' tools install one game at a time, so the others wait here for
// their turn. `resolve(false)` takes one out again.
const waiting: { store: StoreKind; key: string; resolve: (go: boolean) => void }[] = [];

function busy(store: StoreKind): boolean {
  return Object.keys(get(storeInstalls)).some((key) => key.startsWith(`${store}:`) && !waiting.some((w) => w.key === key));
}

function unqueue(index: number, go: boolean) {
  const [next] = waiting.splice(index, 1);
  storeQueue.set(waiting.map((w) => w.key));
  next?.resolve(go);
}

function startNext(store: StoreKind) {
  const index = waiting.findIndex((w) => w.store === store);
  if (index >= 0 && !busy(store)) unqueue(index, true);
}

/**
 * Runs a download of a store game, after those of the same store that already
 * do. Shows its progress in `storeInstalls` meanwhile. A failure is kept in
 * `storeInstallErrors` for the card to show, except a cancel, which is no
 * failure.
 */
async function download<T>(store: StoreKind, appName: string, work: () => Promise<T>): Promise<T | null> {
  const key = storeGameKey(store, appName);
  if (key in get(storeInstalls)) return null;
  setError(key, null);
  const wait = busy(store);
  if (wait) {
    const turn = new Promise<boolean>((resolve) => waiting.push({ store, key, resolve }));
    storeQueue.set(waiting.map((w) => w.key));
    setProgress(key, 0);
    if (!(await turn)) {
      setProgress(key, null);
      return null;
    }
  } else {
    setProgress(key, 0);
  }
  try {
    return await work();
  } catch (e) {
    if (!isCancelled(e)) setError(key, e);
    return null;
  } finally {
    setProgress(key, null);
    startNext(store);
    await refreshInstalled();
  }
}

/** Installs a store game. Resolves once it's in the library. */
export async function installStoreGame(store: StoreKind, appName: string, options: StoreInstallOptions): Promise<Game | null> {
  return await download(store, appName, () => invoke<Game>("install_store_game", { store, appName, options }));
}

// What was last done to each game, to try the same again.
const lastAction = new Map<string, StoreMaintenance>();

/** Updates or repairs an installed store game; without `action`, whichever failed before. */
export async function maintainStoreGame(game: Game, action = lastAction.get(game.id) ?? "update"): Promise<void> {
  if (!game.store) return;
  lastAction.set(game.id, action);
  await download(game.store.store, game.store.app_name, () => invoke<void>("maintain_store_game", { id: game.id, action }));
}

/** The ids of the installed games their store has a newer version of. */
export const storeUpdates = derived(
  storeGames,
  ($games) => new Set($games.filter((game) => game.update_available).flatMap((game) => (game.game_id ? [game.game_id] : []))),
);

/**
 * Asks the stores for updates of the installed games: those not asked for a
 * while, or all with `force`. One that can't be reached doesn't keep the
 * others from being asked; with `force` its error is thrown at the end.
 */
export async function checkStoreUpdates(force = false): Promise<void> {
  const stores: StoreKind[] = ["epic", "gog", "amazon"];
  const results = await Promise.allSettled(stores.map((store) => invoke<boolean>("check_store_updates", { store, force })));
  if (results.some((result) => result.status === "fulfilled" && result.value)) await refreshStoreGames();
  const failed = results.find((result) => result.status === "rejected");
  if (force && failed) throw failed.reason;
}

const HOUR = 60 * 60 * 1000;

/** Fetches the game lists of the connected stores that weren't for a while, for games bought meanwhile. */
export async function syncDueStoreLibraries(): Promise<void> {
  const stores: StoreKind[] = ["epic", "gog", "amazon"];
  const results = await Promise.allSettled(stores.map((store) => invoke<boolean>("sync_due_store_library", { store })));
  if (results.some((result) => result.status === "fulfilled" && result.value)) {
    await Promise.all([refreshStoreGames(), refreshStoreAccounts()]);
  }
}

/** Asks now and every hour: Laufzeit runs on in the tray for days. The backend asks a store once in 20 hours at most. */
export function watchStoreUpdates(): () => void {
  const look = () => {
    checkStoreUpdates().catch(() => {});
    syncDueStoreLibraries().catch(() => {});
  };
  look();
  const timer = setInterval(look, HOUR);
  return () => clearInterval(timer);
}

/** The library's game first, then the store's: between the two answers the game is never in neither. */
async function refreshInstalled(): Promise<void> {
  await Promise.allSettled([refreshGames().finally(() => refreshStoreGames()), refreshPrefixes(), refreshPartials()]);
}

function isCancelled(error: unknown): boolean {
  return typeof error === "object" && error !== null && (error as { code?: string }).code === "store_install_cancelled";
}

export async function cancelStoreInstall(store: StoreKind, appName: string): Promise<void> {
  const queued = waiting.findIndex((w) => w.key === storeGameKey(store, appName));
  if (queued >= 0) unqueue(queued, false);
  else await invoke("cancel_store_install", { store, appName });
}

export async function refreshPartials(): Promise<void> {
  storePartials.set(await invoke<StorePartialInstall[]>("list_partial_installs"));
}

/** Deletes what an unfinished install downloaded. */
export async function deletePartialInstall(partial: StorePartialInstall): Promise<void> {
  await invoke("delete_partial_install", { store: partial.store, appName: partial.app_name });
  setError(storeGameKey(partial.store, partial.app_name), null);
  await refreshPartials();
}

export async function freeDiskSpace(path: string): Promise<number | null> {
  return await invoke<number | null>("free_disk_space", { path });
}

/** Deletes a store game's files (unless they're to stay) and removes it from the library. */
export async function uninstallStoreGame(id: string, keepFiles = false): Promise<void> {
  await invoke("uninstall_store_game", { id, keepFiles });
  // The other way round than after an install, for the same reason.
  await Promise.allSettled([refreshStoreGames().finally(() => refreshGames())]);
}

let eventsStarted = false;

/**
 * Follows the progress of installs, including ones that started before
 * the window (re)loaded. Call once, client-side (from onMount).
 */
export function initStoreEvents(): Promise<UnlistenFn[]> | null {
  if (eventsStarted) return null;
  eventsStarted = true;
  const listener = listen<StoreInstallProgressPayload>("store-install-progress", (event) => {
    const { store, app_name, percent } = event.payload;
    // The final event can arrive after the install already resolved.
    storeInstalls.update((installs) => {
      const key = storeGameKey(store, app_name);
      return key in installs ? { ...installs, [key]: percent } : installs;
    });
  });
  // For installs this window didn't start (it reloaded meanwhile): their
  // end is only known from this.
  const finished = listen<StoreInstallFinishedPayload>("store-install-finished", (event) => {
    const { store, app_name } = event.payload;
    setProgress(storeGameKey(store, app_name), null);
    startNext(store);
    refreshInstalled();
  });
  Promise.all([listener, finished])
    .then(() => invoke<StoreInstallProgressPayload[]>("list_store_installs"))
    .then((running) => {
      for (const { store, app_name, percent } of running) {
        setProgress(storeGameKey(store, app_name), percent);
      }
    })
    .catch(() => {});
  return Promise.all([listener, finished]);
}
