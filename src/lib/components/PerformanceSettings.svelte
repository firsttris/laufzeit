<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import { loadAll } from "#lib/load.ts";
  import PerformanceEditor from "#lib/components/PerformanceEditor.svelte";
  import SettingsPanel from "#lib/components/SettingsPanel.svelte";
  import { performanceConfig, refreshPerformanceConfig, savePerformanceConfig } from "#lib/stores/performance.ts";
  import { fixMaxMapCount, maxMapCountStatus, ntSync, refreshMaxMapCountStatus, refreshNtSync } from "#lib/stores/system.ts";
  import { SettingsDraft } from "#lib/settingsDraft.svelte.ts";
  import { guardUnsaved } from "#lib/unsaved.ts";
  import { backendError, getLocale } from "#lib/i18n/index.svelte.ts";

  const draft = new SettingsDraft(() => $performanceConfig);
  let saving = $state(false);
  let error = $state<unknown>(null);
  let saved = $state(false);

  let fixingMapCount = $state(false);
  let mapCountFixError = $state<unknown>(null);

  onMount(() => {
    loadAll(refreshPerformanceConfig(), refreshMaxMapCountStatus(), refreshNtSync()).catch((e) => (error = e));
  });

  async function handleFixMapCount() {
    fixingMapCount = true;
    mapCountFixError = null;
    try {
      await fixMaxMapCount();
    } catch (e) {
      mapCountFixError = e;
    } finally {
      fixingMapCount = false;
    }
  }

  guardUnsaved(() => draft.changed);

  async function handleSave() {
    if (!draft.value) return;
    saving = true;
    error = null;
    saved = false;
    try {
      await savePerformanceConfig(draft.value);
      saved = true;
    } catch (e) {
      error = e;
    } finally {
      saving = false;
    }
  }
</script>

<SettingsPanel
  title={m.performanceSettings_title()}
  hint={m.performanceSettings_hint()}
  changed={draft.changed}
  {saving}
  {saved}
  error={backendError(error)}
  onSave={handleSave}
  onDiscard={() => {
    draft.discard();
    error = null;
  }}
>
  {#if draft.value}
    <PerformanceEditor
      value={draft.value}
      onchange={(patch) => {
        draft.value = { ...draft.value!, ...patch };
        saved = false;
      }}
    />
  {/if}
  <!-- Below the settings: it comes a moment later and would push them down. -->
  {#if $maxMapCountStatus && !$maxMapCountStatus.sufficient}
    <div class="warning-banner">
      <div>
        <strong>{m.performanceSettings_mapCountWarningTitle()}</strong>
        <p>
          {m.performanceSettings_mapCountWarningBody({
            current: $maxMapCountStatus.current.toLocaleString(getLocale()),
            recommended: $maxMapCountStatus.recommended.toLocaleString(getLocale()),
          })}
        </p>
        {#if mapCountFixError}
          <p class="error">{backendError(mapCountFixError)}</p>
        {/if}
        {#if !$maxMapCountStatus.can_fix}
          <code
            >sudo sh -c 'echo "vm.max_map_count = {$maxMapCountStatus.recommended}" &gt; /etc/sysctl.d/99-laufzeit-max-map-count.conf && sysctl --system'</code
          >
        {/if}
      </div>
      {#if $maxMapCountStatus.can_fix}
        <button type="button" class="primary" disabled={fixingMapCount} onclick={handleFixMapCount}>
          {fixingMapCount ? m.performanceSettings_fixing() : m.performanceSettings_fixNow()}
        </button>
      {/if}
    </div>
  {/if}
  {#if $ntSync}
    <div class="ntsync">
      <strong>{$ntSync === "ready" ? m.performanceSettings_ntsyncReady() : m.performanceSettings_ntsyncOff()}</strong>
      <p>{$ntSync === "ready" ? m.performanceSettings_ntsyncReadyBody() : m.performanceSettings_ntsyncWhat()}</p>
      {#if $ntSync === "not_loaded"}
        <p>{m.performanceSettings_ntsyncLoad()}</p>
        <code>sudo modprobe ntsync && echo ntsync | sudo tee /etc/modules-load.d/ntsync.conf</code>
      {:else if $ntSync === "missing"}
        <p>{m.performanceSettings_ntsyncMissing()}</p>
      {/if}
    </div>
  {/if}
</SettingsPanel>

<style>
  .ntsync {
    padding: 1rem 1.15rem;
    border-radius: var(--radius);
    background: var(--surface);
    border: 1px solid var(--border);
  }

  .ntsync p {
    margin: 0.2rem 0 0;
    max-width: 62ch;
    color: var(--text-muted);
    font-size: 0.87rem;
  }

  .warning-banner {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1.2em;
    padding: 1rem 1.2rem;
    border-radius: var(--radius);
    background: var(--warning-bg);
    border: 1px solid var(--warning-line);
  }

  .warning-banner strong {
    display: block;
    margin-bottom: 0.3em;
  }

  .warning-banner p {
    color: var(--text-muted);
    font-size: 0.85em;
    max-width: 60ch;
    margin: 0;
  }

  .warning-banner p + p {
    margin-top: 0.4em;
  }

  .warning-banner code,
  .ntsync code {
    display: block;
    margin-top: 0.5em;
    padding: 0.5em 0.7em;
    border-radius: 6px;
    background: var(--surface);
    border: 1px solid var(--border);
    font-size: 0.78em;
    white-space: pre-wrap;
    word-break: break-all;
  }

  .warning-banner button {
    flex-shrink: 0;
  }

  .error {
    color: var(--danger);
  }
</style>
