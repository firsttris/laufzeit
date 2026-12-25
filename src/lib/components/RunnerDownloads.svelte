<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import {
    runners,
    runnerSources,
    refreshRunnerSources,
    runnerReleases,
    refreshRunnerReleases,
    runnerDownloadState,
    downloadRunner,
    initRunnerDownloadEvents,
  } from "#lib/stores/runners.ts";
  import { backendError, getLocale } from "#lib/i18n/index.svelte.ts";

  let loading = $state(true);
  let loadError = $state<unknown>(null);
  let selectedSource = $state("");
  let releases = $derived($runnerReleases[selectedSource] ?? []);

  onMount(async () => {
    initRunnerDownloadEvents();
    try {
      await refreshRunnerSources();
    } catch (e) {
      loadError = e;
      loading = false;
      return;
    }
    const first = $runnerSources[0]?.id;
    if (first) {
      await selectSource(first);
    } else {
      loading = false;
    }
  });

  async function selectSource(id: string): Promise<void> {
    if (id === selectedSource) return;
    selectedSource = id;
    loading = true;
    loadError = null;
    try {
      await refreshRunnerReleases(id);
    } catch (e) {
      // Only for the tab still shown: an earlier one's failure is no news.
      if (id === selectedSource) loadError = e;
    } finally {
      if (id === selectedSource) loading = false;
    }
  }

  function isInstalled(tag: string): boolean {
    return $runners.some((r) => r.id === tag);
  }

  function formatSize(bytes: number): string {
    return `${(bytes / 1024 / 1024).toFixed(0)} MB`;
  }

  function formatDate(iso: string): string {
    return new Date(iso).toLocaleDateString(getLocale(), {
      year: "numeric",
      month: "short",
      day: "numeric",
    });
  }
</script>

<div class="chips" role="tablist">
  {#each $runnerSources as source (source.id)}
    <button
      type="button"
      role="tab"
      aria-selected={source.id === selectedSource}
      class={["chip", { active: source.id === selectedSource }]}
      onclick={() => selectSource(source.id)}
    >
      {source.label}
    </button>
  {/each}
</div>

{#if loadError}
  <p class="error">{backendError(loadError)}</p>
{:else if loading}
  <div class="row-list" role="status" aria-label={m.runnerDownloads_loading()}>
    <ul class="rows">
      {#each Array(10).keys() as n (n)}
        <li class="waiting"></li>
      {/each}
    </ul>
  </div>
{:else if releases.length === 0}
  <p class="hint">{m.runnerDownloads_noReleases()}</p>
{:else}
  <div class="row-list">
    <ul class="rows">
      {#each releases as release (release.tag)}
        {const state = $derived($runnerDownloadState[release.tag])}
        {const problem = $derived(state?.error ? backendError(state.error) : release.withdrawn ? m.runnerDownloads_withdrawn() : null)}
        {const percent = $derived(state?.total ? Math.min(100, Math.floor((state.downloaded / state.total) * 100)) : undefined)}
        <li>
          <span class="main" title={release.name}>{release.name}</span>
          <span class={["note", { error: problem }]} title={problem} role={state?.error ? "alert" : undefined}>
            {#if problem}
              {problem}
            {:else if release.prerelease}
              <span class="badge">{m.runnerDownloads_prerelease()}</span>
            {/if}
          </span>
          <span class="meta">{formatDate(release.published_at)}</span>
          <span class="meta size">{formatSize(release.size)}</span>
          <div class="row-actions">
            {#if isInstalled(release.tag)}
              <span class="badge ok">{m.runnerDownloads_installed()}</span>
            {:else if state && !state.error && !state.done}
              <div
                class="progress"
                role="progressbar"
                aria-label={m.runnerDownloads_progressLabel({ name: release.name })}
                aria-valuemin="0"
                aria-valuemax="100"
                aria-valuenow={percent}
              >
                <div class="bar" style:width="{percent ?? 30}%"></div>
              </div>
            {:else}
              <button
                type="button"
                class="small"
                aria-label="{m.runnerDownloads_download()}: {release.name}"
                onclick={() => downloadRunner(release.source, release.tag, release.download_url)}
              >
                {m.runnerDownloads_download()}
              </button>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
  </div>
{/if}

<style>
  /* Room for the sources before they're known, so the list below doesn't move. */
  .chips {
    min-height: 1.95rem;
  }

  li {
    display: grid;
    grid-template-columns: minmax(0, 1.2fr) minmax(0, 1.6fr) 7rem 5rem 8rem;
  }

  .note {
    display: -webkit-box;
    overflow: hidden;
    font-size: 0.82rem;
    line-height: 1.3;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .meta {
    color: var(--text-muted);
    font-size: 0.87rem;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .size {
    text-align: right;
  }

  .progress {
    width: 100%;
  }

  .bar {
    height: 100%;
    border-radius: inherit;
    background: var(--brand);
    transition: width 0.2s;
  }

  .hint {
    color: var(--text-muted);
  }

  .error {
    color: var(--danger);
  }

  @container row-list (max-width: 44rem) {
    li {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) 8rem;
    }

    .meta {
      display: none;
    }
  }
</style>
