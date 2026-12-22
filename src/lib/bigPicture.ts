import { invoke } from "@tauri-apps/api/core";
import { recentlyPlayed, sortEntries, type Entry } from "#lib/libraryView.ts";
import type { LibraryConfig } from "#lib/types.ts";

// The view for a controller, see BigPicture.svelte.

/** Whether Laufzeit runs in the Steam Deck's Game Mode or the like. */
export async function startsInBigPicture(): Promise<boolean> {
  return await invoke<boolean>("starts_in_big_picture");
}

export async function setFullscreen(fullscreen: boolean): Promise<void> {
  await invoke("set_fullscreen", { fullscreen });
}

export type ShelfId = "continue" | "favorites" | "all" | "available";

export interface Shelf {
  id: ShelfId;
  entries: Entry[];
}

/** The rows from the top, without empty ones and hidden games. */
export function shelvesOf(entries: Entry[], meta: LibraryConfig): Shelf[] {
  const shown = sortEntries(
    entries.filter(({ key }) => !meta.hidden.includes(key)),
    "name-asc",
    meta,
  );
  const shelves: Shelf[] = [
    { id: "continue", entries: recentlyPlayed(entries, meta, 12) },
    { id: "favorites", entries: shown.filter(({ key }) => meta.favorites.includes(key)) },
    { id: "all", entries: shown.filter(({ kind }) => kind === "game") },
    { id: "available", entries: shown.filter(({ kind }) => kind === "store") },
  ];
  return shelves.filter((shelf) => shelf.entries.length > 0);
}

/** Moves the focus to the first game of the next or previous row. */
export function jumpShelf(step: 1 | -1) {
  const shelves = [...document.querySelectorAll<HTMLElement>("[data-shelf]")];
  const current = shelves.findIndex((shelf) => shelf.contains(document.activeElement));
  const target = shelves[Math.min(shelves.length - 1, Math.max(0, current + step))];
  target?.querySelector<HTMLElement>(".cover-hit")?.focus();
}
