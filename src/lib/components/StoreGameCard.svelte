<!--
  A game of a connected store account that isn't installed yet, as a card
  in the library grid: its cover, and installing it — or the install's
  progress while it runs. Laid out like GameCard, so both sit in one grid.
-->
<script lang="ts">
  import Download from "@lucide/svelte/icons/download";
  import * as m from "#lib/paraglide/messages.js";
  import type { Compatibility, StoreGame } from "#lib/types.ts";
  import { storeCoverUrl, storeGameKey, storeName, storeQueue } from "#lib/stores/gameStores.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import GameFallbackIcon from "./GameFallbackIcon.svelte";
  import CompatBadges from "./CompatBadges.svelte";
  import FavoriteStar from "./FavoriteStar.svelte";
  import StoreInstallError from "./StoreInstallError.svelte";

  let {
    game,
    progress,
    error,
    onInstall,
    onCancel,
    onDismissError,
    favorite,
    compat,
    onToggleFavorite,
    onOpenDetails,
  }: {
    game: StoreGame;
    progress?: number;
    error?: unknown;
    onInstall: () => void;
    onCancel: () => void;
    onDismissError: () => void;
    favorite: boolean;
    compat?: Compatibility;
    onToggleFavorite: () => void;
    onOpenDetails: () => void;
  } = $props();

  let coverSrc = $derived(storeCoverUrl(game));
  let installing = $derived(progress !== undefined);
  let queued = $derived($storeQueue.includes(storeGameKey(game.store, game.app_name)));
</script>

<article
  class={["card", { installing }]}
  oncontextmenu={(e) => {
    e.preventDefault();
    onOpenDetails();
  }}
>
  <div class="cover-wrap">
    <button type="button" class="cover-hit" aria-label={m.details_openFor({ name: game.title })} title={game.title} onclick={onOpenDetails}></button>
    {#if coverSrc}
      <img class="cover" src={coverSrc} alt="" loading="lazy" decoding="async">
    {:else}
      <div class="cover placeholder">
        <GameFallbackIcon class="icon fallback" />
      </div>
    {/if}

    <span class="source">{storeName(game.store)}</span>

    <div class={["star-corner", { favorite }]}>
      <FavoriteStar {favorite} onToggle={onToggleFavorite} onImage />
    </div>

    <div class="overlay">
      <h3 title={game.title}>{game.title}</h3>
      <CompatBadges {compat} short />
      {#if installing}
        <div class="progress-row">
          <span>{queued ? m.storeGame_queued() : m.storeGame_installing()}</span>
          {#if !queued}
            <span>{m.storeGame_percent({ percent: Math.floor(progress ?? 0) })}</span>
          {/if}
        </div>
        <div
          class="progress"
          role="progressbar"
          aria-label={m.storeGame_progressLabel({ name: game.title })}
          aria-valuemin="0"
          aria-valuemax="100"
          aria-valuenow={Math.floor(progress ?? 0)}
        >
          <div class="fill" style:width="{progress ?? 0}%"></div>
        </div>
        <button type="button" class="cancel" onclick={onCancel}>{m.common_cancel()}</button>
      {:else}
        <button type="button" class="install" onclick={onInstall}>
          <Download size="1rem" aria-hidden="true" />
          {m.storeGame_install()}
        </button>
      {/if}
    </div>
  </div>

  {#if error}
    <StoreInstallError message={backendError(error)} {error} onDismiss={onDismissError} />
  {/if}
</article>

<style>
  .card {
    display: flex;
    flex-direction: column;
    /* Off the screen it isn't drawn at all; the margin keeps the shadow and
       the lift when it is. */
    content-visibility: auto;
    contain-intrinsic-size: auto 270px;
    overflow-clip-margin: 2rem;
  }

  .cover-wrap {
    position: relative;
    aspect-ratio: 2 / 3;
    overflow: hidden;
    border-radius: var(--radius);
    background: var(--surface-raised);
    /* The frame lies on the cover, so its corners stay clean. */
    outline: 1px solid rgba(255, 255, 255, 0.09);
    outline-offset: -1px;
    transition:
      transform 0.16s ease-out,
      box-shadow 0.16s ease-out;
  }

  .card:hover .cover-wrap,
  .card:focus-within .cover-wrap {
    transform: translateY(-3px);
    box-shadow: var(--shadow-md);
  }

  .cover {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
    transition: filter 0.2s;
  }

  /* Not installed: the cover a little dimmer than an installed game's. */
  .card:not(.installing) .cover {
    filter: saturate(0.75) brightness(0.85);
  }

  .cover.placeholder {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .placeholder :global(.icon) {
    width: 45%;
    height: 45%;
    opacity: 0.6;
  }

  .source {
    position: absolute;
    top: 0.6rem;
    left: 0.6rem;
    font-size: 0.76rem;
    font-weight: 500;
    color: #fff;
    background: rgba(12, 12, 15, 0.78);
    padding: 0.12rem 0.5rem;
    border-radius: var(--radius-item);
  }

  .overlay {
    position: absolute;
    inset: auto 0 0 0;
    z-index: 2;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.5rem;
    padding: 3.2rem 0.75rem 0.75rem;
    background: linear-gradient(to top, rgba(6, 6, 8, 0.95) 0%, rgba(6, 6, 8, 0.8) 40%, rgba(6, 6, 8, 0.4) 70%, rgba(6, 6, 8, 0) 100%);
  }

  h3 {
    font-size: 0.98rem;
    line-height: 1.3;
    color: #fff;
    text-shadow: 0 1px 4px rgba(0, 0, 0, 0.7);
    text-align: left;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .install,
  .cancel {
    width: 100%;
    min-height: 2.1rem;
    font-size: 0.87rem;
  }

  .install {
    background: rgba(28, 28, 33, 0.9);
    border-color: rgba(255, 255, 255, 0.22);
    color: #fff;
  }

  .cancel {
    background: rgba(15, 16, 20, 0.55);
    border-color: rgba(255, 255, 255, 0.2);
    color: #fff;
  }

  .progress-row {
    align-self: stretch;
    display: flex;
    justify-content: space-between;
    font-size: 0.82rem;
    color: #fff;
  }

  .star-corner {
    position: absolute;
    top: 0.6em;
    right: 0.6em;
    z-index: 5;
  }

  .star-corner:not(.favorite) {
    opacity: 0;
    transition: opacity 0.15s;
  }

  .card:hover .star-corner,
  .card:focus-within .star-corner {
    opacity: 1;
  }

  .card:hover .cover,
  .card:focus-within .cover,
  .card.installing .cover {
    filter: none;
  }

  .cover-hit {
    position: absolute;
    inset: 0;
    z-index: 1;
    padding: 0;
    border: none;
    border-radius: 0;
    background: transparent;
    cursor: pointer;
  }

  .cover-hit:focus-visible {
    outline-offset: -3px;
  }

  /* Not a button's usual hover color: that would hide the cover under it. */
  .cover-hit:is(:hover, :active):not(:disabled) {
    background: transparent;
  }

  .overlay {
    pointer-events: none;
  }

  .overlay :global(:is(button, .badges)) {
    pointer-events: auto;
  }

  .progress {
    align-self: stretch;
  }

  .card:hover .install,
  .install:hover:not(:disabled) {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }
</style>
