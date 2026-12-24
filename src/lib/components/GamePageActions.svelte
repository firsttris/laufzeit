<!-- An installed game's buttons on its page: play or stop, edit, and the ⋮ menu with the rest. -->
<script lang="ts">
  import { attempt } from "#lib/stores/actionError.ts";
  import * as m from "#lib/paraglide/messages.js";
  import EllipsisVertical from "@lucide/svelte/icons/ellipsis-vertical";
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import Download from "@lucide/svelte/icons/download";
  import Pencil from "@lucide/svelte/icons/pencil";
  import Play from "@lucide/svelte/icons/play";
  import Square from "@lucide/svelte/icons/square";
  import X from "@lucide/svelte/icons/x";
  import type { Game } from "#lib/types.ts";
  import { cancelLaunch, killGame, launchGame, type GameRunState } from "#lib/stores/games.ts";
  import { cancelStoreInstall, maintainStoreGame, storeInstalls, storeQueue, storeUpdates } from "#lib/stores/gameStores.ts";
  import GameActionsMenu from "./GameActionsMenu.svelte";
  import GameItemNotices from "./GameItemNotices.svelte";
  import { GameItem } from "./gameItem.svelte";

  let {
    game,
    runState,
    inSteam,
    onEdit,
    onEditArtwork,
    onExportToSteam,
    onRemoveFromSteam,
    onRemove,
  }: {
    game: Game;
    runState?: GameRunState;
    inSteam: boolean;
    onEdit: () => void;
    onEditArtwork: () => void;
    onExportToSteam: () => void;
    onRemoveFromSteam: () => void;
    onRemove: () => void;
  } = $props();

  const item = new GameItem(() => game);

  // Its update or repair, while one runs.
  let progress = $derived(item.storeKey ? $storeInstalls[item.storeKey] : undefined);

  // Play, cancel and stop take each other's place: so does the focus.
  let actions: HTMLElement;
  let phase = $derived(runState?.running ? "running" : runState?.initializing ? "initializing" : "idle");
  let hadFocus = false;
  $effect.pre(() => {
    void phase;
    hadFocus = actions?.querySelector(".main") === document.activeElement;
  });
  $effect(() => {
    void phase;
    if (hadFocus) actions.querySelector<HTMLElement>(".main")?.focus({ preventScroll: true });
  });
</script>

<div class="actions" bind:this={actions}>
  {#if runState?.running}
    <button type="button" class="danger main" onclick={() => attempt(() => killGame(game.id))}>
      <Square size="1rem" fill="currentColor" aria-hidden="true" />
      {m.details_stop()}
    </button>
  {:else if runState?.initializing}
    <button type="button" class="main" title={m.gameCard_playCancel()} onclick={() => attempt(() => cancelLaunch(game.id))}>
      <span class="spin"><LoaderCircle size="1.1rem" aria-hidden="true" /></span>
      {m.gameCard_initializing()}
      <X size="1.05rem" aria-hidden="true" />
    </button>
  {:else}
    <button type="button" class="primary main" onclick={() => launchGame(game.id)}>
      <Play size="1.05rem" fill="currentColor" aria-hidden="true" />
      {m.details_play()}
    </button>
  {/if}
  {#if progress === undefined && $storeUpdates.has(game.id)}
    <button type="button" class="tall" onclick={() => maintainStoreGame(game, "update")}>
      <Download size="1rem" aria-hidden="true" />
      {m.gameCard_menuUpdate()}
    </button>
  {/if}
  <button type="button" class="tall" onclick={onEdit}>
    <Pencil size="1rem" aria-hidden="true" />
    {m.details_edit()}
  </button>
  <GameActionsMenu
    {item}
    {inSteam}
    label={m.gameCard_moreOptions()}
    triggerClass="icon-btn tall"
    {onEdit}
    {onEditArtwork}
    {onExportToSteam}
    {onRemoveFromSteam}
  >
    {#snippet trigger()}
      <EllipsisVertical size="1.15rem" aria-hidden="true" />
    {/snippet}
  </GameActionsMenu>
</div>

{#if progress !== undefined && item.storeKey}
  <div class="updating">
    <span>{$storeQueue.includes(item.storeKey) ? m.storeGame_queued() : m.storeGame_updating({ percent: Math.floor(progress) })}</span>
    <div
      class="progress"
      role="progressbar"
      aria-label={m.storeGame_progressLabel({ name: game.name })}
      aria-valuemin="0"
      aria-valuemax="100"
      aria-valuenow={Math.floor(progress)}
    >
      <div class="fill" style:width="{progress}%"></div>
    </div>
    <button type="button" onclick={() => game.store && attempt(() => cancelStoreInstall(game.store!.store, game.store!.app_name))}>
      {m.common_cancel()}
    </button>
  </div>
{/if}

<GameItemNotices {game} {item} {runState} {inSteam} inline {onRemove} />

<style>
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
  }

  .main {
    min-width: 10rem;
    min-height: 2.9rem;
    font-size: 1.05rem;
  }

  .tall,
  .actions :global(.icon-btn.tall) {
    min-height: 2.9rem;
  }

  .actions :global(.icon-btn.tall) {
    width: 2.9rem;
  }

  .updating {
    display: flex;
    align-items: center;
    gap: 0.9rem;
    width: min(26rem, 100%);
    margin-top: 0.9rem;
    white-space: nowrap;
  }

  .updating .progress {
    flex: 1;
    min-width: 4rem;
  }

  .spin {
    display: inline-flex;
    animation: spin 0.9s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
