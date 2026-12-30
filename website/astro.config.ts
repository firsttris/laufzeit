// docs/ as a website at https://firsttris.github.io/laufzeit/; most of it comes from @speicherstadt/docs
// (Speicherstadt/bausteine). .github/workflows/docs.yml checks and publishes it.
import { docsConfig } from "@speicherstadt/docs";
import { defineConfig } from "astro/config";
import { footer } from "./src/footer.ts";
import { nav } from "./src/nav.ts";
import { DESCRIPTION, LANGUAGES, REPO, SITE, structuredData } from "./src/site.ts";

export default defineConfig(
  docsConfig({
    site: SITE,
    title: "Laufzeit",
    description: DESCRIPTION,
    languages: LANGUAGES,
    // The ember of the app's icon; as text 5.7:1 on white, 9.3:1 on black
    accent: { light: "#b93e06", dark: "#ff8f45" },
    repo: REPO,
    nav,
    footer,
    // The same anchors as on GitHub, so links work in both places
    anchors: "unicode",
    files: ["*.png", "*.webp", "assets/favicon.png", "assets/icon.svg"],
    pictures: "screenshot-*.png",
    previewImage: "social-preview.png",
    structuredData,
    starlight: { logo: { src: "../docs/assets/icon.svg" }, customCss: ["./src/styles/start.css"] },
  }),
);
