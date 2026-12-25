import { expect, it } from "vitest";
import { tabForKey } from "#lib/tabKeys.ts";

it("moves between tabs with the arrow keys, around the ends", () => {
  expect(tabForKey("ArrowRight", 0, 3)).toBe(1);
  expect(tabForKey("ArrowRight", 2, 3)).toBe(0);
  expect(tabForKey("ArrowLeft", 0, 3)).toBe(2);
  expect(tabForKey("Home", 2, 3)).toBe(0);
  expect(tabForKey("End", 0, 3)).toBe(2);
});

it("leaves every other key alone", () => {
  for (const key of ["Tab", "Enter", "ArrowDown", "a"]) expect(tabForKey(key, 0, 3)).toBeNull();
});
