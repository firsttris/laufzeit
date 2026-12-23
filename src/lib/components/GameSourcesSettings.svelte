<!--
  The keys for IGDB and RAWG, which describe the games that neither Steam nor
  a game's own store has.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import * as m from "#lib/paraglide/messages.js";
  import SettingsPanel from "#lib/components/SettingsPanel.svelte";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import { gameSourcesConfig, refreshGameSourcesConfig, saveGameSourcesConfig } from "#lib/stores/gameSources.ts";
  import type { GameSourcesConfig } from "#lib/types.ts";
  import { guardUnsaved, sameSettings } from "#lib/unsaved.ts";

  const filled = (config: GameSourcesConfig | null) => ({
    igdb_client_id: config?.igdb_client_id?.trim() ?? "",
    igdb_client_secret: config?.igdb_client_secret?.trim() ?? "",
    rawg_api_key: config?.rawg_api_key?.trim() ?? "",
  });

  let config = $state(filled(null));
  let initialized = $state(false);
  let saving = $state(false);
  let error = $state<unknown>(null);
  let saved = $state(false);

  onMount(() => {
    refreshGameSourcesConfig().catch((e) => (error = e));
  });

  $effect(() => {
    if (!initialized && $gameSourcesConfig) {
      config = filled($gameSourcesConfig);
      initialized = true;
    }
  });

  const changed = $derived(initialized && !sameSettings(filled(config), filled($gameSourcesConfig)));
  guardUnsaved(() => changed);

  async function handleSave() {
    const { igdb_client_id, igdb_client_secret } = filled(config);
    if (!igdb_client_id !== !igdb_client_secret) {
      error = m.gameSources_igdbBoth();
      return;
    }
    saving = true;
    error = null;
    saved = false;
    try {
      await saveGameSourcesConfig(filled(config));
      saved = true;
    } catch (e) {
      error = e;
    } finally {
      saving = false;
    }
  }
</script>

{#snippet about(text: string, site: string)}
  <p>
    {text}
    <a href="https://{site}" target="_blank" rel="noreferrer">{site}</a>
  </p>
{/snippet}

{#snippet field(label: string, key: keyof typeof config, type: "text" | "password")}
  <label>
    {label}
    <input {type} autocomplete="off" spellcheck="false" bind:value={config[key]} oninput={() => (saved = false)}>
  </label>
{/snippet}

<SettingsPanel
  title={m.nav_gameSources()}
  hint={m.gameSources_hint()}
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
    <h2>IGDB</h2>
    {@render about(m.gameSources_igdbHint(), "dev.twitch.tv/console/apps")}
    {@render field(m.gameSources_clientId(), "igdb_client_id", "text")}
    {@render field(m.gameSources_clientSecret(), "igdb_client_secret", "password")}
  </div>
  <div class="card-box">
    <h2>RAWG</h2>
    {@render about(m.gameSources_rawgHint(), "rawg.io/apidocs")}
    {@render field(m.steamGridDbSettings_apiKeyLabel(), "rawg_api_key", "password")}
  </div>
</SettingsPanel>

<style>
  h2 {
    margin: 0 0 0.4rem;
    font-size: 1.05rem;
  }

  p {
    max-width: 70ch;
    margin: 0 0 1rem;
    color: var(--text-muted);
  }

  label {
    max-width: 32rem;
  }

  label + label {
    margin-top: 0.8rem;
  }
</style>
