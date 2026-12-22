<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import { directXLayers, listDirectXLayerVersions, refreshDirectXLayers, setDirectXLayerVersion, updateDirectXLayers } from "#lib/stores/directxLayers.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";

  let updating = $state(false);
  let error = $state<unknown>(null);
  let updated = $state(false);
  // Fetched from GitHub only once the section is opened.
  let versions = $state<Record<string, string[]>>({});

  let anyInstalled = $derived($directXLayers.some((layer) => layer.installed));

  onMount(() => {
    refreshDirectXLayers().catch((e) => (error = e));
  });

  async function loadVersions(open: boolean) {
    if (!open) return;
    for (const { id } of $directXLayers) {
      if (versions[id]) continue;
      try {
        versions[id] = await listDirectXLayerVersions(id);
      } catch (e) {
        error = e;
      }
    }
  }

  async function handlePick(select: HTMLSelectElement, layer: string, picked: string | null) {
    updating = true;
    error = null;
    updated = false;
    try {
      await setDirectXLayerVersion(layer, select.value || null);
    } catch (e) {
      error = e;
      select.value = picked ?? "";
    } finally {
      updating = false;
    }
  }

  async function handleUpdate() {
    updating = true;
    error = null;
    updated = false;
    try {
      await updateDirectXLayers();
      updated = true;
    } catch (e) {
      error = e;
    } finally {
      updating = false;
    }
  }
</script>

<details class="layers" ontoggle={(e) => loadVersions(e.currentTarget.open)}>
  <summary>
    DXVK / VKD3D-Proton
    {#each $directXLayers as layer (layer.label)}
      <span class="status">
        {layer.label}
        {layer.installed ? (layer.version ?? m.directXLayers_installed()) : m.directXLayers_notInstalled()}
      </span>
    {/each}
  </summary>
  <p class="hint">{m.directXLayers_hint()}</p>

  <div class="versions">
    {#each $directXLayers as layer (layer.id)}
      <label>
        {m.directXLayers_version({ layer: layer.label })}
        <select disabled={updating} value={layer.picked ?? ""} onchange={(e) => handlePick(e.currentTarget, layer.id, layer.picked)}>
          <option value="">{m.directXLayers_latest()}</option>
          {#if layer.picked && !versions[layer.id]?.includes(layer.picked)}
            <option value={layer.picked}>{layer.picked}</option>
          {/if}
          {#each versions[layer.id] ?? [] as version (version)}
            <option value={version}>{version}</option>
          {/each}
        </select>
      </label>
    {/each}
  </div>
  <p class="hint">{m.directXLayers_versionHint()}</p>

  {#if anyInstalled}
    <div class="row">
      <button type="button" class="ghost" disabled={updating} onclick={handleUpdate}>
        {updating ? m.directXLayers_updating() : m.directXLayers_update()}
      </button>
    </div>
  {/if}

  {#if error}
    <p class="error">{backendError(error)}</p>
  {:else if updated}
    <p class="saved-hint">{m.directXLayers_updated()}</p>
  {/if}
</details>

<style>
  .layers {
    background: var(--surface-raised);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.5em 0.8em;
    margin-bottom: 0.8em;
    font-size: 0.9em;
  }

  summary {
    cursor: pointer;
    color: var(--text-muted);
    font-weight: 600;
    font-size: 0.85em;
  }

  .status {
    font-weight: 400;
    margin-left: 0.4em;
  }

  .hint {
    color: var(--text-muted);
    font-size: 0.85em;
    max-width: 60ch;
    margin: 0.6em 0;
  }

  .versions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.8em;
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
