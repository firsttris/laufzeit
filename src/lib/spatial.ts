// Moving the focus by direction, for the arrow keys in the library's grid
// and for a gamepad everywhere.

export type Direction = "up" | "down" | "left" | "right";

export type Box = Pick<DOMRect, "left" | "right" | "top" | "bottom">;

const gap = (from: number, to: number) => Math.max(0, to - from);

/**
 * The index of the box to go to from `from`, or -1 when there's none that
 * way: the nearest one, with boxes in line with it well ahead of others.
 */
export function nearestBox(from: Box, boxes: Box[], direction: Direction): number {
  const middle = (box: Box) => ({ x: (box.left + box.right) / 2, y: (box.top + box.bottom) / 2 });
  const start = middle(from);
  let best = -1;
  let bestScore = Number.POSITIVE_INFINITY;
  boxes.forEach((box, index) => {
    const { x, y } = middle(box);
    const vertical = direction === "up" || direction === "down";
    const sign = direction === "down" || direction === "right" ? 1 : -1;
    const ahead = sign * (vertical ? y - start.y : x - start.x);
    if (ahead < 1) return;
    const along = {
      down: gap(from.bottom, box.top),
      up: gap(box.bottom, from.top),
      right: gap(from.right, box.left),
      left: gap(box.right, from.left),
    }[direction];
    const aside = vertical ? gap(from.right, box.left) + gap(box.right, from.left) : gap(from.bottom, box.top) + gap(box.bottom, from.top);
    const off = Math.abs(vertical ? x - start.x : y - start.y);
    const score = along + 4 * aside + 0.2 * off + 0.05 * ahead;
    if (score < bestScore) {
      best = index;
      bestScore = score;
    }
  });
  return best;
}

/** Moves the focus from `from` to the nearest of `targets` that way; whether there was one. */
export function moveFocus(from: Element, targets: HTMLElement[], direction: Direction): boolean {
  const target = nextTarget(
    from,
    targets.filter((el) => el !== from),
    direction,
  );
  if (!target) return false;
  target.focus();
  target.scrollIntoView({ block: "nearest", inline: "nearest" });
  return true;
}

function nextTarget(from: Element, targets: HTMLElement[], direction: Direction): HTMLElement | undefined {
  const box = from.getBoundingClientRect();
  const nearest = (among: HTMLElement[]) =>
    among[
      nearestBox(
        box,
        among.map((el) => el.getBoundingClientRect()),
        direction,
      )
    ];
  if (direction === "left" || direction === "right") return nearest(targets);
  // Up and down stay beside a long text too, where another column or the
  // sidebar has something nearer: first in the column, then on the page.
  const within = (area: string) => {
    const own = from.closest(area);
    return own ? targets.filter((el) => el.closest(area) === own) : targets;
  };
  return (from.closest("[data-column]") && nearest(within("[data-column]"))) || nearest(within("main, nav"));
}

const ARROWS: Record<string, Direction> = { ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right" };

/** Arrow keys on one of a grid's covers go to the next cover that way. */
export function handleGridKey(event: KeyboardEvent, grid: HTMLElement): void {
  const direction = ARROWS[event.key];
  if (!direction || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
  const from = event.target as HTMLElement;
  if (!from.matches(".cover-hit")) return;
  if (moveFocus(from, [...grid.querySelectorAll<HTMLElement>(".cover-hit")], direction)) event.preventDefault();
}
