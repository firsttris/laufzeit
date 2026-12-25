<!--
  The runners page: the installed ones as a list like the prefixes, by kind,
  and beside it the releases to download, as the same list. Switching between
  the two keeps everything above them where it is.
-->
<script lang="ts">
  import EllipsisVertical from "@lucide/svelte/icons/ellipsis-vertical";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import ArrowUpToLine from "@lucide/svelte/icons/arrow-up-to-line";
  import Download from "@lucide/svelte/icons/download";
  import { revealItemsInDir } from "@tauri-apps/plugin-opener";
  import * as m from "#lib/paraglide/messages.js";
  import Message from "#lib/components/Message.svelte";
  import { onMount } from "svelte";
  import { loadAll } from "#lib/load.ts";
  import { runners, runnersLoaded, refreshRunners, deleteRunner } from "#lib/stores/runners.ts";
  import { attempt } from "#lib/stores/actionError.ts";
  import { games, refreshGames } from "#lib/stores/games.ts";
  import { isOneOf, loadSetting, saveSetting } from "#lib/persisted.ts";
  import {
    groupByKind,
    latestPlan,
    matchesRunnerFilter,
    matchesRunnerQuery,
    runnerEntries,
    type RunnerEntry,
    type RunnerFilter,
    type RunnerSort,
  } from "#lib/runnerView.ts";
  import type { Game, Runner } from "#lib/types.ts";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import GameNames from "./GameNames.svelte";
  import LatestRunnersDialog from "./LatestRunnersDialog.svelte";
  import Menu from "./Menu.svelte";
  import Modal from "./Modal.svelte";
  import RunnerDownloads from "./RunnerDownloads.svelte";
  import GitHubSettings from "./GitHubSettings.svelte";
  import UmuSettings from "./UmuSettings.svelte";
  import DirectXLayerSettings from "./DirectXLayerSettings.svelte";
  import { backendError } from "#lib/i18n/index.svelte.ts";

  let { onEditGame }: { onEditGame?: (game: Game) => void } = $props();

  const SORTS = ["name", "games"] as const;

  let tab = $state<"installed" | "download">("installed");
  let query = $state("");
  let filter = $state<RunnerFilter>("all");
  let sort = $state<RunnerSort>(loadSetting("runners-sort", "name", isOneOf(...SORTS)));
  let deleting = $state<Runner | null>(null);
  let choosingLatest = $state(false);
  let error = $state<unknown>(null);
  let loadError = $state<unknown>(null);

  $effect(() => saveSetting("runners-sort", sort));

  let entries = $derived(runnerEntries($runners, $games));
  let shown = $derived(entries.filter((e) => matchesRunnerFilter(e, filter) && matchesRunnerQuery(e, query)));
  let groups = $derived(groupByKind(shown, sort));
  // Of all games, whatever the search shows.
  let canChange = $derived(latestPlan(entries, $games, new Set()).changing > 0);
  let filters = $derived([
    ["all", m.prefixManager_filterAll()],
    ["used", m.runnerList_used()],
    ["unused", m.runnerList_unused()],
  ] as const);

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
</header>

<section class="page">
  <div class="list-toolbar">
    <div class="segmented" role="group" aria-label={m.library_runnersHeading()}>
      <button type="button" class={{ active: tab === "installed" }} aria-pressed={tab === "installed"} onclick={() => (tab = "installed")}>
        {m.runnerDownloads_installed()}
      </button>
      <button type="button" class={{ active: tab === "download" }} aria-pressed={tab === "download"} onclick={() => (tab = "download")}>
        <Download size="1rem" aria-hidden="true" />
        {m.runnerDownloads_download()}
      </button>
    </div>
    {#if tab === "installed"}
      <input type="search" bind:value={query} placeholder={m.runnerList_searchPlaceholder()} aria-label={m.runnerList_searchPlaceholder()}>
      <select bind:value={sort} aria-label={m.runnerList_sortLabel()}>
        <option value="name">{m.runnerList_sortName()}</option>
        <option value="games">{m.prefixManager_sortGames()}</option>
      </select>
      <button type="button" class="icon-btn" title={m.runnerList_refresh()} aria-label={m.runnerList_refresh()} onclick={reload}>
        <RefreshCw size="1.05rem" aria-hidden="true" />
      </button>
    {/if}
  </div>

  {#if tab === "download"}
    <RunnerDownloads />
  {:else}
    <div class="chips" role="group" aria-label={m.runnerList_filterLabel()}>
      {#each filters as [value, label] (value)}
        <button type="button" class={["chip", { active: filter === value }]} aria-pressed={filter === value} onclick={() => (filter = value)}>
          {label}
          <span class="count">{entries.filter((e) => matchesRunnerFilter(e, value)).length}</span>
        </button>
      {/each}
      {#if shown.length !== entries.length}
        <span class="shown-count">{m.prefixManager_shownCount({ shown: shown.length, total: entries.length })}</span>
      {/if}
    </div>

    {#if error}
      <p class="error">{backendError(error)}</p>
    {/if}

    {#if loadError}
      <p class="error">{backendError(loadError)}</p>
    {:else if !$runnersLoaded}
      <div class="row-list" aria-busy="true">
        <ul class="rows">
          {#each Array(4).keys() as n (n)}
            <li class="waiting"></li>
          {/each}
        </ul>
      </div>
    {:else}
      <div class="row-list">
        {#each groups as group (group.kind)}
          <h2 class="row-heading">
            {group.kind === "proton" ? "Proton" : "Wine"}
            <span class="count">{group.entries.length}</span>
            {#if group.kind === "proton"}
              <button
                type="button"
                class="small to-latest"
                disabled={!canChange}
                title={canChange ? undefined : m.latestRunners_done()}
                onclick={() => (choosingLatest = true)}
              >
                <ArrowUpToLine size="0.95rem" aria-hidden="true" />
                {m.latestRunners_button()}
              </button>
            {/if}
          </h2>
          <ul class="rows">
            {#each group.entries as entry (entry.runner.id)}
              {@render row(entry)}
            {/each}
          </ul>
        {:else}
          <p class="hint">{$runners.length === 0 ? m.runnerList_empty() : m.runnerList_noMatch()}</p>
        {/each}
      </div>
    {/if}
  {/if}
</section>

{#snippet row({ runner, games }: RunnerEntry)}
  <li>
    <span class="main" title={runner.path}>{runner.name}</span>
    <div class="used"><GameNames {games} {onEditGame} /></div>
    <div class="row-actions">
      <Menu label="{m.prefixManager_moreActions()}: {runner.name}" triggerClass="icon-btn ghost-icon">
        {#snippet trigger()}
          <EllipsisVertical size="1.1rem" aria-hidden="true" />
        {/snippet}
        {#snippet items(close)}
          <button
            type="button"
            role="menuitem"
            onclick={() => {
              close();
              attempt(() => revealItemsInDir(runner.path));
            }}
          >
            <FolderOpen size="1rem" aria-hidden="true" />
            {m.prefixManager_showFolder()}
          </button>
          <div role="separator"></div>
          <button
            type="button"
            role="menuitem"
            class="danger"
            disabled={games.length > 0}
            title={games.length > 0 ? m.runnerList_deleteInUse() : undefined}
            onclick={() => {
              close();
              deleting = runner;
            }}
          >
            <Trash2 size="1rem" aria-hidden="true" />
            {m.runnerList_delete()}
          </button>
        {/snippet}
      </Menu>
    </div>
  </li>
{/snippet}

{#if tab === "installed"}
  <section class="tools-section">
    <h2>{m.runnerList_toolsHeading()}</h2>
    <div class="columns tools">
      <DirectXLayerSettings />
      <UmuSettings />
      <GitHubSettings />
    </div>
  </section>
{/if}

<Modal open={choosingLatest} title={m.latestRunners_button()} onClose={() => (choosingLatest = false)}>
  <LatestRunnersDialog {entries} onClose={() => (choosingLatest = false)} />
</Modal>

<ConfirmDialog
  open={deleting !== null}
  title={m.runnerList_deleteConfirmTitle()}
  message={m.runnerList_deleteConfirmMessage({ name: deleting?.name ?? "" })}
  confirmLabel={m.runnerList_delete()}
  onConfirm={confirmDelete}
  onCancel={() => (deleting = null)}
/>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  .tools-section {
    margin-top: 2.2rem;
  }

  .tools-section h2 {
    margin-bottom: 0.9rem;
    font-size: 1.05rem;
  }

  .row-heading {
    align-items: center;
  }

  .to-latest {
    margin-left: auto;
  }

  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 2fr) auto;
  }

  .used {
    min-width: 0;
    color: var(--text-muted);
  }

  .hint {
    color: var(--text-muted);
    font-size: 0.87rem;
  }

  .error {
    color: var(--danger);
    font-size: 0.9rem;
  }
</style>
