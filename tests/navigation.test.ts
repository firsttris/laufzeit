import { describe, expect, it } from "vitest";
import { isSettingsView, neighborView } from "#lib/navigation.ts";

describe("the gamepad's way through the pages", () => {
  it("steps along the sidebar", () => {
    expect(neighborView("library", 1, "stores")).toBe("downloads");
    expect(neighborView("performance", 1, "stores")).toBe("graphics");
  });

  it("enters the settings where they were left", () => {
    expect(neighborView("runners", 1, "stores")).toBe("stores");
    expect(neighborView("library", -1, "graphics")).toBe("graphics");
  });

  it("leaves them at either end", () => {
    expect(neighborView("backup", 1, "backup")).toBe("library");
    expect(neighborView("performance", -1, "performance")).toBe("runners");
  });
});

it("tells settings from the other pages", () => {
  expect(isSettingsView("backup")).toBe(true);
  expect(isSettingsView("runners")).toBe(false);
});
