<!--
  The library for a controller, a TV or a handheld: rows of large covers, with
  the picture and the name of the chosen game above them. A game opens on the
  same page as in the desktop view.
-->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import Gamepad2 from "@lucide/svelte/icons/gamepad-2";
  import Monitor from "@lucide/svelte/icons/monitor";
  import * as m from "#lib/paraglide/messages.js";
  import { backendError, getLocale } from "#lib/i18n/index.svelte.ts";
  import { hasLayer } from "#lib/layers.ts";
  import { shelvesOf, type ShelfId } from "#lib/bigPicture.ts";
  import type { Entry } from "#lib/libraryView.ts";
  import { handleGridKey } from "#lib/spatial.ts";
  import { storeName } from "#lib/stores/gameStores.ts";
  import { getGameInfo, steamAppOf } from "#lib/stores/gameInfo.ts";
  import { compatibility, formatPlaytime, libraryMeta } from "#lib/stores/libraryMeta.ts";
  import type { GameInfo } from "#lib/types.ts";
  import BigPictureTile from "./BigPictureTile.svelte";
  import CompatBadges from "./CompatBadges.svelte";

  let {
    entries,
    loading,
    error,
    active,
    onOpen,
    onExit,
  }: {
    entries: Entry[];
    loading: boolean;
    error: unknown;
    // Not while a game's page is shown instead.
    active: boolean;
    onOpen: (key: string) => void;
    onExit: () => void;
  } = $props();

  const TITLES: Record<ShelfId, () => string> = {
    continue: m.gameList_section_continue,
    favorites: m.bigPicture_favorites,
    all: m.bigPicture_all,
    available: m.bigPicture_notInstalled,
  };

  let shelves = $derived(shelvesOf(entries, $libraryMeta));
  let chosenKey = $state<string | null>(null);
  let chosen = $derived(entries.find(({ key }) => key === chosenKey) ?? shelves[0]?.entries[0] ?? null);
  let activity = $derived(chosen ? $libraryMeta.activity[chosen.key] : undefined);

  // Only once the focus rests on a game: moving along a row must not ask the
  // stores about every game passed. What was asked is kept while this is open.
  const REST = 300;
  const infos = new Map<string, Promise<GameInfo | null>>();
  let info = $state<{ key: string; info: GameInfo | null } | null>(null);
  let key = $derived(chosen?.key ?? null);
  // Known a while after the start; what was found without it may be nothing.
  let steamApp = $derived(key ? steamAppOf($libraryMeta, $compatibility[key], key) : undefined);
  $effect(() => {
    if (!key || !active) return;
    const asked = key;
    const steamId = steamApp;
    let stale = false;
    const timer = setTimeout(() => {
      if (!chosen) return;
      const cacheKey = `${asked} ${steamId} ${getLocale()}`;
      const from = chosen.kind === "store" ? chosen.storeGame : chosen.game.store;
      const answer = infos.get(cacheKey) ?? getGameInfo(chosen.name, steamId, from?.store ?? null, from?.app_name ?? null, getLocale());
      infos.set(cacheKey, answer);
      answer
        .then((found) => {
          if (!stale) info = { key: asked, info: found };
        })
        .catch(() => infos.delete(cacheKey));
    }, REST);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  });
  let about = $derived(info?.key === key ? info.info : null);

  const broken = $state<string[]>([]);
  let hero = $derived.by(() => {
    const own = chosen?.kind === "game" ? chosen.game.artwork.hero : null;
    return [own, ...(about?.heroes ?? [])].find((url) => url && !broken.includes(url)) ?? null;
  });

  let now = $state(new Date());
  onMount(() => {
    const timer = setInterval(() => (now = new Date()), 10_000);
    return () => clearInterval(timer);
  });
  let clock = $derived(now.toLocaleTimeString(getLocale(), { hour: "2-digit", minute: "2-digit" }));

  // A game always has the focus, so every press does something: the first one
  // from the start; the one after it when the game that had it is gone.
  let root: HTMLElement;
  let place: { key: string; shelf: ShelfId; index: number } | null = null;

  function tileAtPlace(): HTMLElement | undefined {
    if (!place) return;
    const { key, shelf, index } = place;
    // An installed game moves to another row, and the focus with it.
    const now =
      shelves.find(({ id, entries }) => id === shelf && entries.some((entry) => entry.key === key)) ??
      shelves.find(({ entries }) => entries.some((entry) => entry.key === key));
    const tiles = root.querySelectorAll<HTMLElement>(`[data-shelf="${now?.id ?? shelf}"] .cover-hit`);
    return tiles[now ? now.entries.findIndex((entry) => entry.key === key) : Math.min(index, tiles.length - 1)];
  }

  $effect(() => {
    if (shelves.length === 0 || !active) return;
    tick().then(() => {
      const focused = document.activeElement;
      if (hasLayer() || (focused && focused !== document.body && focused.getClientRects().length > 0)) return;
      const tile = tileAtPlace();
      (tile ?? root.querySelector<HTMLElement>("[data-start]"))?.focus({ preventScroll: true });
      tile?.scrollIntoView({ block: "nearest", inline: "nearest" });
    });
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="big" bind:this={root} onkeydown={(event) => handleGridKey(event, root)}>
  <div class="backdrop" aria-hidden="true">
    {#key hero}
      {#if hero}
        <img src={hero} alt="" onerror={() => hero && broken.push(hero)}>
      {/if}
    {/key}
  </div>

  <header>
    <div class="brand"><img src="/favicon.png" alt="">Laufzeit</div>
    <span class="clock">{clock}</span>
    <button type="button" class="ghost" onclick={onExit}>
      <Monitor size="1.1rem" aria-hidden="true" />
      {m.bigPicture_exit()}
    </button>
  </header>

  {#if chosen}
    <div class="chosen" aria-live="polite">
      <h1>{chosen.name}</h1>
      <p class="facts">
        {#if chosen.kind === "store"}
          <span>{storeName(chosen.storeGame.store)}</span>
        {/if}
        {#if formatPlaytime(activity?.playtime_secs ?? 0)}
          <span>{formatPlaytime(activity?.playtime_secs ?? 0)}</span>
        {/if}
        {#if about && about.genres.length > 0}
          <span>{about.genres.slice(0, 3).join(", ")}</span>
        {/if}
        <CompatBadges compat={$compatibility[chosen.key]} />
      </p>
      <p class="summary">{about?.summary ?? ""}</p>
    </div>

    <div class="shelves">
      {#each shelves as shelf, row (shelf.id)}
        <section data-shelf={shelf.id}>
          <h2>{TITLES[shelf.id]()} <span class="count">{shelf.entries.length}</span></h2>
          <div class={shelf.id === "all" || shelf.id === "available" ? "grid" : "row"}>
            {#each shelf.entries as entry, i (entry.key)}
              <BigPictureTile
                {entry}
                start={row === 0 && i === 0}
                onOpen={() => onOpen(entry.key)}
                onFocus={() => {
                  chosenKey = entry.key;
                  place = { key: entry.key, shelf: shelf.id, index: i };
                }}
              />
            {/each}
          </div>
        </section>
      {/each}
    </div>

    <footer>
      <span><kbd>A</kbd>{m.bigPicture_open()}</span>
      <span><kbd>B</kbd>{m.bigPicture_back()}</span>
      <span><kbd>LB</kbd><kbd>RB</kbd>{m.bigPicture_jump()}</span>
    </footer>
  {:else if error}
    <p class="failed">{m.gameList_loadFailed({ error: backendError(error) })}</p>
  {:else if !loading}
    <div class="empty-state">
      <span class="empty-icon"><Gamepad2 size="1.5rem" aria-hidden="true" /></span>
      <h3>{m.gameList_emptyLibrary_title()}</h3>
      <p>{m.bigPicture_emptyHint()}</p>
    </div>
  {/if}
</div>

<style>
  .big {
    --tile: 9.6rem;
    position: fixed;
    inset: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg);
  }

  .backdrop {
    position: absolute;
    inset: 0 0 auto;
    height: 78vh;
  }

  .backdrop img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 20%;
    animation: appear 0.4s ease-out;
  }

  .backdrop::after {
    content: "";
    position: absolute;
    inset: 0;
    background:
      linear-gradient(to top, var(--bg) 8%, rgba(11, 11, 13, 0.55) 55%, rgba(11, 11, 13, 0.35)),
      linear-gradient(to right, rgba(11, 11, 13, 0.8), rgba(11, 11, 13, 0) 65%);
  }

  @keyframes appear {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .backdrop img {
      animation: none;
    }
  }

  header,
  .chosen,
  .shelves,
  footer {
    position: relative;
  }

  header {
    display: flex;
    align-items: center;
    gap: 1.2rem;
    padding: 1.1rem 2.4rem 0;
  }

  .brand {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 0.6rem;
    color: var(--text-strong);
    font-size: 1.15rem;
    font-weight: 650;
  }

  .brand img {
    width: 1.9rem;
    height: 1.9rem;
  }

  .clock {
    color: var(--text-strong);
    font-variant-numeric: tabular-nums;
  }

  .chosen {
    flex: none;
    max-width: 46rem;
    padding: 1.6rem 2.4rem 0.6rem;
  }

  h1 {
    overflow: hidden;
    font-size: 2.5rem;
    line-height: 1.15;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .facts {
    display: flex;
    align-items: center;
    gap: 1.1rem;
    min-height: 1.8rem;
    margin: 0.5rem 0;
    color: var(--text);
  }

  /* Always two lines high, so the rows don't jump from game to game. */
  .summary {
    display: -webkit-box;
    height: 3em;
    margin: 0;
    overflow: hidden;
    color: var(--text);
    line-clamp: 2;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
  }

  .shelves {
    flex: 1;
    min-height: 0;
    padding: 0 2.4rem 1.5rem;
    overflow: hidden auto;
    scroll-behavior: smooth;
  }

  h2 {
    margin: 0.8rem 0 0.4rem;
    font-size: 1.1rem;
    font-weight: 600;
  }

  .count {
    margin-left: 0.4rem;
    color: var(--text-dim);
    font-weight: 400;
  }

  .row {
    display: flex;
    gap: 1.1rem;
    margin: 0 -2.4rem;
    /* Room for the chosen tile's frame. */
    padding: 0.9rem 2.4rem;
    overflow-x: auto;
    scroll-behavior: smooth;
    scrollbar-width: none;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, var(--tile));
    gap: 1.1rem;
    justify-content: space-between;
    padding: 0.9rem 0;
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 1.6rem;
    padding: 0.55rem 2.4rem;
    border-top: 1px solid var(--border);
    background: var(--sidebar);
    color: var(--text-muted);
    font-size: 0.87rem;
  }

  footer span {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
  }

  kbd {
    min-width: 1.6rem;
    padding: 0.05rem 0.4rem;
    border-radius: 999px;
    background: var(--active);
    color: var(--text-strong);
    font: 600 0.78rem var(--font);
    text-align: center;
  }

  .failed {
    position: relative;
    padding: 2rem 2.4rem;
    color: var(--danger);
  }
</style>
