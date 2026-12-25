<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import OverlayEditor from "#lib/components/OverlayEditor.svelte";
  import SettingsPanel from "#lib/components/SettingsPanel.svelte";
  import { mangoHudConfig, refreshMangoHudConfig, saveMangoHudConfig } from "#lib/stores/mangohud.ts";
  import { SettingsDraft } from "#lib/settingsDraft.svelte.ts";
  import { guardUnsaved } from "#lib/unsaved.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";

  const draft = new SettingsDraft(() => $mangoHudConfig);
  let saving = $state(false);
  let error = $state<unknown>(null);
  let saved = $state(false);

  onMount(() => {
    refreshMangoHudConfig().catch((e) => (error = e));
  });

  guardUnsaved(() => draft.changed);

  async function handleSave() {
    if (!draft.value) return;
    saving = true;
    error = null;
    saved = false;
    try {
      await saveMangoHudConfig(draft.value);
      saved = true;
    } catch (e) {
      error = e;
    } finally {
      saving = false;
    }
  }
</script>

<SettingsPanel
  title={m.overlaySettings_title()}
  hint={m.overlaySettings_hint()}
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
    <OverlayEditor
      value={draft.value}
      onchange={(patch) => {
        draft.value = { ...draft.value!, ...patch };
        saved = false;
      }}
    />
  {/if}
</SettingsPanel>
