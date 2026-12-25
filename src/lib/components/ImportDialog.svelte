<!-- Taking over the games Heroic and Lutris have installed: pick them, and
they're in the library with their prefixes, settings and play times. -->
<script lang="ts">
  import { untrack } from "svelte";
  import * as m from "#lib/paraglide/messages.js";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import { importGames, listImportableGames } from "#lib/stores/gameImport.ts";
  import { showAllGames } from "#lib/stores/libraryFilter.ts";
  import { refreshRunners, runners, runnersLoaded } from "#lib/stores/runners.ts";
  import type { ImportableGame } from "#lib/types.ts";
  import FirstRunner from "./FirstRunner.svelte";
  import Modal from "./Modal.svelte";

  let { open, onClose }: { open: boolean; onClose: () => void } = $props();

  let games = $state<ImportableGame[] | null>(null);
  let chosen = $state<string[]>([]);
  let busy = $state(false);
  let error = $state<unknown>(null);

  const available = $derived((games ?? []).filter((game) => !game.in_library));
  const present = $derived((games ?? []).length - available.length);
  const all = $derived(available.length > 0 && chosen.length === available.length);
  const fromStore = $derived(available.some((game) => game.store));

  $effect(() => {
    if (open) untrack(load);
  });

  async function load() {
    games = null;
    error = null;
    chosen = [];
    // Nothing else has asked for them yet in an empty library.
    refreshRunners().catch((e) => (error = e));
    try {
      games = await listImportableGames();
      chosen = available.map((game) => game.key);
    } catch (e) {
      error = e;
    }
  }

  async function submit() {
    busy = true;
    error = null;
    try {
      await importGames(chosen);
      showAllGames();
      onClose();
    } catch (e) {
      error = e;
    } finally {
      busy = false;
    }
  }

  const label = (game: ImportableGame) => (game.launcher === "heroic" ? "Heroic" : "Lutris") + (game.store ? ` · ${game.store}` : "");
</script>

<Modal {open} title={m.import_title()} {onClose} closable={!busy}>
  {#if games === null && !error}
    <p class="muted" role="status">{m.import_looking()}</p>
  {:else if games !== null}
    {#if available.length > 0}
      <p class="muted">{m.import_hint()}</p>
      <label class="game all">
        <input
          type="checkbox"
          checked={all}
          indeterminate={!all && chosen.length > 0}
          disabled={busy}
          onchange={() => (chosen = all ? [] : available.map((game) => game.key))}
        >
        <span>{m.import_all({ count: available.length })}</span>
      </label>
      <ul>
        {#each available as game (game.key)}
          <li>
            <label class="game" title={game.exe_path}>
              <input type="checkbox" value={game.key} bind:group={chosen} disabled={busy}>
              <span class="name">{game.name}</span>
              <span class="from">{label(game)}</span>
            </label>
          </li>
        {/each}
      </ul>
      {#if fromStore}
        <p class="muted">{m.import_storeHint()}</p>
      {/if}
      {#if $runnersLoaded && $runners.length === 0}
        <FirstRunner />
      {/if}
    {:else}
      <p class="muted">{present > 0 ? m.import_allThere() : m.import_none()}</p>
    {/if}
  {/if}
  {#if error}
    <p class="error" role="alert">{backendError(error)}</p>
  {/if}
  <div class="actions">
    <button type="button" class="ghost" disabled={busy} onclick={onClose}>{m.common_cancel()}</button>
    {#if available.length > 0}
      <button type="button" class="primary" disabled={busy || chosen.length === 0 || $runners.length === 0} onclick={submit}>
        {busy ? m.import_busy() : m.import_submit({ count: chosen.length })}
      </button>
    {/if}
  </div>
</Modal>

<style>
  p {
    margin: 0 0 0.9rem;
  }

  .muted {
    color: var(--text-muted);
    font-size: 0.93rem;
  }

  .error {
    color: var(--danger);
  }

  ul {
    max-height: min(22rem, 45vh);
    margin: 0 0 0.9rem;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }

  .game {
    display: flex;
    flex-direction: row;
    align-items: center;
    gap: 0.7rem;
    margin: 0;
    padding: 0.45rem 0.5rem;
    border-radius: var(--radius-control);
    color: var(--text);
    cursor: pointer;
  }

  .game:hover {
    background: var(--hover);
  }

  .all {
    border-bottom: 1px solid var(--border);
    border-radius: 0;
    color: var(--text-muted);
  }

  input {
    flex: none;
    width: auto;
    margin: 0;
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .from {
    color: var(--text-muted);
    font-size: 0.82rem;
    white-space: nowrap;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.6rem;
    margin-top: 1.2rem;
  }
</style>
