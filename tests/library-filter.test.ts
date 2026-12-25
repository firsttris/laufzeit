import { get } from "svelte/store";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), convertFileSrc: (p: string) => p }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const saved = new Map<string, string>();
vi.stubGlobal("localStorage", { getItem: (key: string) => saved.get(key) ?? null, setItem: (key: string, value: string) => saved.set(key, value) });

const load = async () => {
  vi.resetModules();
  return await import("#lib/stores/libraryFilter.ts");
};

describe("the library's filter", () => {
  beforeEach(() => saved.clear());

  it("comes back after a restart, except for the search", async () => {
    const before = await load();
    before.libraryQuery.set("doom");
    before.librarySource.set("epic");
    before.libraryCollection.set("category:k");
    const after = await load();
    expect(get(after.libraryQuery)).toBe("");
    expect(get(after.librarySource)).toBe("epic");
    expect(get(after.libraryCollection)).toBe("category:k");
  });

  it("takes nothing that isn't a filter", async () => {
    saved.set("library-source", '"steam"');
    saved.set("library-collection", '"tested:maybe"');
    const filter = await load();
    expect(get(filter.librarySource)).toBe("all");
    expect(get(filter.libraryCollection)).toBe("all");
  });

  it("hides nothing any more once all games are to be shown", async () => {
    const filter = await load();
    filter.libraryQuery.set("doom");
    filter.librarySource.set("epic");
    filter.libraryCollection.set("hidden");
    filter.showAllGames();
    expect([get(filter.libraryQuery), get(filter.librarySource), get(filter.libraryCollection)]).toEqual(["", "all", "all"]);
  });
});
