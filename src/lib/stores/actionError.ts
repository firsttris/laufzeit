import { writable } from "svelte/store";

/** Why the last click on something without a place of its own for errors failed; shown as a toast. */
export const actionError = writable<unknown>(null);

/** Runs what a button does, and shows an error of it. */
export async function attempt(action: () => Promise<unknown>): Promise<void> {
  actionError.set(null);
  try {
    await action();
  } catch (e) {
    actionError.set(e);
  }
}
