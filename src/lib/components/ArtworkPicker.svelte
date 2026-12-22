<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import Image from "@lucide/svelte/icons/image";
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import Search from "@lucide/svelte/icons/search";
  import * as m from "#lib/paraglide/messages.js";
  import { onMount, untrack } from "svelte";
  import type { ArtworkKind, Game, SteamGridDbGameMatch, SteamGridDbGrid } from "#lib/types.ts";
  import {
    searchSteamGridDbGames,
    listSteamGridDbGrids,
    listSteamGridDbIcons,
    setGameCover,
    removeGameCover,
    setGameIcon,
    removeGameIcon,
    listSteamGridDbArtwork,
    setGameArtwork,
    removeGameArtwork,
  } from "#lib/stores/steamgriddb.ts";
  import { prettifyExeName } from "#lib/gameName.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";

  let { game }: { game: Game } = $props();

  type Kind = "cover" | "icon" | ArtworkKind;

  const kindLabels: Record<Kind, string> = $derived({
    cover: m.artworkPicker_kindCover(),
    icon: m.artworkPicker_kindIcon(),
    wide: m.artworkPicker_kindWide(),
    hero: m.artworkPicker_kindHero(),
    logo: m.artworkPicker_kindLogo(),
  });

  // Laufzeit itself shows the cover and the icon, only Steam the others.
  const groups: { label: string; kinds: Kind[] }[] = $derived([
    { label: m.artworkPicker_groupLaufzeit(), kinds: ["cover", "icon"] },
    { label: m.artworkPicker_groupSteam(), kinds: ["wide", "hero", "logo"] },
  ]);

  const steamOnlyHints: Partial<Record<Kind, string>> = $derived({
    wide: m.artworkPicker_hintWide(),
    hero: m.artworkPicker_hintHero(),
    logo: m.artworkPicker_hintLogo(),
  });

  // `game` is only read here to seed this picker's initial state — a fresh
  // instance is mounted per game (see +page.svelte), so a one-time snapshot
  // is intentional, not a missed reactivity dependency.
  const initial = untrack(() => ({
    stage: (game.steamgriddb_id ? "assets" : "search") as "search" | "assets",
    // Cleans up leftover ".exe"/camelCase artifacts in names stored before
    // GameForm started prettifying them — a no-op on an already-clean name.
    query: prettifyExeName(game.name),
    selectedGame: game.steamgriddb_id ? { id: game.steamgriddb_id, name: game.name, verified: false } : null,
  }));

  let kind = $state<Kind>("cover");
  let stage = $state<"search" | "assets">(initial.stage);
  let query = $state(initial.query);
  let matches = $state<SteamGridDbGameMatch[]>([]);
  let selectedGame = $state<SteamGridDbGameMatch | null>(initial.selectedGame);
  let assetOptions = $state<SteamGridDbGrid[]>([]);
  let loading = $state(false);
  let error = $state<unknown>(null);
  let picking = $state<string | null>(null);
  let removing = $state(false);

  const urlOf = (k: Kind) => (k === "cover" ? game.cover_url : k === "icon" ? game.steamgriddb_icon_url : (game.artwork[k] ?? null));
  const currentUrl = $derived(urlOf(kind));

  onMount(async () => {
    if (stage === "assets" && selectedGame) {
      await loadAssets(selectedGame.id);
    } else {
      await handleSearch();
      // The game itself is nearly always the one that's called the same
      const same = matches.find((match) => match.name.toLowerCase() === query.trim().toLowerCase());
      if (same && stage === "search") await selectMatch(same);
    }
  });

  // Every search and asset list request gets a number; a response that
  // arrives after a newer request was made (a quick switch between kinds,
  // say) is dropped instead of showing the wrong kind's options.
  let request = 0;

  async function handleSearch() {
    if (!query.trim()) return;
    const current = ++request;
    loading = true;
    error = null;
    matches = [];
    try {
      const result = await searchSteamGridDbGames(query);
      if (current === request) matches = result;
    } catch (e) {
      if (current === request) error = e;
    } finally {
      if (current === request) loading = false;
    }
  }

  async function selectMatch(match: SteamGridDbGameMatch) {
    selectedGame = match;
    stage = "assets";
    await loadAssets(match.id);
  }

  async function loadAssets(steamgriddbId: number) {
    const current = ++request;
    loading = true;
    error = null;
    assetOptions = [];
    try {
      const result =
        kind === "cover"
          ? await listSteamGridDbGrids(steamgriddbId)
          : kind === "icon"
            ? await listSteamGridDbIcons(steamgriddbId)
            : await listSteamGridDbArtwork(steamgriddbId, kind);
      if (current === request) assetOptions = result;
    } catch (e) {
      if (current === request) error = e;
    } finally {
      if (current === request) loading = false;
    }
  }

  async function switchKind(next: Kind) {
    if (kind === next) return;
    kind = next;
    if (stage === "assets" && selectedGame) {
      await loadAssets(selectedGame.id);
    }
  }

  async function pickAsset(asset: SteamGridDbGrid) {
    if (!selectedGame) return;
    picking = asset.url;
    error = null;
    try {
      if (kind === "cover") {
        await setGameCover(game.id, selectedGame.id, asset.id, asset.url);
      } else if (kind === "icon") {
        await setGameIcon(game.id, selectedGame.id, asset.id, asset.url);
      } else {
        await setGameArtwork(game.id, kind, selectedGame.id, asset.url);
      }
    } catch (e) {
      error = e;
    } finally {
      picking = null;
    }
  }

  async function handleRemove() {
    removing = true;
    error = null;
    try {
      if (kind === "cover") {
        await removeGameCover(game.id);
      } else if (kind === "icon") {
        await removeGameIcon(game.id);
      } else {
        await removeGameArtwork(game.id, kind);
      }
    } catch (e) {
      error = e;
    } finally {
      removing = false;
    }
  }

  function backToSearch() {
    request++;
    loading = false;
    stage = "search";
    selectedGame = null;
    assetOptions = [];
    error = null;
    // A game chosen earlier opened right on its pictures, without a search
    if (matches.length === 0) handleSearch();
  }
</script>

<div class="picker">
  <div class="kinds">
    {#each groups as { label, kinds } (label)}
      <div class="group" role="tablist" aria-label={label}>
        <span class="group-label" aria-hidden="true">{label}</span>
        {#each kinds as k (k)}
          {@const url = urlOf(k)}
          <button
            type="button"
            role="tab"
            class="kind"
            aria-selected={kind === k}
            class:active={kind === k}
            disabled={picking !== null || removing}
            onclick={() => switchKind(k)}
          >
            <span class="preview">
              {#if url}
                <img src={url} alt="">
              {:else}
                <Image size="1rem" aria-hidden="true" />
              {/if}
            </span>
            {kindLabels[k]}
          </button>
        {/each}
      </div>
    {/each}
  </div>

  <div class="choice">
    <div class="top">
      {#if stage === "search"}
        <form
          class="search-row"
          onsubmit={(e) => {
            e.preventDefault();
            handleSearch();
          }}
        >
          <input type="search" placeholder={m.artworkPicker_searchPlaceholder()} aria-label={m.artworkPicker_searchPlaceholder()} bind:value={query}>
          <button type="submit" class="primary" disabled={loading}>{m.artworkPicker_searchButton()}</button>
        </form>
      {:else}
        <div class="heading">
          <h3>{m.artworkPicker_resultsFor({ name: selectedGame?.name ?? game.name })}</h3>
          {#if steamOnlyHints[kind]}
            <p class="hint">{steamOnlyHints[kind]}</p>
          {/if}
        </div>
        <button type="button" class="ghost" disabled={picking !== null} onclick={backToSearch}>
          <Search size="1rem" aria-hidden="true" />{m.artworkPicker_backToSearch()}
        </button>
      {/if}
      {#if currentUrl}
        <button type="button" class="ghost" disabled={removing || picking !== null} onclick={handleRemove}>
          {removing ? m.artworkPicker_removing() : m.artworkPicker_removeSelection()}
        </button>
      {/if}
    </div>

    {#if error}
      <p class="error" role="alert">{backendError(error)}</p>
    {/if}

    <div class="results">
      {#if stage === "search"}
        {#if loading}
          <p class="empty" role="status">
            <span class="spin"><LoaderCircle size="1.6rem" aria-hidden="true" /></span><span class="visually-hidden">{m.artworkPicker_loading()}</span>
          </p>
        {:else if matches.length > 0}
          <ul class="matches">
            {#each matches as match (match.id)}
              <li>
                <button type="button" class="match" onclick={() => selectMatch(match)}>
                  <span>{match.name}</span>
                  {#if match.verified}
                    <span class="badge">{m.artworkPicker_verified()}</span>
                  {/if}
                </button>
              </li>
            {/each}
          </ul>
        {:else if !error}
          <p class="empty">{m.artworkPicker_noMatches({ query })}</p>
        {/if}
      {:else if loading}
        <!-- As big as the pictures that come, so nothing jumps. -->
        <div class="options shape-{kind}" role="status" aria-label={m.artworkPicker_loading()}>
          {#each Array(12).keys() as n (n)}
            <span class="option waiting"></span>
          {/each}
        </div>
      {:else if assetOptions.length > 0}
        <div class="options shape-{kind}">
          {#each assetOptions as asset, i (asset.id)}
            {@const chosen = asset.url === currentUrl}
            <button
              type="button"
              class="option"
              class:chosen
              aria-pressed={chosen}
              aria-label={m.artworkPicker_option({ kind: kindLabels[kind], n: i + 1, count: assetOptions.length })}
              disabled={picking !== null || removing}
              onclick={() => chosen || pickAsset(asset)}
            >
              <img src={asset.thumb} alt="" loading="lazy">
              {#if picking === asset.url}
                <span class="mark spin"><LoaderCircle size="1rem" aria-hidden="true" /></span>
              {:else if chosen}
                <span class="mark"><Check size="1rem" strokeWidth={3} aria-hidden="true" /></span>
              {/if}
            </button>
          {/each}
        </div>
      {:else if !error}
        <p class="empty">{m.artworkPicker_noKindOptions({ kind: kindLabels[kind] })}</p>
      {/if}
    </div>
  </div>
</div>

<style>
  .picker {
    display: grid;
    grid-template-columns: 12rem minmax(0, 1fr);
    gap: 1.2rem;
    /* Always as tall, whatever it shows; only the pictures scroll. */
    height: min(42rem, 100vh - 9rem);
  }

  .kinds {
    display: flex;
    flex-direction: column;
    gap: 1.1rem;
    padding-right: 1.2rem;
    border-right: 1px solid var(--border);
    overflow-y: auto;
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }

  .group-label {
    padding: 0 0.5rem 0.25rem;
    color: var(--text-dim);
    font-size: 0.8rem;
  }

  .kind {
    justify-content: flex-start;
    gap: 0.7rem;
    min-height: 0;
    padding: 0.4rem 0.5rem;
    border-color: transparent;
    background: transparent;
    color: var(--text-muted);
    font-weight: 500;
    text-align: left;
  }

  .kind:hover:not(:disabled) {
    background: var(--hover);
    color: var(--text-strong);
  }

  .kind.active,
  .kind.active:hover:not(:disabled) {
    background: var(--active);
    color: var(--text-strong);
  }

  .preview {
    display: grid;
    flex-shrink: 0;
    place-items: center;
    width: 2.6rem;
    height: 2.6rem;
    overflow: hidden;
    border-radius: var(--radius-item);
    background: var(--bg);
    color: var(--text-dim);
  }

  .preview img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .choice {
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
    min-width: 0;
    min-height: 0;
  }

  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
    min-height: 2.8rem;
  }

  .heading {
    flex: 1;
    min-width: 12rem;
  }

  h3 {
    font-size: 1rem;
  }

  .hint {
    margin-top: 0.15rem;
    color: var(--text-muted);
    font-size: 0.87rem;
  }

  .search-row {
    display: flex;
    flex: 1;
    gap: 0.5rem;
    min-width: 14rem;
  }

  .search-row input {
    flex: 1;
    min-width: 0;
  }

  .results {
    flex: 1;
    min-height: 0;
    /* Room for the frame of what's chosen or focused. */
    margin: 0 -4px;
    padding: 4px;
    overflow-y: auto;
  }

  .matches {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .match {
    justify-content: space-between;
    width: 100%;
    font-weight: 500;
    text-align: left;
  }

  .options {
    --ratio: 2 / 3;
    --width: 8rem;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(var(--width), 1fr));
    gap: 0.8rem;
  }

  .options.shape-icon {
    --ratio: 1;
    --width: 6.5rem;
  }

  .options.shape-wide {
    --ratio: 920 / 430;
    --width: 15rem;
  }

  .options.shape-hero {
    --ratio: 1920 / 620;
    --width: 18rem;
  }

  .options.shape-logo {
    --ratio: 2;
    --width: 12rem;
  }

  .option {
    position: relative;
    display: block;
    width: 100%;
    min-height: 0;
    padding: 0;
    aspect-ratio: var(--ratio);
    overflow: hidden;
    border: none;
    border-radius: var(--radius-control);
    background: var(--surface-raised);
  }

  .option img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  :is(.shape-icon, .shape-logo) .option img {
    padding: 8%;
    object-fit: contain;
  }

  .option:hover:not(:disabled) {
    outline: 2px solid var(--control-line);
    outline-offset: 2px;
  }

  .option.chosen,
  .option.chosen:hover:not(:disabled) {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .mark {
    position: absolute;
    top: 0.45rem;
    right: 0.45rem;
    display: grid;
    place-items: center;
    width: 1.6rem;
    height: 1.6rem;
    border-radius: 50%;
    background: var(--accent);
    color: var(--on-accent);
  }

  .waiting {
    animation: wait 1.2s ease-in-out infinite alternate;
  }

  @keyframes wait {
    to {
      opacity: 0.45;
    }
  }

  .empty {
    display: grid;
    height: 100%;
    place-items: center;
    color: var(--text-muted);
  }

  .spin :global(svg) {
    animation: spin 0.9s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .error {
    color: var(--danger);
    font-size: 0.9rem;
  }

  @media (max-width: 760px) {
    .picker {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto minmax(0, 1fr);
    }

    .kinds,
    .group {
      flex-direction: row;
    }

    .kinds {
      padding: 0 0 0.8rem;
      border-right: none;
      border-bottom: 1px solid var(--border);
      overflow-x: auto;
    }

    .group-label {
      display: none;
    }
  }
</style>
