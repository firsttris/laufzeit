import { revealItemsInDir } from "@tauri-apps/plugin-opener";
import { createDesktopShortcut, createMenuShortcut } from "#lib/stores/games.ts";
import { storeGameKey } from "#lib/stores/gameStores.ts";
import { gameCoverUrl } from "#lib/stores/steamgriddb.ts";
import type { Game } from "#lib/types.ts";

export type ShortcutState = "idle" | "creating" | "done" | { error: unknown };

/**
 * What a library entry shows and does the same way in either view
 * (GameCard, GameListRow): its cover, creating its shortcuts, showing its
 * exe in the file manager, and asking before it's removed. Create it while the component initializes.
 */
export class GameItem {
  shortcutState = $state<ShortcutState>("idle");
  confirmingRemove = $state(false);
  // Why the file manager couldn't show the exe (moved, on a drive not
  // mounted), until the next try.
  revealError = $state<unknown>(null);
  #game: () => Game;
  #doneTimer: ReturnType<typeof setTimeout> | undefined;

  constructor(game: () => Game) {
    this.#game = game;

    $effect(() => () => clearTimeout(this.#doneTimer));
  }

  get game(): Game {
    return this.#game();
  }

  get coverSrc(): string | null {
    return gameCoverUrl(this.#game());
  }

  /** Its key among the stores' downloads, if it's from a store. */
  get storeKey(): string | null {
    const link = this.#game().store;
    return link ? storeGameKey(link.store, link.app_name) : null;
  }

  /** Installed from a store: removing it uninstalls its files. */
  get fromStore(): boolean {
    return this.#game().store != null;
  }

  /** Opens the game's folder in the file manager, its exe selected. */
  async showInFileManager(): Promise<void> {
    this.revealError = null;
    try {
      await revealItemsInDir(this.#game().exe_path);
    } catch (e) {
      this.revealError = e;
    }
  }

  async createShortcut(target: "desktop" | "menu"): Promise<void> {
    const id = this.#game().id;
    clearTimeout(this.#doneTimer);
    this.shortcutState = "creating";
    try {
      await (target === "desktop" ? createDesktopShortcut(id) : createMenuShortcut(id));
      this.shortcutState = "done";
      this.#doneTimer = setTimeout(() => (this.shortcutState = "idle"), 2000);
    } catch (e) {
      this.shortcutState = { error: e };
    }
  }
}
