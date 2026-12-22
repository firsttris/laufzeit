// Laufzeit by gamepad: the D-pad or the left stick moves the focus, A
// presses, B goes back, the shoulder buttons switch between the pages.
// Only while the window has the focus, so it leaves a running game alone.

import { focusables } from "#lib/layers.ts";
import { moveFocus, type Direction } from "#lib/spatial.ts";

export type PadAction = Direction | "press" | "back" | "previous" | "next";

// The Gamepad API's standard layout.
const BUTTONS: Record<number, PadAction> = {
  0: "press",
  1: "back",
  4: "previous",
  5: "next",
  12: "up",
  13: "down",
  14: "left",
  15: "right",
};
const DEADZONE = 0.6;
/** How long a direction is held until it repeats, and how fast then. */
const REPEAT_AFTER = 420;
const REPEAT_EVERY = 120;

type Pad = Pick<Gamepad, "axes"> & { buttons: readonly { pressed: boolean }[] };

export function pressedActions(pad: Pad): Set<PadAction> {
  const actions = new Set<PadAction>();
  for (const [index, action] of Object.entries(BUTTONS)) {
    if (pad.buttons[Number(index)]?.pressed) actions.add(action);
  }
  const [x = 0, y = 0] = pad.axes;
  // Only the way it's pushed more, so a slanted push doesn't zigzag.
  if (Math.max(Math.abs(x), Math.abs(y)) > DEADZONE) {
    if (Math.abs(x) > Math.abs(y)) actions.add(x > 0 ? "right" : "left");
    else actions.add(y > 0 ? "down" : "up");
  }
  return actions;
}

/** Turns what's held into what happens now: once at the press, then again while a direction is held. */
export class PadRepeater {
  #due = new Map<PadAction, number>();

  step(held: Set<PadAction>, now: number): PadAction[] {
    const fired: PadAction[] = [];
    for (const action of held) {
      const due = this.#due.get(action);
      if (due === undefined) {
        fired.push(action);
        const repeats = ["up", "down", "left", "right"].includes(action);
        this.#due.set(action, repeats ? now + REPEAT_AFTER : Number.POSITIVE_INFINITY);
      } else if (now >= due) {
        fired.push(action);
        this.#due.set(action, now + REPEAT_EVERY);
      }
    }
    for (const action of this.#due.keys()) {
      if (!held.has(action)) this.#due.delete(action);
    }
    return fired;
  }

  /** Counts what's held as pressed already, e.g. since before the window got the focus. */
  ignore(held: Set<PadAction>) {
    this.#due = new Map([...held].map((action) => [action, Number.POSITIVE_INFINITY]));
  }
}

/** What the focus may move to: the open menu's, or the top dialog's, or the page's. */
function reachable(): HTMLElement[] {
  const layer = document.querySelector<HTMLElement>(".menu[role='menu']") ?? [...document.querySelectorAll<HTMLElement>("[role='dialog']")].at(-1);
  // A card is one stop, its cover; its other buttons are on the game's page.
  return focusables(layer ?? document.body).filter((el) => el.matches(".cover-hit") || !el.closest(".card"));
}

function move(direction: Direction) {
  const active = document.activeElement as HTMLElement | null;
  const targets = reachable();
  // Nothing has the focus yet, or only a whole page or dialog that just
  // opened: start at what's most likely wanted there.
  if (!active || !targets.includes(active)) {
    const inside = targets.filter((el) => !el.closest("nav"));
    const start = [".cover-hit", ".main", ".primary"].map((kind) => inside.find((el) => el.matches(kind))).find(Boolean) ?? inside[0] ?? targets[0];
    start?.focus();
    return;
  }
  const sideways = direction === "left" || direction === "right";
  // Sliders and dropdowns take left and right for themselves.
  if (sideways && active instanceof HTMLInputElement && active.type === "range") {
    if (direction === "right") active.stepUp();
    else active.stepDown();
    active.dispatchEvent(new Event("input", { bubbles: true }));
    active.dispatchEvent(new Event("change", { bubbles: true }));
    return;
  }
  if (sideways && active instanceof HTMLSelectElement) {
    const step = direction === "right" ? 1 : -1;
    let index = active.selectedIndex + step;
    while (active.options[index]?.disabled) index += step;
    if (active.options[index]) {
      active.selectedIndex = index;
      active.dispatchEvent(new Event("input", { bubbles: true }));
      active.dispatchEvent(new Event("change", { bubbles: true }));
    }
    return;
  }
  moveFocus(active, targets, direction);
}

function perform(action: PadAction, onPage: (step: 1 | -1) => void) {
  // Shows the focus even where the mouse put it (see app.css).
  document.documentElement.dataset.gamepad = "";
  switch (action) {
    case "press":
      (document.activeElement as HTMLElement | null)?.click();
      return;
    case "back":
      // As the Escape key: every dialog, menu and page knows that one.
      (document.activeElement ?? document.body).dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
      return;
    case "previous":
    case "next":
      if (!document.querySelector("[role='dialog']")) onPage(action === "next" ? 1 : -1);
      return;
    default:
      move(action);
  }
}

/** Follows the gamepads until the returned function is called. */
export function followGamepads(onPage: (step: 1 | -1) => void): () => void {
  const repeater = new PadRepeater();
  let frame = 0;

  function poll(now: number) {
    const pads = navigator.getGamepads().filter((pad) => pad !== null);
    if (pads.length === 0) {
      frame = 0;
      return;
    }
    frame = requestAnimationFrame(poll);
    const held = new Set(pads.flatMap((pad) => [...pressedActions(pad)]));
    if (document.hasFocus()) for (const action of repeater.step(held, now)) perform(action, onPage);
    else repeater.ignore(held);
  }

  const start = () => {
    if (!frame) frame = requestAnimationFrame(poll);
  };
  const mouseOrKeys = (event: Event) => {
    if (event.isTrusted) delete document.documentElement.dataset.gamepad;
  };
  start();
  window.addEventListener("gamepadconnected", start);
  window.addEventListener("pointerdown", mouseOrKeys);
  window.addEventListener("keydown", mouseOrKeys);
  return () => {
    cancelAnimationFrame(frame);
    window.removeEventListener("gamepadconnected", start);
    window.removeEventListener("pointerdown", mouseOrKeys);
    window.removeEventListener("keydown", mouseOrKeys);
  };
}
