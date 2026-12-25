<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import { loadAll } from "#lib/load.ts";
  import ProtonEditor from "#lib/components/ProtonEditor.svelte";
  import SettingsPanel from "#lib/components/SettingsPanel.svelte";
  import { listProtonOptions, protonConfig, refreshProtonConfig, saveProtonConfig } from "#lib/stores/proton.ts";
  import { newestFirst, refreshRunners, runners } from "#lib/stores/runners.ts";
  import type { ProtonOption } from "#lib/types.ts";
  import { SettingsDraft } from "#lib/settingsDraft.svelte.ts";
  import { guardUnsaved } from "#lib/unsaved.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";

  const draft = new SettingsDraft(() => $protonConfig);
  let saving = $state(false);
  let error = $state<unknown>(null);
  let saved = $state(false);

  // Which switches exist depends on the Proton version, so the list comes
  // from one installed runner — the newest by name unless picked otherwise.
  const protonRunners = $derived(newestFirst($runners.filter((r) => r.kind === "proton")));
  let pickedRunnerId = $state("");
  const runnerId = $derived(protonRunners.some((r) => r.id === pickedRunnerId) ? pickedRunnerId : (protonRunners[0]?.id ?? ""));
  let options = $state<ProtonOption[]>([]);
  let optionsError = $state<unknown>(null);

  onMount(() => {
    loadAll(refreshRunners(), refreshProtonConfig()).catch((e) => (error = e));
  });

  $effect(() => {
    const id = runnerId;
    if (!id) {
      options = [];
      return;
    }
    let cancelled = false;
    listProtonOptions(id)
      .then((result) => {
        if (cancelled) return;
        options = result;
        optionsError = null;
      })
      .catch((e) => {
        if (cancelled) return;
        options = [];
        optionsError = e;
      });
    return () => {
      cancelled = true;
    };
  });

  guardUnsaved(() => draft.changed);

  async function handleSave() {
    if (!draft.value) return;
    saving = true;
    error = null;
    saved = false;
    try {
      await saveProtonConfig(draft.value);
      saved = true;
    } catch (e) {
      error = e;
    } finally {
      saving = false;
    }
  }
</script>

<SettingsPanel
  title={m.protonSettings_title()}
  hint={m.protonSettings_hint()}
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
  {#if protonRunners.length === 0}
    <p class="hint">{m.protonSettings_noRunner()}</p>
  {:else}
    <label class="runner">
      {m.protonSettings_availableSwitches()}
      <select value={runnerId} onchange={(e) => (pickedRunnerId = e.currentTarget.value)}>
        {#each protonRunners as runner (runner.id)}
          <option value={runner.id}>{runner.name}</option>
        {/each}
      </select>
    </label>
    <p class="hint">{m.protonSettings_switchesHint()}</p>
    {#if draft.value}
      <ProtonEditor
        {options}
        values={draft.value.options}
        error={backendError(optionsError)}
        onchange={(next) => {
          draft.value = { ...draft.value!, options: next };
          saved = false;
        }}
        fsr4Model={draft.value.fsr4_model}
        onFsr4Model={(model) => {
          draft.value = { ...draft.value!, fsr4_model: model ?? "auto" };
          saved = false;
        }}
      />
    {/if}
  {/if}
</SettingsPanel>

<style>
  .hint {
    color: var(--text-muted);
    font-size: 0.87rem;
  }

  .runner {
    max-width: 22em;
  }
</style>
