import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { sameSettings } from "#lib/unsaved.ts";

describe("sameSettings", () => {
  it("ignores the order of keys, at every level", () => {
    expect(sameSettings({ a: 1, b: { x: true, y: null } }, { b: { y: null, x: true }, a: 1 })).toBe(true);
  });

  it("sees a changed, added or reordered value", () => {
    expect(sameSettings({ a: 1 }, { a: 2 })).toBe(false);
    expect(sameSettings({ a: 1 }, { a: 1, b: false })).toBe(false);
    expect(sameSettings({ a: [1, 2] }, { a: [2, 1] })).toBe(false);
  });
});

describe("guardUnsaved", () => {
  it("covers every settings form with a save button", () => {
    const dir = "src/lib/components/";
    const unguarded = readdirSync(dir).filter((file) => {
      const source = readFileSync(dir + file, "utf8");
      return file.endsWith("Settings.svelte") && source.includes("function handleSave") && !source.includes("guardUnsaved(");
    });
    expect(unguarded).toEqual([]);
  });
});
