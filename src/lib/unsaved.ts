import { onMount } from "svelte";

// Forms with changes that aren't saved yet: leaving the page or closing the
// dialog asks first (see `leave` in +page.svelte).

interface Form {
  isChanged: () => boolean;
  /** What would be lost, if it's not changes to a form. */
  message?: () => string;
}

const forms = new Set<Form>();

/** Registers the calling component's form; `isChanged` is asked on leaving. */
export function guardUnsaved(isChanged: () => boolean, message?: () => string): void {
  onMount(() => {
    const form = { isChanged, message };
    forms.add(form);
    return () => forms.delete(form);
  });
}

export function hasUnsaved(): boolean {
  return [...forms].some((form) => form.isChanged());
}

/** What the form about to be left says would be lost; null for what every form says. */
export function unsavedMessage(): string | null {
  return [...forms].find((form) => form.message && form.isChanged())?.message?.() ?? null;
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
