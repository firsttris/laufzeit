/**
 * Turns a raw .exe filename (as picked from disk, often
 * "SomeGameTitle.exe" with no spaces) into a human-readable guess at the
 * game's title — strips the extension and splits at word boundaries
 * (acronym/word and lowercase/uppercase transitions). Used both to seed the
 * "Name" field when adding a game and, since older/unfixed names may still
 * be sitting in an existing library, to seed the SteamGridDB search query
 * in ArtworkPicker.
 */
export function prettifyExeName(fileName: string): string {
  let name = fileName.replace(/\.exe$/i, "");
  name = name.replace(/[._-]+/g, " ");
  // Acronym followed by a new word, e.g. "DOOMThe" -> "DOOM The".
  name = name.replace(/([A-Z]+)([A-Z][a-z])/g, "$1 $2");
  // Plain camelCase/PascalCase boundary, e.g. "TheDark" -> "The Dark".
  name = name.replace(/([a-z0-9])([A-Z])/g, "$1 $2");
  // A number after a word, e.g. "Gate3" -> "Gate 3", but not in "x64" or "F1".
  name = name.replace(/([a-z]{3})(\d+)(?=\s|$)/g, "$1 $2");
  return name.replace(/\s+/g, " ").trim();
}

/** Whether the file is a setup program or a disc rather than a game, going by its name. */
export function looksLikeSetup(path: string): boolean {
  const fileName = path.split(/[/\\]/).pop() ?? "";
  return /\.(msi|iso)$/i.test(fileName) || /(^|[^a-z])(setup|install(er)?)([^a-z]|$)/i.test(fileName);
}

/** What to call a game's prefix before its installer said what it's called: "setup_witcher_3_(1.0).exe" is "witcher 3". */
export function nameFromSetup(path: string): string {
  const fileName = path.split(/[/\\]/).pop() ?? "";
  const name = fileName
    .replace(/\.[^.]+$/, "")
    .replace(/\(.*?\)|\[.*?\]/g, " ")
    .replace(/[._-]+/g, " ")
    .replace(/\b(setup|install(er)?)\b/gi, " ")
    .replace(/\s+/g, " ")
    .trim();
  if (name) return name;
  // "…/Quake/setup.exe": its folder says more.
  return path.split(/[/\\]/).at(-2) ?? "";
}
