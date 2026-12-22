<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import Message from "#lib/components/Message.svelte";
  import { onMount } from "svelte";
  import { umuStatus, latestUmuVersion, refreshUmuStatus, installUmu, checkUmuUpdate } from "#lib/stores/umu.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";

  let installing = $state(false);
  let error = $state<unknown>(null);
  let updated = $state(false);

  // Only when both are known: a missing version file (older installs) or
  // an unreachable GitHub is no reason to claim an update.
  let updateAvailable = $derived(!!$umuStatus?.installed && !!$umuStatus.version && !!$latestUmuVersion && $latestUmuVersion !== $umuStatus.version);

  onMount(() => {
    refreshUmuStatus().catch((e) => (error = e));
    checkUmuUpdate();
  });

  async function handleInstall() {
    installing = true;
    error = null;
    updated = false;
    try {
      await installUmu();
      updated = true;
    } catch (e) {
      error = e;
    } finally {
      installing = false;
    }
  }
</script>

{#snippet options()}
  <code>PROTON_*</code>
{/snippet}

<details class="umu">
  <summary>
    umu-launcher
    {#if $umuStatus?.installed}
      <span class="status">{$umuStatus.version ?? m.umuSettings_installed()}</span>
      {#if updateAvailable}
        <span class="update">{m.umuSettings_updateAvailable({ version: $latestUmuVersion ?? "" })}</span>
      {/if}
    {:else if $umuStatus}
      <span class="status">{m.umuSettings_notInstalled()}</span>
    {/if}
  </summary>
  <p class="hint">
    <Message message={m.umuSettings_hint} parts={{ options }} />
  </p>

  <div class="row">
    <button type="button" class="small" disabled={installing} onclick={handleInstall}>
      {#if installing}
        {m.umuSettings_loading()}
      {:else if updateAvailable}
        {m.umuSettings_updateTo({ version: $latestUmuVersion ?? "" })}
      {:else if $umuStatus?.installed && $latestUmuVersion === $umuStatus.version}
        {m.umuSettings_reinstall()}
      {:else if $umuStatus?.installed}
        {m.umuSettings_updateToLatest()}
      {:else}
        {m.umuSettings_installNow()}
      {/if}
    </button>
  </div>

  {#if error}
    <p class="error">{backendError(error)}</p>
  {:else if updated}
    <p class="saved-hint">
      {m.umuSettings_installedHint({ version: $umuStatus?.version ?? "" })}
    </p>
  {/if}
</details>

<style>
  .umu {
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    padding: 0.95rem 1.15rem;
  }

  summary {
    cursor: pointer;
    color: var(--text-strong);
    font-weight: 550;
  }

  .status {
    margin-left: 0.5em;
    color: var(--text-muted);
    font-size: 0.87rem;
    font-weight: 400;
  }

  .update {
    margin-left: 0.5em;
    color: var(--warning);
    font-size: 0.87rem;
    font-weight: 400;
  }

  .hint {
    color: var(--text-muted);
    font-size: 0.87rem;
    max-width: 65ch;
    margin: 0.7rem 0;
  }

  .row {
    display: flex;
    gap: 0.5em;
  }

  .error {
    color: var(--danger);
    font-size: 0.85em;
    margin: 0.5em 0 0;
  }

  .saved-hint {
    color: var(--text-muted);
    font-size: 0.85em;
    margin: 0.5em 0 0;
  }
</style>
