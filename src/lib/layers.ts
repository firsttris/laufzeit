// The dialogs open on top of each other, so Escape and Tab only act on the
// topmost one: Escape in a dialog opened from another one closes that one,
// not the one under it as well.

const stack: symbol[] = [];

/** Registers an opened layer; call the returned function when it closes. */
export function openLayer(): { id: symbol; close: () => void } {
  const id = Symbol("layer");
  stack.push(id);
  return {
    id,
    close: () => {
      const index = stack.indexOf(id);
      if (index >= 0) stack.splice(index, 1);
    },
  };
}

export function isTopLayer(id: symbol): boolean {
  return stack[stack.length - 1] === id;
}

/** Whether a dialog is open over the page. */
export function hasLayer(): boolean {
  return stack.length > 0;
}

/**
 * Whether Escape is meant for a dropdown's open list, which only closes that
 * list: the page draws it (see `select` in app.css), so its keys reach the
 * page's own handlers too.
 */
export function closesPicker(event: { key: string; target: EventTarget | null }): boolean {
  if (event.key !== "Escape") return false;
  const select = (event.target as Partial<Element> | null)?.closest?.("select");
  return select?.matches(":open") ?? false;
}

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), summary, video[controls], [tabindex]:not([tabindex="-1"])';

export function focusables(container: HTMLElement): HTMLElement[] {
  return [...container.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
    // The second one leaves out what a closed <details> holds: it has a place, but takes no focus.
    (el) => el.getClientRects().length > 0 && el.checkVisibility(),
  );
}

/** Keeps Tab and Shift+Tab inside `container`, cycling at its ends. */
export function trapTab(event: KeyboardEvent, container: HTMLElement): void {
  if (event.key !== "Tab") return;
  const items = focusables(container);
  const first = items[0];
  const last = items[items.length - 1];
  const active = document.activeElement;
  if (!first) {
    event.preventDefault();
    container.focus();
  } else if (!container.contains(active)) {
    event.preventDefault();
    (event.shiftKey ? last : first).focus();
  } else if (event.shiftKey && (active === first || active === container)) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && active === last) {
    event.preventDefault();
    first.focus();
  }
}
