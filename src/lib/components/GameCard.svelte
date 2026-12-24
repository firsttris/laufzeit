<script lang="ts">
  import { attempt } from "#lib/stores/actionError.ts";
  import Square from "@lucide/svelte/icons/square";
  import X from "@lucide/svelte/icons/x";
  import Play from "@lucide/svelte/icons/play";
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import EllipsisVertical from "@lucide/svelte/icons/ellipsis-vertical";
  import * as m from "#lib/paraglide/messages.js";
  import type { Compatibility, Game } from "#lib/types.ts";
  import { cancelLaunch, killGame, launchGame, type GameRunState } from "#lib/stores/games.ts";
  import { exeIconUrl } from "#lib/stores/steamgriddb.ts";
  import { storeInstalls, storeName, storeUpdates } from "#lib/stores/gameStores.ts";
  import type { GameTest } from "#lib/stores/libraryMeta.ts";
  import GameActionsMenu from "./GameActionsMenu.svelte";
  import TestDot from "./TestDot.svelte";
  import CompatBadges from "./CompatBadges.svelte";
  import FavoriteStar from "./FavoriteStar.svelte";
  import GameFallbackIcon from "./GameFallbackIcon.svelte";
  import GameItemNotices from "./GameItemNotices.svelte";
  import { GameItem } from "./gameItem.svelte";

  let {
    game,
    runState,
    inSteam,
    onEdit,
    onEditArtwork,
    onRemove,
    onExportToSteam,
    onRemoveFromSteam,
    onShowNotes,
    favorite,
    compat,
    onToggleFavorite,
    onOpenDetails,
    test,
  }: {
    game: Game;
    runState?: GameRunState;
    inSteam: boolean;
    onEdit: () => void;
    onEditArtwork: () => void;
    onRemove: () => void;
    onExportToSteam: () => void;
    onRemoveFromSteam: () => void;
    onShowNotes: () => void;
    favorite: boolean;
    compat?: Compatibility;
    onToggleFavorite: () => void;
    onOpenDetails: () => void;
    test: GameTest | null;
  } = $props();

  const item = new GameItem(() => game);
</script>

<article
  class="card"
  class:running={runState?.running}
  oncontextmenu={(e) => {
    e.preventDefault();
    onOpenDetails();
  }}
>
  <div class="cover-wrap">
    <button type="button" class="cover-hit" aria-label={m.details_openFor({ name: game.name })} title={game.name} onclick={onOpenDetails}></button>
    {#if item.coverSrc}
      <img class="cover" src={item.coverSrc} alt="" loading="lazy" decoding="async">
    {:else}
      <div class="cover placeholder">
        {#if game.icon}
          <img class="icon" src={exeIconUrl(game)} alt="">
        {:else}
          <GameFallbackIcon class="icon fallback" />
        {/if}
      </div>
    {/if}

    {#if runState?.running}
      <span class="status-badge running"><span class="dot"></span>{m.gameCard_running()}</span>
    {:else if runState?.initializing}
      <span class="status-badge init"><span class="dot"></span>{m.gameCard_initializing()}</span>
    {:else if test}
      <span class="test-corner"><TestDot {test} onImage /></span>
    {/if}

    <div class="menu-corner" class:favorite>
      <FavoriteStar {favorite} onToggle={onToggleFavorite} onImage />
      <GameActionsMenu
        {item}
        {inSteam}
        label={m.gameCard_moreOptions()}
        triggerClass="icon-btn on-image menu-trigger"
        {onEdit}
        {onEditArtwork}
        {onExportToSteam}
        {onRemoveFromSteam}
        onShowNotes={game.notes ? onShowNotes : undefined}
      >
        {#snippet trigger()}
          <EllipsisVertical size="1.1rem" aria-hidden="true" />
        {/snippet}
      </GameActionsMenu>
    </div>

    <div class="overlay">
      <h3 title={game.name}>{game.name}</h3>
      <CompatBadges {compat} />
      <div class="bottom-row">
        <div class="pills">
          {#if item.storeKey && item.storeKey in $storeInstalls}
            <span class="pill update">{m.storeGame_updating({ percent: Math.floor($storeInstalls[item.storeKey] ?? 0) })}</span>
          {:else if $storeUpdates.has(game.id)}
            <span class="pill update">{m.storeGame_updateAvailable()}</span>
          {/if}
          {#if game.store}
            <span class="pill">{storeName(game.store.store)}</span>
          {/if}
          <span class="pill runner" title={game.runner_id}>{game.runner_id}</span>
        </div>

        <button
          type="button"
          class="play-btn"
          class:running={runState?.running}
          onclick={() => attempt(() => (runState?.running ? killGame(game.id) : runState?.initializing ? cancelLaunch(game.id) : launchGame(game.id)))}
          class:starting={runState?.initializing}
          aria-label={runState?.running ? m.gameCard_playKill() : runState?.initializing ? m.gameCard_playCancel() : m.gameCard_playStart()}
          title={runState?.running ? m.gameCard_playKill() : runState?.initializing ? m.gameCard_playCancel() : m.gameCard_playStart()}
        >
          {#if runState?.initializing}
            <span class="spin"><LoaderCircle size="1.25rem" aria-hidden="true" /></span>
            <span class="cancel"><X size="1.25rem" aria-hidden="true" /></span>
          {:else if runState?.running}
            <Square size="1rem" fill="currentColor" aria-hidden="true" />
          {:else}
            <Play size="1.15rem" fill="currentColor" aria-hidden="true" />
          {/if}
        </button>
      </div>
    </div>
  </div>

  <GameItemNotices {game} {item} {runState} {inSteam} {onRemove} />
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

  .card.running .cover-wrap {
    outline: 2px solid var(--success);
    outline-offset: -2px;
  }

  .cover {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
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
    object-fit: contain;
    image-rendering: -webkit-optimize-contrast;
  }

  .status-badge {
    position: absolute;
    top: 0.6em;
    left: 0.6em;
    display: flex;
    align-items: center;
    gap: 0.4em;
    font-size: 0.72em;
    font-weight: 600;
    padding: 0.3em 0.65em;
    border-radius: 999px;
  }

  .test-corner {
    position: absolute;
    top: 0.6em;
    left: 0.6em;
    z-index: 2;
    display: flex;
  }

  /* No backdrop blur on the cards: one per pill and button over a
     thousand covers makes scrolling stutter. Tints sit on a dark base
     instead, so they still read on bright cover art. */
  .status-badge.running {
    background: rgba(10, 18, 14, 0.86);
    color: var(--success);
    border: 1px solid var(--success-line);
  }

  .status-badge.init {
    background: rgba(12, 12, 15, 0.86);
    color: #fff;
    border: 1px solid rgba(255, 255, 255, 0.25);
  }

  .dot {
    width: 0.5em;
    height: 0.5em;
    border-radius: 50%;
    background: currentColor;
  }

  .status-badge.running .dot {
    animation: pulse 1.4s ease-in-out infinite;
  }

  @keyframes pulse {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0.35;
    }
  }

  /* Bottom overlay: sits on top of the cover art, scrim fades from
     near-opaque at the bottom (where text/buttons live) to fully
     transparent, so it works on both bright and dark cover art. */
  .overlay {
    position: absolute;
    inset: auto 0 0 0;
    z-index: 2;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    padding: 3.2rem 0.75rem 0.7rem;
    background: linear-gradient(to top, rgba(6, 6, 8, 0.95) 0%, rgba(6, 6, 8, 0.8) 40%, rgba(6, 6, 8, 0.4) 70%, rgba(6, 6, 8, 0) 100%);
  }

  h3 {
    text-align: left;
    font-size: 0.98rem;
    line-height: 1.3;
    color: #fff;
    text-shadow: 0 1px 4px rgba(0, 0, 0, 0.7);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  /* Icon buttons need their own dark translucent background here since
     they float directly on cover art instead of a themed surface. */
  .menu-corner :global(.icon-btn.on-image) {
    background: rgba(12, 12, 15, 0.72);
    border-color: transparent;
    color: #fff;
  }

  .menu-corner :global(.icon-btn.on-image:hover:not(:disabled)) {
    background: rgba(12, 12, 15, 0.9);
    color: #fff;
  }

  .menu-corner {
    position: absolute;
    top: 0.6em;
    right: 0.6em;
    z-index: 5;
    display: flex;
    /* The star outermost: it stays when the menu is hidden. */
    flex-direction: row-reverse;
    gap: 0.3em;
  }

  /* The whole cover opens the details; the overlay's text lets clicks
     through to it, its buttons don't. */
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

  /* The star of a favorite always shows; the other star and the menu only on the card that's pointed
     at, so the covers stay clear. A touch screen has no pointing: there they always show. */
  @media (hover: hover) {
    .menu-corner :global(:is(.star:not(.on), .menu-trigger[aria-expanded="false"])) {
      opacity: 0;
      transition: opacity 0.12s;
    }

    .card:hover .menu-corner :global(button),
    .card:focus-within .menu-corner :global(button) {
      opacity: 1;
    }
  }

  .pills {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    gap: 0.3em;
    min-width: 0;
  }

  .pill {
    max-width: 100%;
    overflow: hidden;
    padding: 0.1em 0.55em;
    border: 1px solid rgba(255, 255, 255, 0.18);
    border-radius: var(--radius-item);
    background: rgba(255, 255, 255, 0.14);
    color: #fff;
    font-size: 0.76rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Only on the card that's pointed at; the list and the game's page always say it. */
  .pill.runner {
    display: none;
  }

  .card:is(:hover, :focus-within) .pill.runner {
    display: block;
  }

  .pill.update {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--on-accent);
  }

  .bottom-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
    min-height: 2.6rem;
  }

  /* Play/stop control: a translucent glass circle, not a solid CTA bar,
     so the cover art still shows through underneath it. */
  .play-btn {
    flex-shrink: 0;
    width: 2.6rem;
    min-height: 2.6rem;
    margin-left: auto;
    padding: 0;
    border-radius: 50%;
    background: rgba(20, 20, 24, 0.7);
    border: 1px solid rgba(255, 255, 255, 0.35);
    color: #fff;
  }

  .play-btn:hover:not(:disabled) {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }

  .play-btn.running {
    background: var(--danger-fill);
    border-color: var(--danger-fill);
  }

  .play-btn.running:hover:not(:disabled) {
    background: var(--danger-fill-hover);
    border-color: var(--danger-fill-hover);
    color: #fff;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .spin {
    display: inline-flex;
    animation: spin 0.9s linear infinite;
  }

  /* Starting: pointed at, the button offers to cancel. */
  .cancel,
  .starting:is(:hover, :focus-visible) .spin {
    display: none;
  }

  .starting:is(:hover, :focus-visible) .cancel {
    display: inline-flex;
  }
</style>
