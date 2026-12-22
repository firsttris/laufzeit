import { expect, it } from "vitest";
import { shelvesOf } from "#lib/bigPicture.ts";
import { entriesOf } from "#lib/libraryView.ts";
import type { Game, LibraryConfig, StoreGame } from "#lib/types.ts";

const game = (id: string, name: string) => ({ id, name, store: null }) as Game;
const storeGame = (app_name: string, title: string) => ({ store: "gog", app_name, title, game_id: null, cover_path: null }) as unknown as StoreGame;
const played = (last_played: number) => ({ added_at: 1, last_played, playtime_secs: 60, days: {} });
const meta = (over: Partial<LibraryConfig>) => ({ categories: [], favorites: [], hidden: [], activity: {}, ...over }) as unknown as LibraryConfig;
const names = (entries: ReturnType<typeof entriesOf>, config: LibraryConfig) =>
  shelvesOf(entries, config).map((shelf) => [shelf.id, ...shelf.entries.map((entry) => entry.name)]);

const entries = entriesOf([game("1", "Zoo"), game("2", "Ant"), game("3", "Bee")], [storeGame("x", "Cow")]);
const key = (name: string) => entries.find((entry) => entry.name === name)!.key;

it("puts what was played last on top, then the favorites, then the rest by name", () => {
  const config = meta({ favorites: [key("Cow"), key("Bee")], activity: { [key("Zoo")]: played(5), [key("Bee")]: played(9) } });
  expect(names(entries, config)).toEqual([
    ["continue", "Bee", "Zoo"],
    ["favorites", "Bee", "Cow"],
    ["all", "Ant", "Bee", "Zoo"],
    ["available", "Cow"],
  ]);
});

it("leaves out hidden games and empty rows", () => {
  const config = meta({ favorites: [key("Zoo")], hidden: [key("Zoo"), key("Cow")], activity: { [key("Zoo")]: played(5) } });
  expect(names(entries, config)).toEqual([["all", "Ant", "Bee"]]);
  expect(shelvesOf([], config)).toEqual([]);
});
