<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import GraphicsEditor from "#lib/components/GraphicsEditor.svelte";
  import SettingsPanel from "#lib/components/SettingsPanel.svelte";
  import { graphicsConfig, refreshGraphicsConfig, saveGraphicsConfig } from "#lib/stores/graphics.ts";
  import type { GraphicsConfig } from "#lib/types.ts";
  import { guardUnsaved, sameSettings } from "#lib/unsaved.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";

  let draft = $state<GraphicsConfig | null>(null);
  let saving = $state(false);
  let error = $state<unknown>(null);
  let saved = $state(false);

  onMount(() => {
    refreshGraphicsConfig().catch((e) => (error = e));
  });

  $effect(() => {
    if (!draft && $graphicsConfig) {
      draft = {
        gamescope: { ...$graphicsConfig.gamescope },
        vkbasalt: { ...$graphicsConfig.vkbasalt },
        mako: { ...$graphicsConfig.mako },
        launch_monitor: $graphicsConfig.launch_monitor,
      };
    }
  });

  const changed = $derived(draft !== null && !sameSettings(draft, $graphicsConfig));
  guardUnsaved(() => changed);

  async function handleSave() {
    if (!draft) return;
    saving = true;
    error = null;
    saved = false;
    try {
      await saveGraphicsConfig(draft);
      saved = true;
    } catch (e) {
      error = e;
    } finally {
      saving = false;
    }
  }
</script>

<SettingsPanel
  title={m.graphicsSettings_title()}
  hint={m.graphicsSettings_hint()}
  {changed}
  {saving}
  {saved}
  error={backendError(error)}
  onSave={handleSave}
  onDiscard={() => {
    draft = null;
    error = null;
  }}
>
  {#if draft}
    <GraphicsEditor
      value={draft}
      onchange={(patch) => {
        draft = {
          gamescope: { ...draft!.gamescope, ...patch.gamescope },
          vkbasalt: { ...draft!.vkbasalt, ...patch.vkbasalt },
          mako: { ...draft!.mako, ...patch.mako },
          launch_monitor: patch.launch_monitor ?? draft!.launch_monitor,
        };
        saved = false;
      }}
    />
  {/if}
</SettingsPanel>
