<script lang="ts">
  import { attempt } from "#lib/stores/actionError.ts";
  import Play from "@lucide/svelte/icons/play";
  import EllipsisVertical from "@lucide/svelte/icons/ellipsis-vertical";
  import * as m from "#lib/paraglide/messages.js";
  import type { Compatibility, Game } from "#lib/types.ts";
  import { cancelLaunch, killGame, launchGame, type GameRunState } from "#lib/stores/games.ts";
  import { exeIconUrl } from "#lib/stores/steamgriddb.ts";
  import { storeInstalls, storeName, storeUpdates } from "#lib/stores/gameStores.ts";
  import type { GameTest } from "#lib/stores/libraryMeta.ts";
  import GameActionsMenu from "./GameActionsMenu.svelte";
  import TestDot from "./TestDot.svelte";
  import GameFallbackIcon from "./GameFallbackIcon.svelte";
  import CompatBadges from "./CompatBadges.svelte";
  import FavoriteStar from "./FavoriteStar.svelte";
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

<div
  class={["row", { running: runState?.running }]}
  role="group"
  aria-label={game.name}
  oncontextmenu={(e) => {
    e.preventDefault();
    onOpenDetails();
  }}
>
  <div class="thumb">
    {#if item.coverSrc}
      <img class="cover" src={item.coverSrc} alt="" loading="lazy" decoding="async">
    {:else if game.icon}
      <img class="icon" src={exeIconUrl(game)} alt="">
    {:else}
      <GameFallbackIcon class="icon fallback" />
    {/if}
  </div>

  <FavoriteStar {favorite} onToggle={onToggleFavorite} />
  <div class="meta">
    <span class="name-line">
      {#if test}
        <TestDot {test} />
      {/if}
      <button type="button" class="name" title={m.details_open()} onclick={onOpenDetails}>{game.name}</button>
    </span>
    <span class="runner">{game.store ? `${storeName(game.store.store)} · ` : ""}{game.runner_id}</span>
    <CompatBadges {compat} />
  </div>

  <div class="status">
    {#if runState?.running}
      <span class="status-badge running"><span class="dot"></span>{m.gameCard_running()}</span>
    {:else if runState?.initializing}
      <span class="status-badge init"><span class="dot"></span>{m.gameCard_initializing()}</span>
    {:else if runState?.error}
      <span class="status-badge error">{m.gameCard_error()}</span>
    {:else if item.storeKey && item.storeKey in $storeInstalls}
      <span class="status-badge update">{m.storeGame_updating({ percent: Math.floor($storeInstalls[item.storeKey] ?? 0) })}</span>
    {:else if $storeUpdates.has(game.id)}
      <span class="status-badge update">{m.storeGame_updateAvailable()}</span>
    {/if}
  </div>

  <div class="row-actions">
    {#if runState?.running}
      <button type="button" class="kill-sm" onclick={() => attempt(() => killGame(game.id))}>{m.gameCard_kill()}</button>
    {:else if runState?.initializing}
      <button type="button" class="start-sm" title={m.gameCard_playCancel()} onclick={() => attempt(() => cancelLaunch(game.id))}>{m.common_cancel()}</button>
    {:else}
      <button type="button" class="primary start-sm" onclick={() => launchGame(game.id)}>
        <Play size="0.9rem" fill="currentColor" aria-hidden="true" />
        {m.gameCard_start()}
      </button>
    {/if}
    <GameActionsMenu
      {item}
      {inSteam}
      label={m.gameCard_moreOptions()}
      triggerClass="icon-btn ghost-icon"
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
</div>

<GameItemNotices {game} {item} {runState} {inSteam} inline {onRemove} />

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 1rem;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 0.55rem 0.9rem 0.55rem 0.7rem;
    content-visibility: auto;
    contain-intrinsic-size: auto 4rem;
    overflow-clip-margin: 1rem;
  }

  .row:hover {
    border-color: var(--border-strong);
  }

  .row.running {
    border-color: var(--success);
    box-shadow: 0 0 0 1px var(--success);
  }

  .thumb {
    flex-shrink: 0;
    width: 2.8em;
    height: 2.8em;
    border-radius: 6px;
    overflow: hidden;
    background: var(--surface-raised);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .thumb .cover {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .thumb :global(.icon) {
    width: 1.7em;
    height: 1.7em;
    object-fit: contain;
  }

  .name-line {
    display: flex;
    align-items: center;
    gap: 0.4em;
    min-width: 6rem;
  }

  .meta {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 0.8rem;
  }

  .name {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .runner {
    flex-shrink: 1000;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.84rem;
    color: var(--text-muted);
  }

  .status {
    flex-shrink: 0;
  }

  .status-badge {
    display: inline-flex;
    align-items: center;
    gap: 0.4em;
    font-size: 0.72em;
    font-weight: 600;
    padding: 0.3em 0.65em;
    border-radius: 999px;
  }

  .status-badge.running {
    background: var(--success-bg);
    color: var(--success);
  }

  .status-badge.update {
    background: var(--accent);
    color: var(--on-accent);
  }

  .status-badge.init {
    background: var(--active);
    color: var(--text-strong);
  }

  .status-badge.error {
    background: var(--danger-bg);
    color: var(--danger);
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

  .row-actions {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 0.4em;
  }

  .start-sm,
  .kill-sm {
    min-height: 2.1rem;
    white-space: nowrap;
  }

  .kill-sm {
    background: var(--danger-bg);
    border-color: transparent;
    color: var(--danger);
  }

  .kill-sm:hover:not(:disabled) {
    border-color: var(--danger);
  }

  button.name {
    display: block;
    min-height: 0;
    padding: 0;
    border: none;
    background: none;
    border-radius: 4px;
    text-align: left;
    font: inherit;
    font-weight: 550;
    color: var(--text-strong);
  }

  button.name:hover {
    background: none;
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .meta :global(.badges) {
    flex-wrap: nowrap;
    flex-shrink: 0;
  }
</style>
