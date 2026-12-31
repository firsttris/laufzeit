import type { Footer } from "@speicherstadt/docs";
import { REPO } from "./site.ts";

export const footer: Footer = {
  claim: {
    en: "The game launcher for Wine and Proton.",
    de: "Der Spiele-Launcher für Wine und Proton.",
  },
  columns: [
    {
      title: { en: "Project", de: "Projekt" },
      links: [
        { label: { en: "Source code on GitHub", de: "Quellcode auf GitHub" }, href: REPO },
        { label: { en: "Download the latest release", de: "Neueste Version herunterladen" }, href: `${REPO}/releases/latest` },
      ],
    },
  ],
  legal: {
    text: { en: "License GPL-3.0", de: "Lizenz GPL-3.0" },
    links: [],
    note: {
      en: "Laufzeit is not affiliated with Valve, Steam, WineHQ, CodeWeavers or SteamGridDB.",
      de: "Laufzeit steht in keiner Verbindung zu Valve, Steam, WineHQ, CodeWeavers oder SteamGridDB.",
    },
  },
};
