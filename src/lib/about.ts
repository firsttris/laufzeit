// The long description on a game's page.

import type { TextBlock } from "./types.ts";

const SHOWN_TEXTS = 5;

/** What's shown of a long description at first: its first texts, with one picture at most. */
export function aboutStart(blocks: TextBlock[]): TextBlock[] {
  const texts = blocks.filter((block) => block.kind !== "media").slice(0, SHOWN_TEXTS);
  // A heading at the end would stand there without its text.
  const last = texts.findLastIndex((block) => block.kind !== "heading");
  const kept = last < 0 ? texts : texts.slice(0, last + 1);
  const end = kept.length > 0 ? blocks.indexOf(kept.at(-1)!) + 1 : blocks.length;
  const picture = blocks.findIndex((block) => block.kind === "media");
  const start = blocks.slice(0, end).filter((block, i) => block.kind !== "media" || i === picture);
  // Not worth a button.
  return blocks.length - start.length <= 1 ? blocks : start;
}
