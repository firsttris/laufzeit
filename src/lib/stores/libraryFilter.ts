import { type Writable, writable } from "svelte/store";
import type { Collection, Source } from "#lib/libraryView.ts";
import { isOneOf, loadSetting, saveSetting } from "#lib/persisted.ts";
import { TEST_STATUSES } from "#lib/stores/libraryMeta.ts";

// What narrows the library down. Kept here rather than in GameList, which is
// gone while another page is shown.

const isSource = isOneOf<Source>("all", "local", "epic", "gog", "amazon");
const isCollection = (value: unknown): value is Collection =>
  isOneOf("all", "installed", "favorites", "hidden")(value) ||
  (typeof value === "string" && (value.startsWith("category:") || TEST_STATUSES.some((status) => value === `tested:${status}`)));

function kept<T>(key: string, fallback: T, valid: (value: unknown) => value is T): Writable<T> {
  const store = writable(loadSetting(key, fallback, valid));
  store.subscribe((value) => saveSetting(key, value));
  return store;
}

/** The search; until the window closes. */
export const libraryQuery = writable("");

/** Where games come from: added by hand ("local") or from a store. */
export const librarySource = kept<Source>("library-source", "all", isSource);

export const libraryCollection = kept<Collection>("library-collection", "all", isCollection);

/** So that nothing hides the games that were just added. */
export function showAllGames(): void {
  libraryQuery.set("");
  librarySource.set("all");
  libraryCollection.set("all");
}
