<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import GraphicsEditor from "#lib/components/GraphicsEditor.svelte";
  import SettingsPanel from "#lib/components/SettingsPanel.svelte";
  import { graphicsConfig, refreshGraphicsConfig, saveGraphicsConfig } from "#lib/stores/graphics.ts";
  import { SettingsDraft } from "#lib/settingsDraft.svelte.ts";
  import { guardUnsaved } from "#lib/unsaved.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";

  const draft = new SettingsDraft(() => $graphicsConfig);
  let saving = $state(false);
  let error = $state<unknown>(null);
  let saved = $state(false);

  onMount(() => {
    refreshGraphicsConfig().catch((e) => (error = e));
  });

  guardUnsaved(() => draft.changed);

  async function handleSave() {
    if (!draft.value) return;
    saving = true;
    error = null;
    saved = false;
    try {
      await saveGraphicsConfig(draft.value);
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
    <GraphicsEditor
      value={draft.value}
      onchange={(patch) => {
        draft.value = {
          gamescope: { ...draft.value!.gamescope, ...patch.gamescope },
          vkbasalt: { ...draft.value!.vkbasalt, ...patch.vkbasalt },
          mako: { ...draft.value!.mako, ...patch.mako },
          launch_monitor: patch.launch_monitor ?? draft.value!.launch_monitor,
          gpu: patch.gpu === undefined ? draft.value!.gpu : patch.gpu,
        };
        saved = false;
      }}
    />
  {/if}
</SettingsPanel>
