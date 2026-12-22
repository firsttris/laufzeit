import { onMount } from "svelte";

// Forms with changes that aren't saved yet: leaving the page or closing the
// dialog asks first (see `leave` in +page.svelte).

const forms = new Set<() => boolean>();

/** Registers the calling component's form; `isChanged` is asked on leaving. */
export function guardUnsaved(isChanged: () => boolean): void {
  onMount(() => {
    forms.add(isChanged);
    return () => forms.delete(isChanged);
  });
}

export function hasUnsaved(): boolean {
  return [...forms].some((isChanged) => isChanged());
}

/** Whether two settings hold the same, whatever order their keys are in. */
export function sameSettings(a: unknown, b: unknown): boolean {
  return sorted(a) === sorted(b);
}

function sorted(value: unknown): string {
  return JSON.stringify(value, (_, v) =>
    v && typeof v === "object" && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => (a < b ? -1 : 1))) : v,
  );
}
