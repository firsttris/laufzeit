<script lang="ts">
  import SettingsPanel from "#lib/components/SettingsPanel.svelte";
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import { steamGridDbConfig, refreshSteamGridDbConfig, saveSteamGridDbConfig } from "#lib/stores/steamgriddb.ts";
  import type { SteamGridDbConfig } from "#lib/types.ts";
  import { guardUnsaved } from "#lib/unsaved.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";

  const FALLBACK: SteamGridDbConfig = { api_key: "" };

  let config = $state<SteamGridDbConfig>({ ...FALLBACK });
  let initialized = $state(false);
  let saving = $state(false);
  let error = $state<unknown>(null);
  let saved = $state(false);

  onMount(() => {
    refreshSteamGridDbConfig().catch((e) => (error = e));
  });

  $effect(() => {
    if (!initialized && $steamGridDbConfig) {
      config = { ...$steamGridDbConfig, api_key: $steamGridDbConfig.api_key ?? "" };
      initialized = true;
    }
  });

  const changed = $derived(initialized && (config.api_key?.trim() ?? "") !== ($steamGridDbConfig?.api_key ?? ""));
  guardUnsaved(() => changed);

  async function handleSave() {
    saving = true;
    error = null;
    saved = false;
    try {
      await saveSteamGridDbConfig({ api_key: config.api_key?.trim() || null });
      saved = true;
    } catch (e) {
      error = e;
    } finally {
      saving = false;
    }
  }
</script>

<SettingsPanel
  title="SteamGridDB"
  hint={m.steamGridDbSettings_hint()}
  {changed}
  {saving}
  {saved}
  error={backendError(error)}
  onSave={handleSave}
  onDiscard={() => {
    initialized = false;
    error = null;
  }}
>
  <div class="card-box">
    <label>
      {m.steamGridDbSettings_apiKeyLabel()}
      <input type="password" placeholder={m.steamGridDbSettings_apiKeyPlaceholder()} bind:value={config.api_key} oninput={() => (saved = false)}>
    </label>
  </div>
</SettingsPanel>

<style>
  label {
    max-width: 32rem;
  }
</style>
