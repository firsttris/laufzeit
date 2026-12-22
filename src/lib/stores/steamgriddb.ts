import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { writable } from "svelte/store";
import type { ArtworkKind, Game, SteamGridDbConfig, SteamGridDbGameMatch, SteamGridDbGrid } from "#lib/types.ts";
import { refreshGames } from "#lib/stores/games.ts";

export const steamGridDbConfig = writable<SteamGridDbConfig | null>(null);

export async function refreshSteamGridDbConfig(): Promise<void> {
  steamGridDbConfig.set(await invoke<SteamGridDbConfig>("get_steamgriddb_config"));
}

export async function saveSteamGridDbConfig(config: SteamGridDbConfig): Promise<void> {
  const saved = await invoke<SteamGridDbConfig>("save_steamgriddb_config", { config });
  steamGridDbConfig.set(saved);
}

export async function searchSteamGridDbGames(query: string): Promise<SteamGridDbGameMatch[]> {
  return await invoke<SteamGridDbGameMatch[]>("search_steamgriddb_games", { query });
}

export async function listSteamGridDbGrids(steamgriddbId: number): Promise<SteamGridDbGrid[]> {
  return await invoke<SteamGridDbGrid[]>("list_steamgriddb_grids", { steamgriddbId });
}

export async function listSteamGridDbIcons(steamgriddbId: number): Promise<SteamGridDbGrid[]> {
  return await invoke<SteamGridDbGrid[]>("list_steamgriddb_icons", { steamgriddbId });
}

export async function setGameCover(gameId: string, steamgriddbId: number, coverGridId: number, imageUrl: string): Promise<void> {
  await invoke("set_game_cover", { gameId, steamgriddbId, coverGridId, imageUrl });
  forgetCover(gameId);
  await refreshGames();
}

export async function removeGameCover(gameId: string): Promise<void> {
  await invoke("remove_game_cover", { gameId });
  forgetCover(gameId);
  await refreshGames();
}

/**
 * An asset-protocol URL for a cached artwork file, so the webview reads it
 * from disk instead of receiving it base64-encoded over IPC. `version`
 * changes with the chosen image and keeps the webview from showing a cached
 * older file under the same path; the asset protocol ignores the query.
 */
function artworkUrl(path: string | null, version: number | null): string | null {
  if (!path) return null;
  return version == null ? convertFileSrc(path) : `${convertFileSrc(path)}?v=${version}`;
}

/**
 * An asset-protocol URL for a game's exe icon, if it has one. Its file is
 * rewritten when the exe changes, so the exe path tells the versions apart.
 */
export function exeIconUrl(game: Game): string | null {
  return game.icon ? `${convertFileSrc(game.icon)}?v=${encodeURIComponent(game.exe_path)}` : null;
}

// Each cover is looked up once: going back to the library, or to another
// view of it, would otherwise ask for every game's again.
const covers = new Map<string, Promise<string | null>>();

function forgetCover(gameId: string) {
  for (const key of covers.keys()) if (key.startsWith(`${gameId}:`)) covers.delete(key);
}

export function getGameCover(gameId: string, version: number | null = null): Promise<string | null> {
  const key = `${gameId}:${version}`;
  let cover = covers.get(key);
  if (!cover) {
    cover = invoke<string | null>("get_game_cover", { gameId }).then((path) => artworkUrl(path, version));
    covers.set(key, cover);
    // One that isn't there yet may be next time.
    cover.then((src) => src ?? covers.delete(key)).catch(() => covers.delete(key));
  }
  return cover;
}

export async function setGameIcon(gameId: string, steamgriddbId: number, iconGridId: number, imageUrl: string): Promise<void> {
  await invoke("set_game_icon", { gameId, steamgriddbId, iconGridId, imageUrl });
  await refreshGames();
}

export async function removeGameIcon(gameId: string): Promise<void> {
  await invoke("remove_game_icon", { gameId });
  await refreshGames();
}

export async function getGameIcon(gameId: string, version: number | null = null): Promise<string | null> {
  return artworkUrl(await invoke<string | null>("get_game_icon", { gameId }), version);
}

export async function listSteamGridDbArtwork(steamgriddbId: number, kind: ArtworkKind): Promise<SteamGridDbGrid[]> {
  return await invoke<SteamGridDbGrid[]>("list_steamgriddb_artwork", { steamgriddbId, kind });
}

export async function setGameArtwork(gameId: string, kind: ArtworkKind, steamgriddbId: number, imageUrl: string): Promise<void> {
  await invoke("set_game_artwork", { gameId, kind, steamgriddbId, imageUrl });
  await refreshGames();
}

export async function removeGameArtwork(gameId: string, kind: ArtworkKind): Promise<void> {
  await invoke("remove_game_artwork", { gameId, kind });
  await refreshGames();
}
