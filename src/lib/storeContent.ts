/** The language to propose for a game, of those it comes in: the window's, else English, else any. */
export function pickLanguage(languages: string[], locale: string): string {
  const inLanguage = (wanted: string) => languages.find((code) => code.split("-")[0] === wanted);
  // GOG's own English before the British one, as without a choice.
  const english = languages.includes("en-US") ? "en-US" : inLanguage("en");
  return (locale === "en" ? english : inLanguage(locale)) ?? english ?? languages[0] ?? "";
}

/** A language's name, e.g. `de-DE` → "Deutsch (Deutschland)"; the code where there's none. */
export function languageName(code: string, locale: string): string {
  try {
    return new Intl.DisplayNames([locale], { type: "language" }).of(code) ?? code;
  } catch {
    return code;
  }
}
