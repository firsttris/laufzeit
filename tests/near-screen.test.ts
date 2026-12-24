import { beforeEach, describe, expect, it, vi } from "vitest";

const observers: FakeObserver[] = [];
class FakeObserver {
  observed = new Set<unknown>();
  readonly callback: (entries: unknown[]) => void;
  readonly options: { root: unknown };
  constructor(callback: (entries: unknown[]) => void, options: { root: unknown }) {
    this.callback = callback;
    this.options = options;
    observers.push(this);
  }
  observe(element: unknown) {
    this.observed.add(element);
  }
  unobserve(element: unknown) {
    this.observed.delete(element);
  }
}
vi.stubGlobal("IntersectionObserver", FakeObserver);

const { watchNear } = await import("#lib/nearScreen.ts");

const area = {};
const element = () => ({ closest: () => area }) as unknown as Element;
const entry = (target: Element, isIntersecting: boolean, width = 100) => ({
  target,
  isIntersecting,
  boundingClientRect: { width, height: 270 },
});

beforeEach(() => vi.clearAllMocks());

describe("watching what's near the screen", () => {
  it("shares one observer and tells each element of its own", () => {
    const [a, b] = [element(), element()];
    const [onA, onB] = [vi.fn(), vi.fn()];
    watchNear(a, onA);
    const stop = watchNear(b, onB);
    expect(observers).toHaveLength(1);
    expect(observers[0].options.root).toBe(area);

    observers[0].callback([entry(a, true), entry(b, false)]);
    expect(onA).toHaveBeenCalledWith(true, 270);
    expect(onB).toHaveBeenCalledWith(false, 270);

    stop();
    expect(observers[0].observed.has(b)).toBe(false);
    observers[0].callback([entry(b, true)]);
    expect(onB).toHaveBeenCalledTimes(1);
  });

  it("takes a hidden page for nothing, so its games stay until it's back", () => {
    const a = element();
    const onA = vi.fn();
    watchNear(a, onA);
    observers[0].callback([entry(a, false, 0)]);
    expect(onA).not.toHaveBeenCalled();
  });
});
