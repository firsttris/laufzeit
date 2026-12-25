<!-- How much was played: in total, by day, and which games most. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import ChartColumn from "@lucide/svelte/icons/chart-column";
  import * as m from "#lib/paraglide/messages.js";
  import { getLocale } from "#lib/i18n/index.svelte.ts";
  import { attempt } from "#lib/stores/actionError.ts";
  import { games, refreshGames } from "#lib/stores/games.ts";
  import { refreshStoreGames, storeGames } from "#lib/stores/gameStores.ts";
  import { formatPlaytime, libraryMeta, refreshLibraryMeta } from "#lib/stores/libraryMeta.ts";
  import { entriesOf } from "#lib/libraryView.ts";
  import { dayOf, gridStep, lastDays, longestDay, sumOf } from "#lib/statistics.ts";

  // To a game's page.
  let { onOpen }: { onOpen: (key: string) => void } = $props();

  const DAYS = 30;
  const TOP = 10;

  let now = $state(new Date());
  // Changes at midnight, when the days move on.
  let today = $derived(dayOf(now));

  onMount(() => {
    attempt(() => Promise.all([refreshGames(), refreshLibraryMeta()]));
    // The library, which loads them, wasn't open yet after a restored backup.
    refreshStoreGames().catch(() => {});
    // The play time of a game that just ended is recorded by then.
    const unlisten = listen("game-exited", () => refreshLibraryMeta().catch(() => {}));
    const timer = setInterval(() => (now = new Date()), 10_000);
    return () => {
      unlisten.then((stop) => stop());
      clearInterval(timer);
    };
  });

  let entries = $derived(entriesOf($games, $storeGames));
  let played = $derived(
    entries
      .map((entry) => ({ ...entry, secs: $libraryMeta.activity[entry.key]?.playtime_secs ?? 0 }))
      .filter(({ secs }) => secs >= 60)
      .sort((a, b) => b.secs - a.secs),
  );
  let total = $derived(Object.values($libraryMeta.activity).reduce((sum, { playtime_secs }) => sum + playtime_secs, 0));
  let days = $derived(lastDays($libraryMeta.activity, new Date(`${today}T12:00:00`), DAYS));
  let longest = $derived(longestDay($libraryMeta.activity));
  // The chart's highest.
  let highest = $derived(Math.max(...days.map(({ secs }) => secs)));
  let step = $derived(gridStep(highest));
  let top = $derived(Math.max(1, Math.ceil(highest / step)) * step);
  let lines = $derived(Array.from({ length: top / step }, (_, i) => (i + 1) * step));

  const time = (secs: number) => formatPlaytime(secs) ?? (secs > 0 ? "< 1 min" : m.statistics_nothing());
  const date = (day: string, options: Intl.DateTimeFormatOptions) => new Date(`${day}T12:00:00`).toLocaleDateString(getLocale(), options);
  const longDate = (day: string) => date(day, { weekday: "long", day: "numeric", month: "long" });

  let pointed = $state<number | null>(null);
</script>

<div class="page-header">
  <div>
    <h1>{m.statistics_heading()}</h1>
    <p class="subtitle">{m.statistics_subtitle()}</p>
  </div>
</div>

{#if total === 0}
  <div class="empty-state">
    <span class="empty-icon"><ChartColumn size="1.5rem" aria-hidden="true" /></span>
    <strong>{m.statistics_empty()}</strong>
    <p>{m.statistics_emptyHint()}</p>
  </div>
{:else}
  <dl class="tiles">
    <div class="card-box">
      <dt>{m.statistics_total()}</dt>
      <dd>{time(total)}</dd>
    </div>
    <div class="card-box">
      <dt>{m.statistics_week()}</dt>
      <dd>{time(sumOf(days.slice(-7)))}</dd>
    </div>
    <div class="card-box">
      <dt>{m.statistics_bestDay()}</dt>
      <dd>{longest ? time(longest.secs) : "–"}</dd>
      {#if longest}
        <dd class="more">
          {date(longest.day, { day: "numeric", month: "long", year: longest.day.slice(0, 4) === today.slice(0, 4) ? undefined : "numeric" })}
        </dd>
      {/if}
    </div>
    <div class="card-box">
      <dt>{m.statistics_played()}</dt>
      <dd>{played.length}</dd>
      <dd class="more">{m.statistics_playedOf({ count: entries.length })}</dd>
    </div>
  </dl>

  <section class="card-box">
    <h2>{m.statistics_perDay()} <span class="more">{m.statistics_lastDays({ count: DAYS })}</span></h2>
    {#if highest === 0}
      <p class="muted">{m.statistics_noDays()}</p>
    {:else}
      <div class="chart" aria-hidden="true">
        {#each lines as line (line)}
          <div class="line" style:bottom="{(line / top) * 100}%"><span>{time(line)}</span></div>
        {/each}
        <div class="bars" role="presentation" onpointerleave={() => (pointed = null)}>
          {#each days as { day, secs }, i (day)}
            <div class={["slot", { pointed: pointed === i }]} role="presentation" onpointerenter={() => (pointed = i)}>
              <div class="bar" style:height="{(secs / top) * 100}%"></div>
              {#if (DAYS - 1 - i) % 7 === 0}
                <span class="tick">{date(day, { day: "numeric", month: "short" })}</span>
              {/if}
              {#if pointed === i}
                <div class={["tip", { left: i > DAYS / 2 }]}>
                  <strong>{time(secs)}</strong>
                  {longDate(day)}
                </div>
              {/if}
            </div>
          {/each}
        </div>
      </div>
      <table class="visually-hidden">
        <caption>
          {m.statistics_perDay()}
        </caption>
        <thead>
          <tr>
            <th>{m.statistics_day()}</th>
            <th>{m.statistics_time()}</th>
          </tr>
        </thead>
        <tbody>
          {#each days.filter(({ secs }) => secs > 0) as { day, secs } (day)}
            <tr>
              <td>{longDate(day)}</td>
              <td>{time(secs)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </section>

  <section class="card-box">
    <h2>{m.statistics_topGames()}</h2>
    <ol class="ranking">
      {#each played.slice(0, TOP) as { key, name, secs } (key)}
        <li>
          <button type="button" class="ghost" onclick={() => onOpen(key)}>
            <span class="name">{name}</span>
            <span class="track"><span class="fill" style:width="{(secs / played[0].secs) * 100}%"></span></span>
            <span class="time">{time(secs)}</span>
          </button>
        </li>
      {/each}
    </ol>
  </section>
{/if}

<style>
  h2 {
    margin: 0 0 1.2rem;
    font-size: 1.05rem;
    font-weight: 600;
  }

  section {
    margin-top: 1rem;
  }

  .muted,
  .more {
    color: var(--text-muted);
  }

  .more {
    font-size: 0.87rem;
    font-weight: 400;
  }

  h2 .more {
    margin-left: 0.5rem;
  }

  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
    gap: 1rem;
    margin: 0;
  }

  .tiles dt {
    color: var(--text-muted);
    font-size: 0.9rem;
  }

  .tiles dd {
    margin: 0.2rem 0 0;
  }

  .tiles dd:not(.more) {
    color: var(--text-strong);
    font-size: 1.65rem;
    font-weight: 600;
    letter-spacing: -0.02em;
  }

  .chart {
    position: relative;
    height: 220px;
    margin: 0.6rem 0 1.8rem 4.6rem;
    border-bottom: 1px solid var(--border-strong);
  }

  .line {
    position: absolute;
    inset-inline: 0;
    border-top: 1px solid var(--border);
  }

  .line span {
    position: absolute;
    right: 100%;
    margin-right: 0.7rem;
    transform: translateY(-50%);
    color: var(--text-dim);
    font-size: 0.8rem;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .bars {
    position: absolute;
    inset: 0;
    display: flex;
  }

  .slot {
    position: relative;
    display: flex;
    flex: 1;
    align-items: flex-end;
    justify-content: center;
  }

  .bar {
    width: min(calc(100% - 2px), 24px);
    border-radius: 4px 4px 0 0;
    background: var(--brand);
  }

  .bars:hover .slot:not(.pointed) .bar {
    opacity: 0.55;
  }

  .tick {
    position: absolute;
    top: calc(100% + 0.5rem);
    color: var(--text-dim);
    font-size: 0.8rem;
    white-space: nowrap;
  }

  .tip {
    position: absolute;
    top: 0;
    left: calc(100% + 0.3rem);
    z-index: 1;
    display: flex;
    flex-direction: column;
    padding: 0.5rem 0.75rem;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-control);
    background: var(--popover);
    box-shadow: var(--shadow-md);
    color: var(--text-muted);
    font-size: 0.87rem;
    white-space: nowrap;
    pointer-events: none;
  }

  .tip.left {
    right: calc(100% + 0.3rem);
    left: auto;
  }

  .tip strong {
    color: var(--text-strong);
    font-size: 1rem;
  }

  .ranking {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    margin: 0 -0.6rem;
    padding: 0;
    list-style: none;
  }

  .ranking button {
    display: grid;
    grid-template-columns: minmax(8rem, 16rem) 1fr 6.5rem;
    gap: 1rem;
    width: 100%;
    padding: 0 0.6rem;
    font-weight: 450;
  }

  .name {
    overflow: hidden;
    color: var(--text);
    text-align: left;
    text-overflow: ellipsis;
  }

  .track {
    height: 10px;
  }

  .fill {
    display: block;
    height: 100%;
    min-width: 3px;
    border-radius: 0 4px 4px 0;
    background: var(--brand);
  }

  .time {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
</style>
