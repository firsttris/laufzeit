<!-- Whether an Epic or GOG game's saves are synced with its store, and how
the last sync went. Part of the saves box on the game's page. -->
<script lang="ts">
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import * as m from "#lib/paraglide/messages.js";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import { cloudStates, enableCloudSaves, setCloudSaves, syncCloudSaves } from "#lib/stores/cloudSaves.ts";
  import { gameRunState } from "#lib/stores/games.ts";
  import type { CloudSync, Game } from "#lib/types.ts";
  import CloudConflict from "./CloudConflict.svelte";

  let { game }: { game: Game } = $props();

  const store = $derived(game.store?.store === "gog" ? "GOG" : "Epic Games");
  const on = $derived(game.store?.cloud_saves ?? false);
  const sync = $derived($cloudStates[game.id]);
  const busy = $derived(sync?.busy ?? false);
  const active = $derived($gameRunState[game.id]?.running || $gameRunState[game.id]?.initializing);
  let failed = $state<unknown>(null);

  const RESULTS: Record<CloudSync, () => string> = {
    up_to_date: m.cloudSaves_upToDate,
    uploaded: m.cloudSaves_uploaded,
    downloaded: m.cloudSaves_downloaded,
    conflict: m.cloudSaves_conflict,
  };

  async function toggle(event: Event & { currentTarget: HTMLInputElement }) {
    const box = event.currentTarget;
    failed = null;
    try {
      await (box.checked ? enableCloudSaves(game.id) : setCloudSaves(game.id, false));
    } catch (e) {
      failed = e;
    }
    // Still off for a game without cloud saves.
    box.checked = on;
  }
</script>

<div class="cloud">
  <div class="row">
    <label>
      <input type="checkbox" checked={on} disabled={busy || active} onchange={toggle}>
      {m.cloudSaves_sync({ store })}
    </label>
    {#if on}
      <button
        type="button"
        class="icon-btn ghost-icon"
        disabled={busy || active}
        title={m.cloudSaves_now()}
        aria-label={m.cloudSaves_now()}
        onclick={() => syncCloudSaves(game.id)}
      >
        <RefreshCw size="1rem" aria-hidden="true" />
      </button>
    {/if}
  </div>
  {#if failed ?? sync?.error}
    <p class="error" role="alert">{backendError(failed ?? sync?.error)}</p>
  {:else if busy}
    <p role="status">{m.cloudSaves_busy()}</p>
  {:else if sync?.result}
    <p role="status">{RESULTS[sync.result]()}</p>
    {#if sync.result === "conflict" && !active}
      <CloudConflict {game} {store} />
    {/if}
  {:else}
    <p>{m.cloudSaves_hint()}</p>
  {/if}
</div>

<style>
  .cloud {
    margin-top: 0.9rem;
    padding-top: 0.8rem;
    border-top: 1px solid var(--border);
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.4rem;
    min-height: 2rem;
  }

  label {
    display: flex;
    flex-direction: row;
    align-items: center;
    gap: 0.5rem;
    color: var(--text);
    font-size: inherit;
  }

  p {
    margin: 0.2rem 0 0.5rem;
    color: var(--text-muted);
    font-size: 0.87rem;
    overflow-wrap: anywhere;
  }

  .error {
    color: var(--danger);
  }
</style>
