import { describe, expect, it } from "vitest";
import { languageName, pickLanguage } from "#lib/storeContent.ts";

describe("a store game's language", () => {
  it("is the window's, else English, else any", () => {
    expect(pickLanguage(["de-DE", "en-US"], "de")).toBe("de-DE");
    expect(pickLanguage(["en-US", "fr-FR"], "de")).toBe("en-US");
    expect(pickLanguage(["pl-PL"], "de")).toBe("pl-PL");
    expect(pickLanguage([], "de")).toBe("");
  });

  it("is GOG's own English where a game has the British one too", () => {
    expect(pickLanguage(["de-DE", "en-GB", "en-US"], "en")).toBe("en-US");
    expect(pickLanguage(["en-GB", "en-US"], "de")).toBe("en-US");
    expect(pickLanguage(["en-GB", "fr-FR"], "de")).toBe("en-GB");
  });

  it("is shown by name", () => {
    expect(languageName("de-DE", "de")).toMatch(/^Deutsch/);
    expect(languageName("not a code", "en")).toBe("not a code");
  });
});
