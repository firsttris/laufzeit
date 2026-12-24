// Tells elements when they come near the visible part of the page's scroll
// area, and when they're far from it again.

/** How far around the visible part counts as near: about two rows of covers. */
const MARGIN = "800px";

type Listener = (near: boolean, height: number) => void;

interface Watcher {
  observer: IntersectionObserver;
  listeners: Map<Element, Listener>;
}

// One observer for all elements of a scroll area: thousands of them would
// cost what they're meant to save.
const watchers = new WeakMap<Element | Document, Watcher>();

/** Whether an entry says anything: a hidden page's elements are nowhere, which isn't far away. */
export const isLaidOut = (entry: Pick<IntersectionObserverEntry, "isIntersecting" | "boundingClientRect">) =>
  entry.isIntersecting || entry.boundingClientRect.width > 0;

function watcherOf(area: Element | null): Watcher {
  const known = watchers.get(area ?? document);
  if (known) return known;
  const listeners = new Map<Element, Listener>();
  const observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries.filter(isLaidOut)) listeners.get(entry.target)?.(entry.isIntersecting, entry.boundingClientRect.height);
    },
    { root: area, rootMargin: `${MARGIN} 0px` },
  );
  const watcher = { observer, listeners };
  watchers.set(area ?? document, watcher);
  return watcher;
}

/** Calls `listener` whenever `element` comes near or goes away; returns what ends that. */
export function watchNear(element: Element, listener: Listener): () => void {
  const { observer, listeners } = watcherOf(element.closest("main"));
  listeners.set(element, listener);
  observer.observe(element);
  return () => {
    listeners.delete(element);
    observer.unobserve(element);
  };
}
