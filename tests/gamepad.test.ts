import { afterEach, describe, expect, it, vi } from "vitest";
import { followGamepads, PadRepeater, pressedActions, type PadAction } from "#lib/gamepad.ts";
import { moveFocus, nearestBox, type Box, type Direction } from "#lib/spatial.ts";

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

describe("moving up and down a page", () => {
  // The sidebar's entries, a game's page with its two columns, and what's focused.
  let focused = "";
  const element = (name: string, areas: string[], left: number, top: number, width = 120) => ({
    name,
    closest: (selector: string) => areas.find((area) => selector.includes(area)) ?? null,
    getBoundingClientRect: () => ({ left, right: left + width, top, bottom: top + 40 }),
    focus: () => (focused = name),
    scrollIntoView: () => {},
  });
  const nav = element("nav", ["nav"], 10, 560);
  const navBelow = element("nav below", ["nav"], 10, 620);
  const play = element("play", ["main"], 270, 300);
  const thumb = element("thumb", ["[data-column]", "main"], 270, 500);
  const lastThumb = element("last thumb", ["[data-column]", "main"], 1050, 500);
  const more = element("more", ["[data-column]", "main"], 270, 1500);
  const link = {
    ...element("link", [], 1220, 600),
    closest: (selector: string) => (selector.includes("[data-column]") ? "side" : selector.includes("main") ? "main" : null),
  };
  const all = [nav, navBelow, play, thumb, lastThumb, more, link];
  const go = (from: object, direction: Direction) => {
    focused = "";
    const moved = moveFocus(from as Element, all as unknown as HTMLElement[], direction);
    expect(moved).toBe(focused !== "");
    return focused;
  };

  it("stays in its column, however far the next one is", () => {
    expect(go(thumb, "down")).toBe("more");
    expect(go(lastThumb, "down")).toBe("more");
    expect(go(nav, "down")).toBe("nav below");
  });

  it("leaves the column at its end, but not for the sidebar", () => {
    expect(go(link, "up")).toBe("last thumb");
    expect(go(thumb, "up")).toBe("play");
    expect(go(more, "down")).toBe("");
    expect(go(navBelow, "down")).toBe("");
  });

  it("goes sideways to the other column and the sidebar", () => {
    expect(go(lastThumb, "right")).toBe("link");
    expect(go(thumb, "left")).toBe("nav");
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

describe("coming back to the window", () => {
  afterEach(() => vi.unstubAllGlobals());

  // The browser stops animation frames while the window is hidden, so the
  // button went down without being seen.
  it("doesn't take a button held since then for a press", () => {
    const listeners = new Map<string, () => void>();
    const buttons = Array.from({ length: 17 }, () => ({ pressed: false }));
    let frame: ((now: number) => void) | null = null;
    const pages: number[] = [];
    vi.stubGlobal("navigator", { getGamepads: () => [{ axes: [0, 0], buttons }] });
    vi.stubGlobal("window", { addEventListener: (name: string, fn: () => void) => listeners.set(name, fn), removeEventListener: () => {} });
    vi.stubGlobal("document", { hasFocus: () => true, querySelector: () => null, documentElement: { dataset: {} } });
    vi.stubGlobal("requestAnimationFrame", (fn: (now: number) => void) => {
      frame = fn;
      return 1;
    });
    vi.stubGlobal("cancelAnimationFrame", () => {});
    const stop = followGamepads((step) => pages.push(step));

    frame!(0);
    listeners.get("blur")?.();
    buttons[5]!.pressed = true;
    frame!(5000);
    frame!(5016);
    expect(pages).toEqual([]);
    buttons[5]!.pressed = false;
    frame!(5032);
    buttons[5]!.pressed = true;
    frame!(5048);
    expect(pages).toEqual([1]);
    stop();
  });
});

describe("pressing", () => {
  afterEach(() => vi.unstubAllGlobals());

  // A click from a script does nothing to the browser's own controls.
  it("plays and pauses a clip with controls", () => {
    class Clip {
      controls = true;
      paused = true;
      click = () => {};
      play = async () => {
        this.paused = false;
      };
      pause = () => {
        this.paused = true;
      };
    }
    const clip = new Clip();
    const buttons = Array.from({ length: 17 }, () => ({ pressed: false }));
    const frames: ((now: number) => void)[] = [];
    vi.stubGlobal("HTMLVideoElement", Clip);
    vi.stubGlobal("navigator", { getGamepads: () => [{ axes: [0, 0], buttons }] });
    vi.stubGlobal("window", { addEventListener: () => {}, removeEventListener: () => {} });
    vi.stubGlobal("document", { hasFocus: () => true, activeElement: clip, documentElement: { dataset: {} } });
    vi.stubGlobal("requestAnimationFrame", (fn: (now: number) => void) => frames.push(fn));
    vi.stubGlobal("cancelAnimationFrame", () => {});
    const stop = followGamepads(() => {});
    const states = [true, false, true].map((pressed, i) => {
      buttons[0]!.pressed = pressed;
      frames.at(-1)!(i * 16);
      return clip.paused;
    });
    expect(states).toEqual([false, false, true]);
    stop();
  });
});
