import { invoke } from "@tauri-apps/api/core";
import type { Game, ImportableGame } from "#lib/types.ts";
import { refreshGames } from "./games.ts";
import { refreshLibraryMeta } from "./libraryMeta.ts";
import { refreshPrefixes } from "./prefixes.ts";

/** The games Heroic and Lutris have installed. */
export async function listImportableGames(): Promise<ImportableGame[]> {
  return await invoke<ImportableGame[]>("list_importable_games");
}

/** Takes these games over, with their prefixes and play times. */
export async function importGames(keys: string[]): Promise<Game[]> {
  try {
    return await invoke<Game[]>("import_games", { keys });
  } finally {
    // One that fails leaves those before it added.
    await Promise.all([refreshGames(), refreshLibraryMeta(), refreshPrefixes()]);
  }
}
