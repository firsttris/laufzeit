import { invoke } from "@tauri-apps/api/core";
import type { GameInfo, StoreKind } from "#lib/types.ts";

/**
 * What a game is about, from Steam's store or else the store it was bought
 * from (cached by the backend), or `null` if neither tells.
 */
export async function getGameInfo(
  name: string,
  steamAppId: number | null,
  store: StoreKind | null,
  appName: string | null,
  locale: string,
): Promise<GameInfo | null> {
  return await invoke<GameInfo | null>("get_game_info", { name, steamAppId, store, appName, locale });
}
