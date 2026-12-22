import { expect, test } from "vitest";
import { closesPicker, hasLayer, openLayer } from "#lib/layers.ts";

// What a key press comes from: something in a select whose list is open or not, or no select at all.
function target(select: { open: boolean } | null): EventTarget {
  const found = select && { matches: (selector: string) => selector === ":open" && select.open };
  return { closest: () => found } as unknown as EventTarget;
}

test("Escape in a dropdown's open list is the list's, not the dialog's", () => {
  expect(closesPicker({ key: "Escape", target: target({ open: true }) })).toBe(true);
});

test("Escape anywhere else, or another key, is the dialog's", () => {
  expect(closesPicker({ key: "Escape", target: target({ open: false }) })).toBe(false);
  expect(closesPicker({ key: "Escape", target: target(null) })).toBe(false);
  expect(closesPicker({ key: "Escape", target: null })).toBe(false);
  expect(closesPicker({ key: "Tab", target: target({ open: true }) })).toBe(false);
});

test("tells whether a dialog is open over the page", () => {
  expect(hasLayer()).toBe(false);
  const outer = openLayer();
  const inner = openLayer();
  outer.close();
  expect(hasLayer()).toBe(true);
  inner.close();
  expect(hasLayer()).toBe(false);
});
