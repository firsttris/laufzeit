import type { GameActivity } from "#lib/types.ts";

// What the statistics page shows, from the library's activity. Free of
// Svelte so it can be tested.

export interface DayTotal {
  /** `2026-12-24`, as in `GameActivity.days`. */
  day: string;
  secs: number;
}

const pad = (n: number) => String(n).padStart(2, "0");

export function dayOf(date: Date): string {
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/** The last `count` days up to `today`, oldest first, each with everything played on it. */
export function lastDays(activity: Record<string, GameActivity>, today: Date, count: number): DayTotal[] {
  const totals = new Map<string, number>();
  for (const { days } of Object.values(activity)) {
    for (const [day, secs] of Object.entries(days)) totals.set(day, (totals.get(day) ?? 0) + (secs ?? 0));
  }
  return Array.from({ length: count }, (_, i) => {
    // By the calendar, not by 24 hours: a day may have 23 or 25.
    const day = dayOf(new Date(today.getFullYear(), today.getMonth(), today.getDate() - (count - 1 - i)));
    return { day, secs: totals.get(day) ?? 0 };
  });
}

export function sumOf(days: DayTotal[]): number {
  return days.reduce((sum, { secs }) => sum + secs, 0);
}

/** The step between the lines of a chart up to `max` seconds: at most four of them, at round times. */
export function gridStep(max: number): number {
  const minutes = [5, 10, 15, 30, 60, 120, 180, 240, 360];
  const step = minutes.find((min) => max / (min * 60) <= 4) ?? 720;
  return step * 60;
}
