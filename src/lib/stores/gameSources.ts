import { invoke } from "@tauri-apps/api/core";
import { writable } from "svelte/store";
import type { GameSourcesConfig } from "#lib/types.ts";

export const gameSourcesConfig = writable<GameSourcesConfig | null>(null);

export async function refreshGameSourcesConfig(): Promise<void> {
  gameSourcesConfig.set(await invoke<GameSourcesConfig>("get_game_sources_config"));
}

export async function saveGameSourcesConfig(config: GameSourcesConfig): Promise<void> {
  gameSourcesConfig.set(await invoke<GameSourcesConfig>("save_game_sources_config", { config }));
}
