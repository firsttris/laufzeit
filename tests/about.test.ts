import { describe, expect, it } from "vitest";
import { aboutStart } from "#lib/about.ts";
import type { TextBlock } from "#lib/types.ts";

// "h", "p" and "m" for a heading, a paragraph and a picture.
const KIND = { h: "heading", p: "paragraph", m: "media" } as const;
const blocks = (kinds: string): TextBlock[] => [...kinds].map((kind, i) => ({ kind: KIND[kind as keyof typeof KIND], text: `${kind}${i}`, media: null }));
const start = (kinds: string) =>
  aboutStart(blocks(kinds))
    .map(({ text }) => text)
    .join(" ");

describe("aboutStart", () => {
  it("shows the first texts with one picture", () => {
    expect(start("mmmpmppppppp")).toBe("m0 p3 p5 p6 p7 p8");
    expect(start("ppppppmpp")).toBe("p0 p1 p2 p3 p4");
  });

  it("doesn't end with a heading", () => {
    expect(start("pppphpphp")).toBe("p0 p1 p2 p3");
    expect(start("hhhhhhhh")).toBe("h0 h1 h2 h3 h4");
  });

  it("shows all of a short one", () => {
    expect(start("pppppp")).toBe("p0 p1 p2 p3 p4 p5");
    expect(start("mm")).toBe("m0 m1");
    expect(start("")).toBe("");
  });
});
