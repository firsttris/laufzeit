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
      class="chip"
      class:active={source.id === selectedSource}
      onclick={() => selectSource(source.id)}
    >
      {source.label}
    </button>
  {/each}
</div>

{#if loading}
  <p class="hint">{m.runnerDownloads_loading()}</p>
{:else if loadError}
  <p class="error">{backendError(loadError)}</p>
{:else if releases.length === 0}
  <p class="hint">{m.runnerDownloads_noReleases()}</p>
{:else}
  <ul>
    {#each releases as release (release.tag)}
      {@const state = $runnerDownloadState[release.tag]}
      {@const installed = isInstalled(release.tag)}
      <li class="release">
        <div class="row">
          <div class="info">
            <span class="name">
              {release.name}
              {#if release.prerelease}
                <span class="badge">{m.runnerDownloads_prerelease()}</span>
              {/if}
            </span>
            <span class="meta">{formatDate(release.published_at)} · {formatSize(release.size)}</span>
          </div>

          {#if installed}
            <span class="badge">{m.runnerDownloads_installed()}</span>
          {:else if state && !state.error && !state.done}
            <div class="progress">
              <div class="bar" style:width={state.total ? `${Math.min(100, (state.downloaded / state.total) * 100)}%` : "30%"}></div>
            </div>
          {:else}
            <button type="button" onclick={() => downloadRunner(release.source, release.tag, release.download_url)}>
              {m.runnerDownloads_download()}
            </button>
          {/if}
        </div>

        {#if release.withdrawn}
          <p class="error">{m.runnerDownloads_withdrawn()}</p>
        {/if}
        {#if state?.error}
          <p class="error">{backendError(state.error)}</p>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.5em;
    max-height: 60vh;
    overflow-y: auto;
  }

  .release {
    display: flex;
    flex-direction: column;
    gap: 0.3em;
    padding: 0.7rem 0.9rem;
    border: 1px solid var(--border);
    border-radius: 10px;
  }

  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1em;
  }

  .info {
    display: flex;
    flex-direction: column;
    gap: 0.2em;
    text-align: left;
  }

  .name {
    font-weight: 600;
  }

  .meta {
    font-size: 0.8em;
    color: var(--text-muted);
  }

  .progress {
    flex-shrink: 0;
    width: 110px;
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
    font-size: 0.85em;
    margin: 0;
  }

  .chips {
    margin-bottom: 1rem;
  }
</style>
