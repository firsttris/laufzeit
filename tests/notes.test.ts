import { describe, expect, it } from "vitest";
import { formatNotes, type NotesFormat, parseItem, parseNotes, parseSpans } from "#lib/notes.ts";

describe("parseNotes", () => {
  it("splits notes into text, headings and lists", () => {
    const notes = [
      "Status: Läuft ✓",
      "",
      "Fixes:",
      "- WINEDLLOVERRIDES=amd_ags_x64=n",
      "  (sonst „Steam must be running“)",
      "- vcrun2022 installiert",
      "",
      "Hinweise:",
      "• Netz war gesperrt",
    ].join("\n");
    expect(parseNotes(notes)).toEqual([
      { kind: "text", text: "Status: Läuft ✓" },
      { kind: "heading", text: "Fixes" },
      {
        kind: "list",
        items: ["WINEDLLOVERRIDES=amd_ags_x64=n (sonst „Steam must be running“)", "vcrun2022 installiert"],
      },
      { kind: "heading", text: "Hinweise" },
      { kind: "list", items: ["Netz war gesperrt"] },
    ]);
  });

  it("keeps plain notes as they are", () => {
    expect(parseNotes("Login: RELOADED\nPasswort 1\n\nMehr")).toEqual([
      { kind: "text", text: "Login: RELOADED\nPasswort 1" },
      { kind: "text", text: "Mehr" },
    ]);
    expect(parseNotes("")).toEqual([]);
  });

  it("continues a list after a blank line", () => {
    expect(parseNotes("- a\n\n- b")).toEqual([{ kind: "list", items: ["a", "b"] }]);
  });
});

describe("Markdown in notes", () => {
  it("knows headings, numbered lists and boxes to tick", () => {
    expect(parseNotes("## Fixes:\n1. a\n2) b\n- c\n* d")).toEqual([
      { kind: "heading", text: "Fixes" },
      { kind: "list", items: ["a", "b"], numbers: [1, 2] },
      { kind: "list", items: ["c", "d"] },
    ]);
    expect(parseItem("[x] done")).toEqual({ done: true, text: "done" });
    expect(parseItem("[ ] open")).toEqual({ done: false, text: "open" });
    expect(parseItem("[x]no")).toEqual({ done: null, text: "[x]no" });
  });

  it("keeps the numbers as written", () => {
    expect(parseNotes("1. a\n- b\n2. c\n\n17. Oktober gespielt")).toEqual([
      { kind: "list", items: ["a"], numbers: [1] },
      { kind: "list", items: ["b"] },
      { kind: "list", items: ["c", "Oktober gespielt"], numbers: [2, 17] },
    ]);
  });

  it("keeps the brackets of an address", () => {
    const href = "https://www.pcgamingwiki.com/wiki/Prey_(2017)";
    expect(parseSpans(href)).toEqual([{ kind: "link", text: href, href }]);
    expect(parseSpans(`[Wiki](${href})`)).toEqual([{ kind: "link", text: "Wiki", href }]);
    expect(parseSpans("(https://a.example/b)")[1]).toEqual({ kind: "link", text: "https://a.example/b", href: "https://a.example/b" });
  });

  it("splits a line into its pieces", () => {
    expect(parseSpans("a **b** *c* `d**e**` [f](https://g.example/h) https://i.example/j.")).toEqual([
      { kind: "text", text: "a " },
      { kind: "bold", text: "b" },
      { kind: "text", text: " " },
      { kind: "italic", text: "c" },
      { kind: "text", text: " " },
      { kind: "code", text: "d**e**" },
      { kind: "text", text: " " },
      { kind: "link", text: "f", href: "https://g.example/h" },
      { kind: "text", text: " " },
      { kind: "link", text: "https://i.example/j", href: "https://i.example/j" },
      { kind: "text", text: "." },
    ]);
  });

  it("keeps two bold words of a line apart", () => {
    expect(parseSpans("**a** b **c d**").map(({ kind, text }) => `${kind}:${text}`)).toEqual(["bold:a", "text: b ", "bold:c d"]);
  });

  it("leaves what only looks like it", () => {
    for (const text of ["WINEDLLOVERRIDES=amd*=n;x*=b", "2 * 3 * 4", "amd_ags_x64.dll", "[x](javascript:alert(1))", "**", "<b>x</b>"]) {
      expect(parseSpans(text)).toEqual([{ kind: "text", text }]);
    }
    expect(parseSpans("")).toEqual([]);
  });
});

describe("formatNotes", () => {
  const apply = (notes: string, start: number, end: number, format: NotesFormat) => {
    const { from, to, text, select } = formatNotes(notes, start, end, format);
    const next = notes.slice(0, from) + text + notes.slice(to);
    return { next, chosen: next.slice(...select), select };
  };

  it("puts marks around the selection, and takes them away", () => {
    const bold = apply("a word b", 2, 6, "bold");
    expect(bold).toMatchObject({ next: "a **word** b", chosen: "word" });
    expect(apply(bold.next, ...bold.select, "bold")).toMatchObject({ next: "a word b", chosen: "word" });
    expect(apply("", 0, 0, "code")).toMatchObject({ next: "``", select: [1, 1] });
  });

  it("marks whole lines, and takes that back", () => {
    const list = apply("x\none\ntwo\ny", 3, 7, "list");
    expect(list).toMatchObject({ next: "x\n- one\n- two\ny", chosen: "- one\n- two" });
    expect(apply(list.next, ...list.select, "list").next).toBe("x\none\ntwo\ny");
    expect(apply("- one", 5, 5, "check").next).toBe("- [ ] one");
    expect(apply("one", 0, 0, "heading")).toMatchObject({ next: "# one", select: [5, 5] });
  });
  it("stays in the first line when that's empty", () => {
    expect(apply("\nabc", 0, 0, "heading")).toMatchObject({ next: "# \nabc", select: [2, 2] });
  });

  it("leaves out lines that aren't selected or are empty", () => {
    expect(apply("one\ntwo", 0, 4, "list").next).toBe("- one\ntwo");
    const list = apply("a\n\nb", 0, 4, "list");
    expect(list.next).toBe("- a\n\n- b");
    expect(apply(list.next, ...list.select, "list").next).toBe("a\n\nb");
  });

  it("marks only what then shows as bold", () => {
    expect(apply("a word b", 2, 7, "bold")).toMatchObject({ next: "a **word** b", chosen: "word" });
    expect(apply("a  b", 1, 3, "bold").next).toBe("a**  **b");
    expect(apply("- one", 0, 5, "bold").next).toBe("- **one**");
    const lines = apply("- one\n\ntwo", 0, 10, "bold");
    expect(lines.next).toBe("- **one**\n\n**two**");
    expect(apply(lines.next, ...lines.select, "bold").next).toBe("- one\n\ntwo");
  });
});
