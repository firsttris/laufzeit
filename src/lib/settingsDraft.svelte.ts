import { untrack } from "svelte";
import { mergeChanges } from "#lib/mergeChanges.ts";
import { sameSettings } from "#lib/unsaved.ts";

/**
 * What a settings page edits until it's saved. When the saved settings change
 * elsewhere (a restore from the command line), it takes them over and keeps
 * only what was edited: saving must not bring the old ones back. Create it
 * while the component initializes.
 */
export class SettingsDraft<T> {
  value = $state() as T;
  #saved: () => T;
  // The saved settings `value` started from.
  #from: T;

  constructor(saved: () => T) {
    this.#saved = saved;
    this.#from = untrack(saved);
    this.value = this.#from;

    $effect(() => {
      const now = saved();
      this.value = untrack(() => mergeChanges(now, this.#from, $state.snapshot(this.value) as T));
      this.#from = now;
    });
  }

  get changed(): boolean {
    return !sameSettings(this.value, this.#saved());
  }

  discard(): void {
    this.value = this.#saved();
  }
}
