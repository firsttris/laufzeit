import { describe, expect, it } from "vitest";
import { PadRepeater, pressedActions, type PadAction } from "#lib/gamepad.ts";
import { nearestBox, type Box } from "#lib/spatial.ts";

const box = (column: number, row: number, width = 100, height = 150): Box => {
  const left = column * 120;
  const top = row * 170;
  return { left, right: left + width, top, bottom: top + height };
};

describe("moving by direction", () => {
  // Three columns, the last row short.
  const grid = [box(0, 0), box(1, 0), box(2, 0), box(0, 1), box(1, 1)];
  const go = (from: number, direction: "up" | "down" | "left" | "right") => nearestBox(grid[from]!, grid, direction);

  it("goes to the neighbour", () => {
    expect(go(0, "right")).toBe(1);
    expect(go(1, "down")).toBe(4);
    expect(go(4, "left")).toBe(3);
    expect(go(3, "up")).toBe(0);
  });

  it("stops at the edges", () => {
    expect(go(0, "left")).toBe(-1);
    expect(go(0, "up")).toBe(-1);
    expect(go(3, "down")).toBe(-1);
  });

  it("goes to the nearest one of a shorter row", () => {
    expect(go(2, "down")).toBe(4);
  });
});

describe("a gamepad", () => {
  const pad = (pressed: number[], axes: number[] = [0, 0]) => ({
    axes,
    buttons: Array.from({ length: 17 }, (_, i) => ({ pressed: pressed.includes(i) })),
  });

  it("moves with the D-pad or the stick, one way at a time", () => {
    expect([...pressedActions(pad([12]))]).toEqual(["up"]);
    expect([...pressedActions(pad([], [0.9, 0.7]))]).toEqual(["right"]);
    expect([...pressedActions(pad([], [0.2, -0.3]))]).toEqual([]);
    expect([...pressedActions(pad([0]))]).toEqual(["press"]);
  });

  it("repeats a held direction, but no button", () => {
    const repeater = new PadRepeater();
    const held = new Set<PadAction>(["down", "press"]);
    expect(repeater.step(held, 0)).toEqual(["down", "press"]);
    expect(repeater.step(held, 100)).toEqual([]);
    expect(repeater.step(held, 450)).toEqual(["down"]);
    expect(repeater.step(held, 500)).toEqual([]);
    expect(repeater.step(held, 600)).toEqual(["down"]);
    expect(repeater.step(new Set(), 610)).toEqual([]);
    expect(repeater.step(held, 620)).toEqual(["down", "press"]);
  });

  it("doesn't act on what was held before the window got the focus", () => {
    const repeater = new PadRepeater();
    repeater.ignore(new Set<PadAction>(["press"]));
    expect(repeater.step(new Set<PadAction>(["press"]), 10)).toEqual([]);
    repeater.step(new Set(), 20);
    expect(repeater.step(new Set<PadAction>(["press"]), 30)).toEqual(["press"]);
  });
});
