<!--
  The store installs in one place: the ones running, with their speed and
  time left once the download's size is known, and the ones that failed,
  to try again or dismiss.
-->
<script lang="ts">
  import { attempt } from "#lib/stores/actionError.ts";
  import Download from "@lucide/svelte/icons/download";
  import * as m from "#lib/paraglide/messages.js";
  import { onMount, untrack } from "svelte";
  import type { StoreGame, StoreMaintenance, StorePartialInstall } from "#lib/types.ts";
  import {
    cancelStoreInstall,
    checkStoreUpdates,
    maintainStoreGame,
    dismissStoreInstallError,
    formatBytes,
    getStoreInstallDefaults,
    storeCoverUrl,
    storeGames,
    storeInstallErrors,
    storeInstalls,
    storePartials,
    storeQueue,
    deletePartialInstall,
    refreshPartials,
    storeGameKey,
    storeName,
  } from "#lib/stores/gameStores.ts";
  import { games } from "#lib/stores/games.ts";
  import { storeEntryKey } from "#lib/stores/libraryMeta.ts";
  import { addSample, estimate, formatDuration, type Sample } from "#lib/downloadRate.ts";
  import { backendError, getLocale } from "#lib/i18n/index.svelte.ts";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import GameFallbackIcon from "./GameFallbackIcon.svelte";

  let { onInstallStoreGame }: { onInstallStoreGame: (game: StoreGame) => void } = $props();

  let byKey = $derived(new Map($storeGames.map((game) => [storeEntryKey(game), game])));
  let active = $derived(Object.entries($storeInstalls));
  let failed = $derived(Object.entries($storeInstallErrors).filter(([key]) => !(key in $storeInstalls)));

  // Installed games with a newer version, their downloads aside.
  let updates = $derived($storeGames.filter((game) => game.update_available && !(storeEntryKey(game) in $storeInstalls)));
  let anyInstalled = $derived($storeGames.some((game) => game.game_id !== null));
  let checking = $state(false);
  let checkError = $state<unknown>(null);

  async function check() {
    checking = true;
    checkError = null;
    try {
      await checkStoreUpdates(true);
    } catch (e) {
      checkError = e;
    } finally {
      checking = false;
    }
  }

  function maintain(game: StoreGame, action?: StoreMaintenance) {
    const installed = $games.find((g) => g.id === game.game_id);
    if (installed) maintainStoreGame(installed, action);
  }

  function updateAll() {
    for (const game of updates) maintain(game, "update");
  }

  // Left by installs that were cancelled or failed, by key.
  let partials = $derived(new Map($storePartials.map((partial) => [storeGameKey(partial.store, partial.app_name), partial])));
  let paused = $derived([...partials].filter(([key]) => !(key in $storeInstalls) && !(key in $storeInstallErrors)));
  let deleting = $state<StorePartialInstall | null>(null);
  let deleteError = $state<unknown>(null);

  onMount(() => {
    refreshPartials().catch(() => {});
  });

  function confirmDelete() {
    const partial = deleting;
    deleting = null;
    deleteError = null;
    if (partial) deletePartialInstall(partial).catch((e) => (deleteError = e));
  }

  // Progress samples and download sizes, by key, while this view is open;
  // each progress update adds a sample.
  let samples = $state<Record<string, Sample[]>>({});
  const sizes = $state<Record<string, number | null>>({});

  $effect(() => {
    const now = Date.now();
    const current = active;
    untrack(() => {
      const next: Record<string, Sample[]> = {};
      for (const [key, percent] of current) {
        next[key] = addSample(samples[key] ?? [], { at: now, percent });
      }
      samples = next;
    });
  });

  $effect(() => {
    const keys = active.map(([key]) => key);
    untrack(() => {
      for (const key of keys) {
        const game = byKey.get(key);
        // Of an update only the store knows the size, once it runs.
        if (!game || game.game_id !== null || key in sizes) continue;
        sizes[key] = null;
        getStoreInstallDefaults(game.store, game.app_name)
          .then((defaults) => (sizes[key] = defaults.sizes.download_size))
          .catch(() => {});
      }
    });
  });
</script>

{#snippet thumb(game: StoreGame | undefined)}
  <div class="thumb">
    {#if game && storeCoverUrl(game)}
      <img src={storeCoverUrl(game)} alt="">
    {:else}
      <GameFallbackIcon class="icon fallback" />
    {/if}
  </div>
{/snippet}

{#snippet deleteFiles(partial: StorePartialInstall | undefined)}
  {#if partial}
    <button type="button" class="ghost" onclick={() => (deleting = partial)}>{m.downloads_deleteFiles()}</button>
  {/if}
{/snippet}

{#if anyInstalled}
  <div class="check">
    <button type="button" disabled={checking} onclick={check}>
      {checking ? m.downloads_checking() : m.downloads_checkUpdates()}
    </button>
    {#if checkError}
      <span class="error" role="alert">{backendError(checkError)}</span>
    {/if}
  </div>
{/if}

{#if active.length === 0 && failed.length === 0 && paused.length === 0 && updates.length === 0}
  <div class="empty-state">
    <span class="empty-icon"><Download size="1.5rem" aria-hidden="true" /></span>
    <h3>{m.downloads_empty_title()}</h3>
    <p>{m.downloads_empty_hint()}</p>
  </div>
{/if}

{#if active.length > 0}
  <h2 class="group">{m.downloads_active()}</h2>
  <ul class="downloads">
    {#each active as [key, percent] (key)}
      {const game = $derived(byKey.get(key))}
      {const rate = $derived(estimate(samples[key] ?? [], sizes[key]))}
      <li class="download">
        {@render thumb(game)}
        <div class="info">
          <div class="title-row">
            <span class="name">{game?.title ?? key}</span>
            <span class="muted">{game ? storeName(game.store) : ""}</span>
          </div>
          <div
            class="progress"
            role="progressbar"
            aria-label={m.storeGame_progressLabel({ name: game?.title ?? key })}
            aria-valuemin="0"
            aria-valuemax="100"
            aria-valuenow={Math.floor(percent)}
          >
            <div class="fill" style:width="{percent}%"></div>
          </div>
          <div class="stats">
            {#if $storeQueue.includes(key)}
              <span>{m.storeGame_queued()}</span>
            {:else if percent <= 0}
              <span>{m.downloads_preparing()}</span>
            {:else}
              <span>{m.storeGame_percent({ percent: Math.floor(percent) })}</span>
              {#if rate}
                <span
                  >{m.downloads_speed({
                    speed: formatBytes(rate.bytesPerSecond, getLocale()) ?? "",
                  })}</span
                >
                <span>{m.downloads_remaining({ time: formatDuration(rate.secondsLeft) })}</span>
              {/if}
            {/if}
          </div>
        </div>
        <button type="button" onclick={() => game && attempt(() => cancelStoreInstall(game.store, game.app_name))} disabled={!game}>{m.common_cancel()}</button>
      </li>
    {/each}
  </ul>
{/if}

{#if updates.length > 0}
  <div class="group-row">
    <h2 class="group">{m.downloads_updates()}</h2>
    {#if updates.length > 1}
      <button type="button" class="primary" onclick={updateAll}>{m.downloads_updateAll()}</button>
    {/if}
  </div>
  <ul class="downloads">
    {#each updates as game (storeEntryKey(game))}
      <li class="download">
        {@render thumb(game)}
        <div class="info">
          <span class="name">{game.title}</span>
          <span class="muted">{storeName(game.store)}</span>
        </div>
        <button type="button" onclick={() => maintain(game, "update")}>{m.gameCard_menuUpdate()}</button>
      </li>
    {/each}
  </ul>
{/if}

{#if failed.length > 0}
  <h2 class="group">{m.downloads_failed()}</h2>
  <ul class="downloads">
    {#each failed as [key, error] (key)}
      {const game = $derived(byKey.get(key))}
      <li class="download failed">
        {@render thumb(game)}
        <div class="info">
          <span class="name">{game?.title ?? key}</span>
          <span class="error">{backendError(error)}</span>
        </div>
        {@render deleteFiles(partials.get(key))}
        {#if game}
          <button type="button" class="primary" onclick={() => (game.game_id === null ? onInstallStoreGame(game) : maintain(game))}>
            {m.downloads_retry()}
          </button>
          <button type="button" class="ghost" onclick={() => dismissStoreInstallError(game.store, game.app_name)}>{m.downloads_dismiss()}</button>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

{#if paused.length > 0}
  <h2 class="group">{m.downloads_unfinished()}</h2>
  <ul class="downloads">
    {#each paused as [key, partial] (key)}
      {const game = $derived(byKey.get(key))}
      <li class="download">
        {@render thumb(game)}
        <div class="info">
          <span class="name">{game?.title ?? partial.app_name}</span>
          <span class="muted">{partial.path}</span>
        </div>
        {@render deleteFiles(partial)}
        {#if game}
          <button type="button" class="primary" onclick={() => onInstallStoreGame(game)}>{m.downloads_continue()}</button>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

{#if deleteError}
  <p class="error" role="alert">{backendError(deleteError)}</p>
{/if}

<ConfirmDialog
  open={deleting !== null}
  title={m.downloads_deleteTitle()}
  message={m.downloads_deleteMessage({ path: deleting?.path ?? "" })}
  confirmLabel={m.downloads_deleteFiles()}
  onConfirm={confirmDelete}
  onCancel={() => (deleting = null)}
/>

<style>
  .group {
    margin: 0.5rem 0 0.9rem;
    font-size: 1.05rem;
  }

  .check,
  .group-row {
    display: flex;
    align-items: center;
    gap: 1rem;
  }

  .check {
    margin-bottom: 1.2rem;
  }

  .group-row {
    justify-content: space-between;
    margin-bottom: 0.9rem;
  }

  .group-row .group {
    margin: 0;
  }

  .downloads {
    list-style: none;
    margin: 0 0 2rem;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(34rem, 100%), 1fr));
    gap: 0.8rem;
  }

  .download {
    display: flex;
    align-items: center;
    gap: 1.1rem;
    padding: 0.9rem 1.1rem;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .download.failed {
    border-color: var(--danger-line);
  }

  .thumb {
    flex-shrink: 0;
    width: 3em;
    height: 4.5em;
    border-radius: 6px;
    overflow: hidden;
    background: var(--surface-raised);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .thumb :global(.icon) {
    width: 1.6em;
    height: 1.6em;
  }

  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 0.4em;
  }

  .title-row {
    display: flex;
    align-items: baseline;
    gap: 0.6em;
  }

  .name {
    color: var(--text-strong);
    font-weight: 550;
  }

  .muted,
  .stats {
    color: var(--text-muted);
    font-size: 0.85em;
  }

  .stats {
    display: flex;
    gap: 1em;
  }

  .error {
    color: var(--danger);
    font-size: 0.85em;
    overflow-wrap: anywhere;
  }
</style>
