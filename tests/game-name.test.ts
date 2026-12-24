import { expect, test } from "vitest";
import { looksLikeSetup, nameFromSetup, prettifyExeName } from "#lib/gameName.ts";

test("setup programs and discs are told from games by their name", () => {
  for (const path of ["/d/setup.exe", "/d/Setup_Witcher_1.0.exe", "/d/Quake-Installer.exe", "/d/game.msi", "/d/DISC1.ISO", "C:\\d\\install.exe"]) {
    expect(looksLikeSetup(path), path).toBe(true);
  }
  for (const path of ["/setup/witcher3.exe", "/d/Setupper.exe", "/d/reinstalled.exe", ""]) expect(looksLikeSetup(path), path).toBe(false);
});

test("a prefix is named after the game its setup installs", () => {
  expect(nameFromSetup("/d/setup_the_witcher_3_(1.32).exe")).toBe("the witcher 3");
  expect(nameFromSetup("/d/Quake/setup.exe")).toBe("Quake");
  expect(nameFromSetup("setup.exe")).toBe("");
});

test("a number after a word stands on its own", () => {
  expect(prettifyExeName("BaldursGate3.exe")).toBe("Baldurs Gate 3");
  expect(prettifyExeName("F1_x64.exe")).toBe("F1 x64");
});
