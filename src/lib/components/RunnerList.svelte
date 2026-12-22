<script lang="ts">
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import Download from "@lucide/svelte/icons/download";
  import * as m from "#lib/paraglide/messages.js";
  import Message from "#lib/components/Message.svelte";
  import { onMount } from "svelte";
  import { loadAll } from "#lib/load.ts";
  import { runners, refreshRunners, deleteRunner } from "#lib/stores/runners.ts";
  import { games, refreshGames } from "#lib/stores/games.ts";
  import type { Runner } from "#lib/types.ts";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import Modal from "./Modal.svelte";
  import RunnerDownloads from "./RunnerDownloads.svelte";
  import GitHubSettings from "./GitHubSettings.svelte";
  import UmuSettings from "./UmuSettings.svelte";
  import DirectXLayerSettings from "./DirectXLayerSettings.svelte";
  import { backendError } from "#lib/i18n/index.svelte.ts";

  let showDownloads = $state(false);
  let deleting = $state<Runner | null>(null);
  let error = $state<unknown>(null);
  let loadError = $state<unknown>(null);

  // How many games use each runner. The library may not have been loaded
  // yet when this view opens first, hence the refresh below.
  let usage = $derived(
    $games.reduce<Record<string, number>>((counts, game) => {
      counts[game.runner_id] = (counts[game.runner_id] ?? 0) + 1;
      return counts;
    }, {}),
  );

  function usageLabel(count: number): string {
    if (count === 0) return m.runnerList_unused();
    return m.runnerList_usedByCount({ count });
  }

  async function confirmDelete() {
    const runner = deleting;
    deleting = null;
    if (!runner) return;
    error = null;
    try {
      await deleteRunner(runner.id);
    } catch (e) {
      error = e;
    }
  }

  function reload() {
    refreshRunners()
      .then(() => (loadError = null))
      .catch((e) => (loadError = e));
  }

  onMount(() => {
    loadAll(refreshRunners(), refreshGames()).catch((e) => (loadError = e));
  });
</script>

{#snippet proton()}
  <strong>Proton</strong>
{/snippet}
{#snippet wine()}
  <strong>Wine</strong>
{/snippet}

<header class="page-header">
  <div>
    <h1>{m.library_runnersHeading()}</h1>
    <p class="subtitle"><Message message={m.runnerList_explainer} parts={{ proton, wine }} /></p>
  </div>
  <div class="actions">
    <button type="button" onclick={reload}><RefreshCw size="1.05em" aria-hidden="true" />{m.runnerList_refresh()}</button>
    <button type="button" class="primary" onclick={() => (showDownloads = true)}>
      <Download size="1.05em" aria-hidden="true" />
      {m.runnerList_downloadRunner()}
    </button>
  </div>
</header>

<section>
  <h2>{m.runnerList_heading()}</h2>
  {#if loadError}
    <p class="error">{backendError(loadError)}</p>
  {:else if $runners.length === 0}
    <p class="hint">{m.runnerList_empty()}</p>
  {:else}
    <ul>
      {#each $runners as runner (runner.id)}
        {@const count = usage[runner.id] ?? 0}
        <li>
          <div class="info">
            <span class="name" title={runner.name}>{runner.name}</span>
            <span class="usage">{usageLabel(count)}</span>
          </div>
          <span class="badge">{runner.kind === "proton" ? "Proton" : "Wine"}</span>
          {#if count === 0}
            <button
              type="button"
              class="icon-btn ghost-icon"
              title={m.runnerList_delete()}
              aria-label="{m.runnerList_delete()}: {runner.name}"
              onclick={() => (deleting = runner)}
            >
              <Trash2 size="1.05rem" aria-hidden="true" />
            </button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if error}
    <p class="error">{backendError(error)}</p>
  {/if}
</section>

<section>
  <h2>{m.runnerList_toolsHeading()}</h2>
  <div class="columns tools">
    <DirectXLayerSettings />
    <UmuSettings />
    <GitHubSettings />
  </div>
</section>

<ConfirmDialog
  open={deleting !== null}
  title={m.runnerList_deleteConfirmTitle()}
  message={m.runnerList_deleteConfirmMessage({ name: deleting?.name ?? "" })}
  confirmLabel={m.runnerList_delete()}
  onConfirm={confirmDelete}
  onCancel={() => (deleting = null)}
/>

<Modal open={showDownloads} title={m.runnerList_downloadRunner()} onClose={() => (showDownloads = false)}>
  <RunnerDownloads />
</Modal>

<style>
  section + section {
    margin-top: 2.2rem;
  }

  h2 {
    margin-bottom: 0.9rem;
    font-size: 1.05rem;
  }

  .actions {
    display: flex;
    flex-shrink: 0;
    gap: 0.6rem;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(24rem, 100%), 1fr));
    gap: 0.7rem;
  }

  li {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    min-height: 4rem;
    padding: 0.7rem 0.7rem 0.7rem 1.1rem;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
  }

  .info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .name {
    overflow: hidden;
    color: var(--text-strong);
    font-weight: 550;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .usage,
  .hint {
    color: var(--text-muted);
    font-size: 0.87rem;
  }

  .error {
    margin-top: 0.8rem;
    color: var(--danger);
    font-size: 0.9rem;
  }
</style>
