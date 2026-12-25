import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { refreshGames, refreshSteamGames } from "#lib/stores/games.ts";
import { refreshPrefixes } from "#lib/stores/prefixes.ts";
import { refreshGameSourcesConfig } from "#lib/stores/gameSources.ts";
import { refreshGitHubConfig } from "#lib/stores/github.ts";
import { refreshGraphicsConfig } from "#lib/stores/graphics.ts";
import { refreshMangoHudConfig } from "#lib/stores/mangohud.ts";
import { refreshPerformanceConfig } from "#lib/stores/performance.ts";
import { refreshProtonConfig } from "#lib/stores/proton.ts";
import { refreshSteamGridDbConfig } from "#lib/stores/steamgriddb.ts";
import { refreshLibraryMeta } from "#lib/stores/libraryMeta.ts";

// Listens for `config-changed`, fired when another Laufzeit process (the
// command line, mostly) changed the library while the window is open; the
// backend has already taken the new config over by then. Reloads what that
// can change: the games, the prefixes, which games are in Steam, the
// library's categories, favorites and play times, and the settings (restoring
// a backup), which a page still showing the old ones would save again.
export function listenForConfigChanges(): Promise<UnlistenFn> {
  return listen("config-changed", async () => {
    await Promise.allSettled([
      refreshGames(),
      refreshPrefixes(),
      refreshSteamGames(),
      refreshLibraryMeta(),
      refreshPerformanceConfig(),
      refreshGraphicsConfig(),
      refreshMangoHudConfig(),
      refreshProtonConfig(),
      refreshGameSourcesConfig(),
      refreshSteamGridDbConfig(),
      refreshGitHubConfig(),
    ]);
  });
}
