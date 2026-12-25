<!-- What went wrong without a place on the page for it: the last click's
error, and a game that failed to start while its card or page isn't shown. -->
<script lang="ts">
  import X from "@lucide/svelte/icons/x";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import * as m from "#lib/paraglide/messages.js";
  import { actionError } from "#lib/stores/actionError.ts";
  import { failedLaunch, gameRunState, games } from "#lib/stores/games.ts";
  import { gameKey } from "#lib/stores/libraryMeta.ts";

  let {
    showsError,
    onOpenGame,
  }: {
    // Whether the page shown says itself why this game didn't start.
    showsError: (key: string) => boolean;
    onOpenGame: (key: string) => void;
  } = $props();

  const game = $derived($games.find(({ id }) => id === $failedLaunch));
  const launchError = $derived(game && $gameRunState[game.id]?.error);
  const seen = $derived(game !== undefined && showsError(gameKey(game)));

  // Or it would come back on the next page.
  $effect(() => {
    if (seen) $failedLaunch = null;
  });
</script>

{#snippet close(action: () => void)}
  <button type="button" class="icon-btn ghost-icon" aria-label={m.common_close()} onclick={action}>
    <X size="1.05rem" aria-hidden="true" />
  </button>
{/snippet}

<div class="toasts">
  {#if game && launchError && !seen}
    <div class="toast" role="alert">
      <span><strong>{game.name}</strong><br>{backendError(launchError)}</span>
      <button type="button" class="small" onclick={() => onOpenGame(gameKey(game))}>{m.toasts_showGame()}</button>
      {@render close(() => ($failedLaunch = null))}
    </div>
  {/if}
  {#if $actionError}
    <div class="toast" role="alert">
      <span>{backendError($actionError)}</span>
      {@render close(() => ($actionError = null))}
    </div>
  {/if}
</div>

<style>
  .toasts {
    position: fixed;
    right: 1.5rem;
    bottom: 1.5rem;
    z-index: 200;
    max-width: 32rem;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 0.6rem;
  }

  /* Above the line that says what the controller's buttons do. */
  :global(.big-picture) .toasts {
    bottom: 3.6rem;
  }

  .toast {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.6rem 0.7rem 0.6rem 1.1rem;
    border: 1px solid var(--danger-line);
    border-radius: 10px;
    background: var(--popover);
    color: var(--danger);
    box-shadow: var(--shadow-lg);
  }

  .toast button {
    flex: none;
  }
</style>
