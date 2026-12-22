<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import { loadAll } from "#lib/load.ts";
  import ProtonEditor from "#lib/components/ProtonEditor.svelte";
  import SettingsPanel from "#lib/components/SettingsPanel.svelte";
  import { listProtonOptions, protonConfig, refreshProtonConfig, saveProtonConfig } from "#lib/stores/proton.ts";
  import { newestFirst, refreshRunners, runners } from "#lib/stores/runners.ts";
  import type { Fsr4Model, ProtonOption } from "#lib/types.ts";
  import { guardUnsaved, sameSettings } from "#lib/unsaved.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";

  let draft = $state<Record<string, boolean> | null>(null);
  let fsr4Model = $state<Fsr4Model>("auto");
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
    if (!draft && $protonConfig) {
      draft = { ...$protonConfig.options };
      fsr4Model = $protonConfig.fsr4_model;
    }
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

  const changed = $derived(draft !== null && !sameSettings({ options: draft, fsr4_model: fsr4Model }, $protonConfig));
  guardUnsaved(() => changed);

  async function handleSave() {
    if (!draft) return;
    saving = true;
    error = null;
    saved = false;
    try {
      await saveProtonConfig({ options: draft, fsr4_model: fsr4Model });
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
    {#if draft}
      <ProtonEditor
        {options}
        values={draft}
        error={backendError(optionsError)}
        onchange={(next) => {
          draft = next;
          saved = false;
        }}
        {fsr4Model}
        onFsr4Model={(model) => {
          fsr4Model = model ?? "auto";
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
