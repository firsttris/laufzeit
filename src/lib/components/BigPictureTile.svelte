<!-- One game in the view for a controller: its cover, and what's going on with it. -->
<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import type { Entry } from "#lib/libraryView.ts";
  import { gameRunState } from "#lib/stores/games.ts";
  import { storeCoverUrl, storeInstalls } from "#lib/stores/gameStores.ts";
  import { getGameCover } from "#lib/stores/steamgriddb.ts";

  let { entry, start, onOpen, onFocus }: { entry: Entry; start: boolean; onOpen: () => void; onFocus: () => void } = $props();

  // Only what decides on the cover, or every refresh would fetch it again.
  let gameId = $derived(entry.kind === "game" && entry.game.cover_url ? entry.game.id : null);
  let gridId = $derived(entry.kind === "game" ? entry.game.cover_grid_id : null);
  let cover = $state<string | null>(null);
  let coverSrc = $derived(entry.kind === "store" ? storeCoverUrl(entry.storeGame) : cover);
  $effect(() => {
    cover = null;
    if (!gameId) return;
    let stale = false;
    getGameCover(gameId, gridId)
      .then((src) => {
        if (!stale) cover = src;
      })
      .catch(() => {});
    return () => {
      stale = true;
    };
  });

  // A cover that doesn't load leaves the name.
  let broken = $state<string | null>(null);

  let runState = $derived(entry.kind === "game" ? $gameRunState[entry.game.id] : undefined);
  let progress = $derived($storeInstalls[entry.key]);
</script>

<button
  type="button"
  class="cover-hit tile"
  data-start={start || undefined}
  aria-label={m.details_openFor({ name: entry.name })}
  onclick={onOpen}
  onfocus={onFocus}
>
  {#if coverSrc && coverSrc !== broken}
    <img src={coverSrc} alt="" loading="lazy" decoding="async" onerror={() => (broken = coverSrc)}>
  {:else}
    <span class="name">{entry.name}</span>
  {/if}
  {#if runState?.running}
    <span class="badge running">{m.gameCard_running()}</span>
  {:else if runState?.initializing}
    <span class="badge">{m.gameCard_initializing()}</span>
  {/if}
  {#if progress !== undefined}
    <span class="progress"><span style:width="{progress}%"></span></span>
  {/if}
</button>

<style>
  .tile {
    position: relative;
    flex: 0 0 auto;
    width: var(--tile);
    aspect-ratio: 2 / 3;
    min-height: 0;
    padding: 0;
    overflow: hidden;
    border: none;
    border-radius: var(--radius);
    background: var(--surface-raised);
    scroll-margin: 4.5rem 2.6rem 1.5rem;
    transition: transform 0.16s ease-out;
  }

  .tile:focus,
  .tile:focus-visible {
    z-index: 1;
    outline: 3px solid var(--accent);
    outline-offset: 3px;
    transform: scale(1.05);
  }

  .tile:is(:hover, :active):not(:disabled) {
    background: var(--surface-raised);
  }

  @media (prefers-reduced-motion: reduce) {
    .tile {
      transition: none;
    }
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .name {
    padding: 0.8rem;
    color: var(--text-strong);
    font-size: 1.05rem;
    white-space: normal;
  }

  .badge {
    position: absolute;
    top: 0.5rem;
    left: 0.5rem;
    padding: 0.15rem 0.6rem;
    border-radius: 999px;
    background: rgba(10, 10, 12, 0.88);
    color: #fff;
    font-size: 0.75rem;
  }

  .badge.running {
    color: var(--success);
  }

  .progress {
    position: absolute;
    inset: auto 0.6rem 0.6rem;
    height: 6px;
    overflow: hidden;
    border-radius: 3px;
    background: rgba(10, 10, 12, 0.8);
  }

  .progress span {
    display: block;
    height: 100%;
    background: var(--brand);
  }
</style>
