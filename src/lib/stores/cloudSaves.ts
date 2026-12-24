import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { writable } from "svelte/store";
import type { CloudKeep, CloudSync, CloudSyncPayload, Game } from "#lib/types.ts";
import { refreshGames } from "./games.ts";

// Cloud saves of Epic and GOG games (see `commands::stores::cloud`).

/** How a game's last sync went, by its id; nothing is kept over a restart. */
export interface CloudState {
  busy: boolean;
  result?: CloudSync;
  error?: unknown;
}

export const cloudStates = writable<Record<string, CloudState>>({});

const setState = (id: string, state: CloudState) => cloudStates.update((all) => ({ ...all, [id]: state }));

export const mayHaveCloudSaves = (game: Game) => game.store?.store === "epic" || game.store?.store === "gog";

const listener = { started: false };

/** Follows the syncs around launches. Call once, client-side. */
export function initCloudSaves(): void {
  if (listener.started) return;
  listener.started = true;
  listen<CloudSyncPayload>("cloud-saves-synced", ({ payload }) => {
    setState(payload.id, { busy: false, result: payload.result ?? undefined, error: payload.error ?? undefined });
  }).catch(() => {});
}

export function dismissCloudState(id: string): void {
  setState(id, { busy: false });
}

/** Syncs now; `keep` settles a conflict. What came of it is in `cloudStates`. */
export async function syncCloudSaves(id: string, keep: CloudKeep | null = null): Promise<void> {
  setState(id, { busy: true });
  try {
    setState(id, { busy: false, result: await invoke<CloudSync>("sync_cloud_saves", { id, keep }) });
  } catch (error) {
    setState(id, { busy: false, error });
  }
}

const errorCode = (error: unknown) => (typeof error === "object" && error !== null && "code" in error ? error.code : undefined);

/** Turns syncing on, unless the first sync finds that the game has no cloud saves. */
export async function enableCloudSaves(id: string): Promise<void> {
  setState(id, { busy: true });
  try {
    const result = await invoke<CloudSync>("sync_cloud_saves", { id, keep: null });
    setState(id, { busy: false, result });
  } catch (error) {
    // Its prefix comes with the first launch, which syncs then.
    if (errorCode(error) !== "prefix_not_set_up") {
      setState(id, { busy: false, error });
      if (errorCode(error) === "cloud_saves_unsupported") return;
    } else setState(id, { busy: false });
  }
  await setCloudSaves(id, true);
}

export async function setCloudSaves(id: string, on: boolean): Promise<void> {
  await invoke("set_cloud_saves", { id, on });
  await refreshGames();
}
