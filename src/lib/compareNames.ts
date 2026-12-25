import { getLocale, type Locale } from "#lib/i18n/index.svelte.ts";

const collators = new Map<Locale, Intl.Collator>();

/** Orders names as people do: by the language's alphabet, their numbers as numbers (7 before 10). */
export function compareNames(a: string, b: string): number {
  const locale = getLocale();
  // Kept: making one takes longer than sorting a library with it.
  const collator = collators.get(locale) ?? new Intl.Collator(locale, { numeric: true });
  collators.set(locale, collator);
  return collator.compare(a, b);
}
