<!--
  Where a runner is to be picked and none is installed: the newest Proton-GE,
  one click away, instead of a way to the runners page and back.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import * as m from "#lib/paraglide/messages.js";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import { downloadRunner, initRunnerDownloadEvents, refreshRunnerReleases, runnerDownloadState, runnerReleases } from "#lib/stores/runners.ts";
  import { recommendedRelease } from "#lib/runnerChoice.ts";

  const SOURCE = "proton-ge";

  let loadError = $state<unknown>(null);
  const release = $derived(recommendedRelease($runnerReleases[SOURCE] ?? []));
  const download = $derived(release && $runnerDownloadState[release.tag]);
  const running = $derived(!!download && !download.error && !download.done);
  const percent = $derived(download?.total ? Math.min(100, Math.round((download.downloaded / download.total) * 100)) : null);
  const error = $derived(download?.error ?? loadError);

  function load() {
    loadError = null;
    refreshRunnerReleases(SOURCE).catch((e) => (loadError = e));
  }

  onMount(() => {
    initRunnerDownloadEvents();
    load();
  });
</script>

<div class="first-runner">
  <p>{m.firstRunner_hint()}</p>
  {#if running}
    <div class="progress" role="progressbar" aria-label={m.firstRunner_downloading()} aria-valuenow={percent ?? undefined}>
      <div class="bar" style:width="{percent ?? 30}%"></div>
    </div>
    <span class="status">{percent === null ? m.firstRunner_downloading() : m.firstRunner_progress({ percent })}</span>
  {:else if release}
    <button type="button" class="small" onclick={() => downloadRunner(release.source, release.tag, release.download_url)}>
      {m.firstRunner_download({ name: release.tag, size: Math.round(release.size / 1024 / 1024) })}
    </button>
  {:else if loadError}
    <button type="button" class="small" onclick={load}>{m.firstRunner_retry()}</button>
  {/if}
  {#if error}
    <p class="error" role="alert">{backendError(error)}</p>
  {/if}
</div>

<style>
  .first-runner {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.6rem;
    margin-top: 0.3rem;
    padding: 0.8rem 0.9rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--surface-raised);
  }

  p {
    margin: 0;
    color: var(--text-muted);
    font-size: 0.87rem;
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

  .status {
    color: var(--text-muted);
    font-size: 0.82rem;
  }

  .error {
    color: var(--danger);
  }
</style>
