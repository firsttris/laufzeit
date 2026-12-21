<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import Modal from "./Modal.svelte";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import { appVersion } from "#lib/stores/system.ts";
  import { appUpdate, appUpdateState, installAppUpdate, openUpdateRelease, restartApp, watchAppUpdates } from "#lib/stores/appUpdate.ts";

  let open = $state(false);
  let restartError = $state<unknown>(null);

  onMount(() => watchAppUpdates());

  let installed = $derived($appUpdateState.step === "installed");
  let downloading = $derived($appUpdateState.step === "downloading");

  // "12.3 / 180.4 MB", or just what's there when the server gave no size.
  function progressText(downloaded: number, total: number | null): string {
    const mb = (bytes: number) => (bytes / 1_000_000).toFixed(1);
    return total ? `${mb(downloaded)} / ${mb(total)} MB` : `${mb(downloaded)} MB`;
  }

  async function restart() {
    restartError = null;
    try {
      await restartApp();
    } catch (e) {
      restartError = e;
    }
  }
</script>

{#if $appUpdate}
  <button type="button" class="update-badge" onclick={() => (open = true)}>
    {installed ? m.appUpdate_badgeRestart({ version: $appUpdate.version }) : m.appUpdate_badge({ version: $appUpdate.version })}
  </button>

  <Modal {open} title={m.appUpdate_title({ version: $appUpdate.version })} onClose={() => (open = false)} closable={!downloading}>
    <p>{m.appUpdate_intro({ version: $appUpdate.version, current: $appVersion ?? "" })}</p>
    <p>
      <button type="button" class="link" onclick={() => $appUpdate && openUpdateRelease($appUpdate.version).catch(() => {})}>
        {m.appUpdate_whatsNew()}
      </button>
    </p>

    {#if $appUpdate.method === "manual"}
      <p class="hint">{m.appUpdate_manualHint()}</p>
      <div class="actions">
        <button type="button" class="ghost" onclick={() => (open = false)}>{m.appUpdate_later()}</button>
        <button type="button" class="primary" onclick={() => $appUpdate && openUpdateRelease($appUpdate.version).catch(() => {})}>
          {m.appUpdate_openRelease()}
        </button>
      </div>
    {:else if $appUpdateState.step === "downloading"}
      <p class="hint">
        {m.appUpdate_downloading()}
        {#if $appUpdateState.progress}
          {progressText($appUpdateState.progress.downloaded, $appUpdateState.progress.total)}
        {/if}
      </p>
      {#if $appUpdateState.progress?.total}
        <progress max={$appUpdateState.progress.total} value={$appUpdateState.progress.downloaded}></progress>
      {:else}
        <progress></progress>
      {/if}
    {:else if installed}
      <p class="hint">{m.appUpdate_installedHint()}</p>
      {#if restartError}
        <p class="error">{backendError(restartError)}</p>
      {/if}
      <div class="actions">
        <button type="button" class="ghost" onclick={() => (open = false)}>{m.appUpdate_later()}</button>
        <button type="button" class="primary" onclick={restart}>{m.appUpdate_restartNow()}</button>
      </div>
    {:else}
      {#if $appUpdate.method === "package"}
        <p class="hint">{m.appUpdate_packageHint()}</p>
      {/if}
      {#if $appUpdateState.step === "failed"}
        <p class="error">{backendError($appUpdateState.error)}</p>
      {/if}
      <div class="actions">
        <button type="button" class="ghost" onclick={() => (open = false)}>{m.appUpdate_later()}</button>
        <button type="button" class="primary" onclick={installAppUpdate}>{m.appUpdate_install()}</button>
      </div>
    {/if}
  </Modal>
{/if}

<style>
  .update-badge {
    align-self: stretch;
    margin: 0 0.6em 0.4em;
    padding: 0.4em 0.6em;
    border: 1px solid var(--accent);
    border-radius: 6px;
    background: transparent;
    color: var(--accent);
    font-size: 0.78em;
    font-weight: 600;
    text-align: left;
  }

  .update-badge:hover {
    background: var(--surface-raised);
  }

  p {
    margin-bottom: 0.9em;
  }

  .hint {
    color: var(--text-muted);
  }

  .error {
    color: var(--danger);
  }

  .link {
    padding: 0;
    border: none;
    background: transparent;
    color: var(--accent);
    text-decoration: underline;
  }

  progress {
    width: 100%;
    margin-bottom: 0.9em;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.6em;
  }
</style>
