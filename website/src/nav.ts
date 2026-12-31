import type { Nav } from "@speicherstadt/docs";

/**
 * The sidebar: file without .md, then its English and German name, also the title of a page without its own `title:`.
 * A new page in docs/ is added here.
 */
export const nav: Nav = [
  ["index", "Home", "Start"],
  ["overview", "Overview", "Übersicht"],
  {
    label: ["For players", "Für Spieler"],
    items: [
      ["getting-started", "Getting started", "Erste Schritte"],
      ["user-guide", "User guide", "Handbuch"],
      ["configuration", "Configuration & files", "Konfiguration & Dateien"],
      ["cli", "Command line & AI agents", "Kommandozeile & KI-Agenten"],
      ["troubleshooting", "Troubleshooting & FAQ", "Fehlerbehebung & FAQ"],
    ],
  },
  {
    label: ["For contributors", "Für Mitwirkende"],
    items: [
      ["development", "Development", "Entwicklung"],
      ["roadmap", "Ideas: upscaling", "Ideen: Upscaling"],
    ],
  },
];
