import { invoke } from "@tauri-apps/api/core";
import type { Compatibility, GameInfo, LibraryConfig, SteamGame, StoreKind } from "#lib/types.ts";

/** A game's Steam app; `null` if it isn't on Steam, `undefined` if that's not known: it's then looked for by name. */
export type SteamApp = number | null | undefined;

/** Which one it is: what the user said, or else what its UMU id says. */
export function steamAppOf(meta: LibraryConfig, compat: Compatibility | undefined, key: string): SteamApp {
  return key in meta.steam_apps ? meta.steam_apps[key] : (compat?.steam_app_id ?? undefined);
}

/** The app whose store page this is. */
export function steamAppAt(url: string | null | undefined): number | null {
  const id = url?.match(/^https:\/\/store\.steampowered\.com\/app\/(\d+)/)?.[1];
  return id ? Number(id) : null;
}

/** Everything a studio made or published, as Steam lists it. */
export function steamStudioUrl(role: "developer" | "publisher", name: string): string {
  return `https://store.steampowered.com/search/?${new URLSearchParams({ [role]: name })}`;
}

/** The games Steam's users gave this tag; its name is in `locale`. */
export function steamTagUrl(tag: string, locale: string): string {
  return `https://store.steampowered.com/tags/${locale}/${encodeURIComponent(tag)}/`;
}

/** Good, mixed or bad, with Metacritic's own limits. */
export function scoreGrade(score: number): "good" | "mixed" | "bad" {
  if (score >= 75) return "good";
  return score >= 50 ? "mixed" : "bad";
}

/** The games on Steam of this name, or the one with this id or store page. */
export async function searchSteamGames(query: string, locale: string): Promise<SteamGame[]> {
  return await invoke<SteamGame[]>("search_steam_games", { query, locale });
}

/**
 * What a game is about, from Steam's store or else the store it was bought
 * from (cached by the backend), or `null` if neither tells.
 */
export async function getGameInfo(name: string, steamApp: SteamApp, store: StoreKind | null, appName: string | null, locale: string): Promise<GameInfo | null> {
  return await invoke<GameInfo | null>("get_game_info", {
    name,
    steamAppId: steamApp ?? null,
    onSteam: steamApp !== null,
    store,
    appName,
    locale,
  });
}
