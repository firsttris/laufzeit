/** What several files of the website need: address, repository, languages, descriptions, data for search engines. */

export const SITE = "https://firsttris.github.io/laufzeit";
export const REPO = "https://github.com/firsttris/laufzeit";
export const DESCRIPTION =
  "A native game launcher for Linux: your Windows games on Wine and Proton, next to those from Epic, GOG and Amazon, in one library. Prefix manager with Proton-GE downloads, umu-launcher, MangoHud, Gamescope and Steam integration.";
const DESCRIPTION_DE =
  "Ein nativer Spiele-Launcher für Linux: deine Windows-Spiele mit Wine und Proton, neben denen von Epic, GOG und Amazon, in einer Bibliothek. Prefix-Verwaltung mit Proton-GE-Downloads, umu-launcher, MangoHud, Gamescope und Steam-Anbindung.";
export const LANGUAGES = { en: "English", de: "Deutsch" };

const TEXTS = {
  en: {
    home: `${SITE}/`,
    description: DESCRIPTION,
    install: `${SITE}/getting-started.html`,
    help: `${SITE}/user-guide.html`,
    features: [
      "Windows games on Linux with Wine and Proton",
      "Prefix manager with winetricks",
      "Proton-GE, Proton-CachyOS and Wine downloads",
      "Epic Games, GOG and Amazon Games",
      "MangoHud, Gamescope, GameMode and vkBasalt per game",
      "SteamGridDB artwork and Steam shortcuts",
      "Big Picture for controllers",
      "Command line for scripts and AI agents",
    ],
  },
  de: {
    home: `${SITE}/de/`,
    description: DESCRIPTION_DE,
    install: `${SITE}/getting-started.html`,
    help: `${SITE}/user-guide.html`,
    features: [
      "Windows-Spiele unter Linux mit Wine und Proton",
      "Prefix-Verwaltung mit winetricks",
      "Downloads von Proton-GE, Proton-CachyOS und Wine",
      "Epic Games, GOG und Amazon Games",
      "MangoHud, Gamescope, GameMode und vkBasalt je Spiel",
      "Cover von SteamGridDB und Verknüpfungen in Steam",
      "Big Picture für Controller",
      "Kommandozeile für Skripte und KI-Agenten",
    ],
  },
};

const graph = (lang: keyof typeof TEXTS) => {
  const { home, description, install, help, features } = TEXTS[lang];
  return {
    "@context": "https://schema.org",
    "@graph": [
      { "@type": "WebSite", "@id": `${home}#website`, name: "Laufzeit", url: home, inLanguage: lang, description },
      {
        "@type": "SoftwareApplication",
        "@id": `${home}#software`,
        name: "Laufzeit",
        url: home,
        description,
        applicationCategory: "GameApplication",
        operatingSystem: "Linux",
        inLanguage: ["en", "de"],
        isAccessibleForFree: true,
        license: "https://www.gnu.org/licenses/gpl-3.0.html",
        image: `${SITE}/social-preview.png`,
        screenshot: `${SITE}/screenshot-library.png`,
        downloadUrl: `${REPO}/releases/latest`,
        installUrl: install,
        softwareHelp: help,
        offers: { "@type": "Offer", price: "0", priceCurrency: "EUR" },
        featureList: features,
        sameAs: [REPO],
      },
    ],
  };
};

/** Search engines read the start page as a website about a free game application (schema.org) */
export const structuredData = { en: graph("en"), de: graph("de") };
