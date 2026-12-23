// A game's notes are plain text with a little Markdown, and still read well
// as plain text:
//
// - "# Fixes", or a line ending in ":", is a heading
// - "- " or "1. " starts a list item, "- [ ] " and "- [x] " one to tick off;
//   an indented line after it continues that item
// - **bold**, *italic*, `code`, [a link](https://…) and bare addresses
//
// Everything else is text as written. The pieces are shown as text, never as
// HTML: an agent may have written them.
export type NotesBlock = { kind: "heading"; text: string } | { kind: "list"; items: string[]; ordered?: true } | { kind: "text"; text: string };

export function parseNotes(notes: string): NotesBlock[] {
  const blocks: NotesBlock[] = [];
  const last = () => blocks[blocks.length - 1];
  for (const raw of notes.split(/\r?\n/)) {
    const line = raw.trimEnd();
    const trimmed = line.trim();
    const block = last();
    if (trimmed === "") {
      // A blank line ends a paragraph; a list may go on after one.
      if (block?.kind === "text") blocks.push({ kind: "text", text: "" });
      continue;
    }
    const heading = /^#{1,6}\s+(.+?):?$/.exec(trimmed);
    const item = /^(?:[-•*]|(\d+)[.)])\s+(.*)$/.exec(trimmed);
    if (heading) {
      blocks.push({ kind: "heading", text: heading[1]! });
    } else if (item) {
      const ordered = item[1] !== undefined;
      if (block?.kind === "list" && !!block.ordered === ordered) block.items.push(item[2]!);
      else blocks.push({ kind: "list", items: [item[2]!], ...(ordered && { ordered }) });
    } else if (/^\s/.test(line) && block?.kind === "list") {
      block.items[block.items.length - 1] += ` ${trimmed}`;
    } else if (trimmed.endsWith(":")) {
      blocks.push({ kind: "heading", text: trimmed.slice(0, -1) });
    } else if (block?.kind === "text" && block.text !== "") {
      block.text += `\n${trimmed}`;
    } else if (block?.kind === "text") {
      block.text = trimmed;
    } else {
      blocks.push({ kind: "text", text: trimmed });
    }
  }
  return blocks.filter((b) => b.kind !== "text" || b.text !== "");
}

/** An item to tick off, or one that's just an item (`done: null`). */
export function parseItem(item: string): { done: boolean | null; text: string } {
  const box = /^\[([ xX])\]\s+(.*)$/.exec(item);
  return box ? { done: box[1] !== " ", text: box[2]! } : { done: null, text: item };
}

export type NotesSpan = { kind: "text" | "bold" | "italic" | "code"; text: string } | { kind: "link"; text: string; href: string };

// Stars only count right at the words they enclose: "amd*=n" and "2 * 3" stay as written.
const SPAN =
  /`([^`]+)`|\*\*(\S(?:.*?\S)??)\*\*|(?<![\w*])\*([^\s*](?:[^*]*[^\s*])?)\*(?![\w*])|\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)|(https?:\/\/[^\s<>"]*[^\s<>".,;:!?)\]])/g;

/** A line's text in its differently shown pieces. */
export function parseSpans(line: string): NotesSpan[] {
  const spans: NotesSpan[] = [];
  const text = (from: number, to: number) => {
    if (to > from) spans.push({ kind: "text", text: line.slice(from, to) });
  };
  const end = [...line.matchAll(SPAN)].reduce((from, match) => {
    const [all, code, bold, italic, label, href, url] = match;
    text(from, match.index);
    if (code !== undefined) spans.push({ kind: "code", text: code });
    else if (bold !== undefined) spans.push({ kind: "bold", text: bold });
    else if (italic !== undefined) spans.push({ kind: "italic", text: italic });
    else if (href !== undefined) spans.push({ kind: "link", text: label!, href });
    else spans.push({ kind: "link", text: url!, href: url! });
    return match.index + all.length;
  }, 0);
  text(end, line.length);
  return spans;
}

export type NotesFormat = "heading" | "bold" | "code" | "list" | "check";

const LINE_START = { heading: "# ", list: "- ", check: "- [ ] " };

/**
 * What a format button does to the selected text: `from`–`to` is replaced by
 * `text`, of which `select` is selected then. Done twice, it's undone.
 */
export function formatNotes(
  notes: string,
  start: number,
  end: number,
  format: NotesFormat,
): { from: number; to: number; text: string; select: [number, number] } {
  if (format === "bold" || format === "code") {
    const mark = format === "bold" ? "**" : "`";
    const chosen = notes.slice(start, end);
    if (notes.slice(0, start).endsWith(mark) && notes.slice(end).startsWith(mark)) {
      const from = start - mark.length;
      return { from, to: end + mark.length, text: chosen, select: [from, from + chosen.length] };
    }
    const from = start + mark.length;
    return { from: start, to: end, text: mark + chosen + mark, select: [from, from + chosen.length] };
  }
  const prefix = LINE_START[format];
  const from = notes.lastIndexOf("\n", start - 1) + 1;
  const lineEnd = notes.indexOf("\n", end);
  const to = lineEnd === -1 ? notes.length : lineEnd;
  const lines = notes.slice(from, to).split("\n");
  const bare = lines.map((line) => line.replace(/^(?:#{1,6} |- \[[ xX]\] |[-•*] )/, ""));
  const undo = lines.every((line, i) => line === prefix + bare[i]);
  const text = (undo ? bare : bare.map((line) => prefix + line)).join("\n");
  // A single line goes on being written at its end.
  return { from, to, text, select: lines.length === 1 ? [from + text.length, from + text.length] : [from, from + text.length] };
}
