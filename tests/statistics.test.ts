import { expect, it } from "vitest";
import { dayOf, gridStep, lastDays, longestDay, sumOf } from "#lib/statistics.ts";
import { inputOf, isOn, withToggle, type GlobalSettings } from "#lib/quickSettings.ts";
import type { Game } from "#lib/types.ts";

const played = (days: Record<string, number>) => ({ added_at: null, last_played: null, playtime_secs: 0, days });

it("adds up every game's play time by day, with the empty days in between", () => {
  const days = lastDays(
    { a: played({ "2026-12-24": 60, "2026-12-26": 30, "2026-11-01": 999 }), b: played({ "2026-12-24": 40 }) },
    new Date(2026, 11, 26, 23, 59),
    3,
  );
  expect(days).toEqual([
    { day: "2026-12-24", secs: 100 },
    { day: "2026-12-25", secs: 0 },
    { day: "2026-12-26", secs: 30 },
  ]);
  expect(sumOf(days)).toBe(130);
});

it("counts calendar days across months and clock changes", () => {
  const days = lastDays({}, new Date(2026, 2, 30, 0, 30), 31).map(({ day }) => day);
  expect(new Set(days).size).toBe(31);
  expect(days[0]).toBe("2026-02-28");
  expect(days.at(-1)).toBe(dayOf(new Date(2026, 2, 30)));
});

it("draws at most four lines", () => {
  for (const hours of [0.05, 0.5, 1, 3.9, 9, 24]) expect(Math.ceil((hours * 3600) / gridStep(hours * 3600))).toBeLessThanOrEqual(4);
});

const gamescope = {
  enabled: false,
  width: 1280,
  height: null,
  output_width: null,
  output_height: null,
  filter: null,
  sharpness: null,
  fps_limit: null,
  fullscreen: false,
};
const all = {
  performance: { gamemode_enabled: true, power_profile_enabled: false, inhibit_sleep_enabled: false },
  graphics: { gamescope },
  overlay: { enabled: false },
} as unknown as GlobalSettings;
const game = {
  id: "1",
  name: "A",
  notes: "keep",
  overrides: {
    performance: { gamemode_enabled: null, power_profile_enabled: true, inhibit_sleep_enabled: null },
    graphics: { gamescope: null, vkbasalt: null, mako: null },
    overlay: { enabled: null, layout: null },
    proton: { PROTON_X: true },
    fsr4_model: null,
  },
} as unknown as Game;

it("a quick setting shows what holds for the game and becomes its own only when it differs", () => {
  expect(isOn(game, "gamemode", all)).toBe(true);
  const off = withToggle(game, "gamemode", false, all);
  expect(off.overrides.performance).toEqual({ gamemode_enabled: false, power_profile_enabled: true, inhibit_sleep_enabled: null });
  expect(off.overrides.proton).toEqual({ PROTON_X: true });
  expect(off.notes).toBe("keep");
  const back = withToggle({ ...game, ...off } as Game, "gamemode", true, all);
  expect(back.overrides).toEqual(inputOf(game).overrides);
});

it("gamescope keeps its other settings when it's switched", () => {
  const on = withToggle(game, "gamescope", true, all);
  expect(on.overrides.graphics.gamescope).toEqual({ ...gamescope, enabled: true });
  const off = withToggle({ ...game, ...on } as Game, "gamescope", false, all);
  expect(off.overrides.graphics.gamescope).toBeNull();
});

it("a game's own gamescope settings survive being switched off", () => {
  const own = { ...gamescope, enabled: true, width: 1920, fps_limit: 60 };
  const tuned = { ...game, overrides: { ...game.overrides, graphics: { ...game.overrides.graphics, gamescope: own } } } as Game;
  const off = withToggle(tuned, "gamescope", false, all);
  const on = withToggle({ ...tuned, ...off } as Game, "gamescope", true, all);
  expect(on.overrides.graphics.gamescope).toEqual(own);
});

it("the longest day is the longest of all, not only of the last ones", () => {
  const activity = { a: played({ "2026-01-02": 500, "2026-12-24": 60 }), b: played({ "2026-01-02": 100, "2026-12-24": 40 }) };
  expect(longestDay(activity)).toEqual({ day: "2026-01-02", secs: 600 });
  expect(longestDay({ a: played({}) })).toBeNull();
});
