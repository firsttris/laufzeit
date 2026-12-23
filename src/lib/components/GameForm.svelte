<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import RunnerSelect from "#lib/components/RunnerSelect.svelte";
  import PrefixSelect from "#lib/components/PrefixSelect.svelte";
  import Message from "#lib/components/Message.svelte";
  import { onMount, untrack } from "svelte";
  import { guardUnsaved, sameSettings } from "#lib/unsaved.ts";
  import { loadAll } from "#lib/load.ts";
  import { open } from "@tauri-apps/plugin-dialog";
  import { latestValue, runnerFields, runnerIdOf, runnerValue } from "#lib/runnerChoice.ts";
  import { runners, refreshRunners } from "#lib/stores/runners.ts";
  import { prefixes, refreshPrefixes } from "#lib/stores/prefixes.ts";
  import { addGame, updateGame } from "#lib/stores/games.ts";
  import { gameKey, refreshCompatibility, refreshLibraryMeta } from "#lib/stores/libraryMeta.ts";
  import { performanceConfig, refreshPerformanceConfig } from "#lib/stores/performance.ts";
  import { graphicsConfig, refreshGraphicsConfig } from "#lib/stores/graphics.ts";
  import { mangoHudConfig, refreshMangoHudConfig } from "#lib/stores/mangohud.ts";
  import { listProtonOptions, protonConfig, refreshProtonConfig } from "#lib/stores/proton.ts";
  import { prettifyExeName } from "#lib/gameName.ts";
  import { formatEnvVars, invalidEnvLines, parseEnvVars } from "#lib/envVars.ts";
  import { PRESETS } from "#lib/mangohudPresets.ts";
  import { onOff, sameBlock, sameFields, type OverrideHooks } from "#lib/settings.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import PerformanceEditor from "#lib/components/PerformanceEditor.svelte";
  import GraphicsEditor from "#lib/components/GraphicsEditor.svelte";
  import OverlayEditor from "#lib/components/OverlayEditor.svelte";
  import ProtonEditor from "#lib/components/ProtonEditor.svelte";
  import UmuIdPicker from "#lib/components/UmuIdPicker.svelte";
  import type {
    Game,
    GameInput,
    Fsr4Model,
    GamescopeSettings,
    GraphicsConfig,
    GraphicsOverrides,
    MakoSettings,
    MangoHudConfig,
    MangoHudLayout,
    OverlayOverrides,
    PerformanceConfig,
    PerformanceOverrides,
    ProtonOption,
    VkBasaltSettings,
  } from "#lib/types.ts";

  let {
    existingGame,
    initialName,
    initialExePath,
    initialPrefixPath,
    initialRunnerId,
    onSuccess,
  }: {
    existingGame?: Game;
    // Prefills a fresh (non-`existingGame`) form, e.g. from a shortcut
    // detected right after running an installer — see InstallDialog.svelte.
    initialName?: string;
    initialExePath?: string;
    initialPrefixPath?: string;
    initialRunnerId?: string;
    onSuccess?: () => void;
  } = $props();

  // The runner a setup ran with: when it's the newest, the game follows it.
  function initialRunner(): string {
    const id = initialRunnerId ?? "";
    return $runners.some((r) => r.id === id && r.latest) ? latestValue(id) : id;
  }

  // Modal fully unmounts/remounts this form on every open, so reading
  // existingGame once here to seed the fields is intentional, not a bug.
  const defaults = untrack(() => ({
    name: existingGame?.name ?? initialName ?? "",
    exePath: existingGame?.exe_path ?? initialExePath ?? "",
    prefixPath: existingGame?.prefix_path ?? initialPrefixPath ?? "",
    runner: existingGame ? runnerValue(existingGame) : initialRunner(),
    envVarsText: existingGame ? formatEnvVars(existingGame.env_vars) : "",
    launchArgs: existingGame?.launch_args ?? "",
    notes: existingGame?.notes ?? "",
    umuId: existingGame?.umu_id ?? null,
    umuStore: existingGame?.umu_store ?? null,
    overrides: existingGame?.overrides,
  }));

  let name = $state(defaults.name);
  let exePath = $state(defaults.exePath);
  let prefixPath = $state(defaults.prefixPath);
  let runner = $state(defaults.runner);
  const runnerId = $derived(runnerIdOf(runner));
  let envVarsText = $state(defaults.envVarsText);
  let launchArgs = $state(defaults.launchArgs);
  let notes = $state(defaults.notes);
  let umuId = $state<string | null>(defaults.umuId);
  let umuStore = $state<string | null>(defaults.umuStore);
  let error = $state<unknown>(null);
  let submitting = $state(false);

  // Per-game overrides, one block per settings category; `null` (or a
  // missing Proton key) inherits the global setting. The editors always get
  // the effective values; a change is stored as an override, which is
  // dropped again as soon as it matches the global setting.
  const saved = defaults.overrides;
  let perf = $state<PerformanceOverrides>({
    gamemode_enabled: saved?.performance.gamemode_enabled ?? null,
    power_profile_enabled: saved?.performance.power_profile_enabled ?? null,
    inhibit_sleep_enabled: saved?.performance.inhibit_sleep_enabled ?? null,
  });
  let gfx = $state<GraphicsOverrides>({
    gamescope: saved?.graphics.gamescope ? { ...saved.graphics.gamescope } : null,
    vkbasalt: saved?.graphics.vkbasalt ? { ...saved.graphics.vkbasalt } : null,
    mako: saved?.graphics.mako ? { ...saved.graphics.mako } : null,
  });
  let overlay = $state<OverlayOverrides>({
    enabled: saved?.overlay.enabled ?? null,
    layout: saved?.overlay.layout ? { ...saved.overlay.layout } : null,
  });
  // Kept when switching to a Wine runner (which ignores them), so switching
  // back doesn't lose them.
  let proton = $state<Record<string, boolean>>({ ...(saved?.proton ?? {}) });
  let fsr4Model = $state<Fsr4Model | null>(saved?.fsr4_model ?? null);

  onMount(() => {
    loadAll(refreshRunners(), refreshPrefixes(), refreshPerformanceConfig(), refreshGraphicsConfig(), refreshMangoHudConfig(), refreshProtonConfig()).catch(
      (e) => (error = e),
    );
  });

  // --- Leistung ---

  const PERF_KEYS = ["gamemode_enabled", "power_profile_enabled", "inhibit_sleep_enabled"] as const;
  const globalPerf = $derived<PerformanceConfig>(
    $performanceConfig ?? {
      gamemode_enabled: false,
      power_profile_enabled: false,
      inhibit_sleep_enabled: false,
    },
  );
  const perfShown = $derived<PerformanceConfig>({
    gamemode_enabled: perf.gamemode_enabled ?? globalPerf.gamemode_enabled,
    power_profile_enabled: perf.power_profile_enabled ?? globalPerf.power_profile_enabled,
    inhibit_sleep_enabled: perf.inhibit_sleep_enabled ?? globalPerf.inhibit_sleep_enabled,
  });
  const perfCount = $derived(PERF_KEYS.filter((k) => perf[k] !== null).length);

  function changePerf(patch: Partial<PerformanceConfig>) {
    for (const key of PERF_KEYS) {
      const value = patch[key];
      if (value !== undefined) perf[key] = value === globalPerf[key] ? null : value;
    }
  }

  const perfHooks: OverrideHooks<keyof PerformanceConfig> = {
    isOverridden: (key) => perf[key] !== null,
    reset: (key) => (perf[key] = null),
    resetTitle: (key) => m.gameForm_resetToGlobal({ state: onOff(globalPerf[key]) }),
  };

  // --- Bild ---

  const globalGfx = $derived<GraphicsConfig>(
    $graphicsConfig ?? {
      gamescope: {
        enabled: false,
        width: null,
        height: null,
        output_width: null,
        output_height: null,
        filter: null,
        sharpness: null,
        fps_limit: null,
        fullscreen: false,
      },
      vkbasalt: { enabled: false, sharpen: true, sharpness: 0.4, smaa: false },
      mako: { enabled: false, multiplier: 2, mode: "balanced" },
      launch_monitor: "primary",
    },
  );
  const gfxShown = $derived<GraphicsConfig>({
    gamescope: gfx.gamescope ?? globalGfx.gamescope,
    vkbasalt: gfx.vkbasalt ?? globalGfx.vkbasalt,
    mako: gfx.mako ?? globalGfx.mako,
    launch_monitor: globalGfx.launch_monitor,
  });
  const gfxCount = $derived([gfx.gamescope, gfx.vkbasalt, gfx.mako].filter((o) => o !== null).length);

  function changeGfx(patch: { gamescope?: Partial<GamescopeSettings>; vkbasalt?: Partial<VkBasaltSettings>; mako?: Partial<MakoSettings> }) {
    if (patch.gamescope) {
      const next = { ...gfxShown.gamescope, ...patch.gamescope };
      gfx.gamescope = sameBlock(next, globalGfx.gamescope) ? null : next;
    }
    if (patch.vkbasalt) {
      const next = { ...gfxShown.vkbasalt, ...patch.vkbasalt };
      gfx.vkbasalt = sameBlock(next, globalGfx.vkbasalt) ? null : next;
    }
    if (patch.mako) {
      const next = { ...gfxShown.mako, ...patch.mako };
      gfx.mako = sameBlock(next, globalGfx.mako) ? null : next;
    }
  }

  const gfxHooks: OverrideHooks<keyof GraphicsOverrides> = {
    isOverridden: (key) => gfx[key] !== null,
    reset: (key) => (gfx[key] = null),
    resetTitle: (key) => m.gameForm_resetToGlobal({ state: onOff(globalGfx[key].enabled) }),
  };

  // --- Overlay ---

  function layoutOf(config: MangoHudConfig): MangoHudLayout {
    const layout: Partial<MangoHudConfig> = { ...config };
    delete layout.enabled;
    return layout as MangoHudLayout;
  }

  const standardPreset = PRESETS.find((p) => p.key === "standard")!;
  const globalOverlay = $derived<MangoHudConfig>($mangoHudConfig ?? { enabled: false, preset: "standard", ...standardPreset.values });
  const overlayShown = $derived<MangoHudConfig>({
    ...(overlay.layout ?? layoutOf(globalOverlay)),
    enabled: overlay.enabled ?? globalOverlay.enabled,
  });
  const overlayCount = $derived([overlay.enabled, overlay.layout].filter((o) => o !== null).length);

  function changeOverlay(patch: Partial<MangoHudConfig>) {
    const { enabled, ...layoutPatch } = patch;
    if (enabled !== undefined) {
      overlay.enabled = enabled === globalOverlay.enabled ? null : enabled;
    }
    if (Object.keys(layoutPatch).length > 0) {
      const next = { ...layoutOf(overlayShown), ...layoutPatch };
      // The preset name alone ("custom" after a manual tweak) is no reason
      // to keep an override whose values match the global look.
      const same = sameFields({ ...next, preset: "" }, { ...layoutOf(globalOverlay), preset: "" });
      overlay.layout = same ? null : next;
    }
  }

  const overlayHooks: OverrideHooks<"enabled" | "layout"> = {
    isOverridden: (key) => overlay[key] !== null,
    reset: (key) => (overlay[key] = null),
    resetTitle: (key) => (key === "enabled" ? m.gameForm_resetToGlobal({ state: onOff(globalOverlay.enabled) }) : m.gameForm_resetOverlayLook()),
  };

  // --- Proton ---

  const isProton = $derived($runners.find((r) => r.id === runnerId)?.kind === "proton");
  let protonOptions = $state<ProtonOption[]>([]);
  let protonOptionsError = $state<unknown>(null);
  const protonCount = $derived(Object.keys(proton).length + (fsr4Model === null ? 0 : 1));

  $effect(() => {
    const id = runnerId;
    if (!isProton) {
      protonOptions = [];
      protonOptionsError = null;
      return;
    }
    let cancelled = false;
    listProtonOptions(id)
      .then((options) => {
        if (cancelled) return;
        protonOptions = options;
        protonOptionsError = null;
      })
      .catch((e) => {
        if (cancelled) return;
        protonOptions = [];
        protonOptionsError = e;
      });
    return () => {
      cancelled = true;
    };
  });

  // --- Tabs ---

  type Tab = "general" | "performance" | "graphics" | "overlay" | "proton" | "notes";
  let tab = $state<Tab>("general");
  const tabs = $derived(
    [
      { id: "general" as Tab, label: m.gameForm_tabGeneral(), count: 0 },
      { id: "performance" as Tab, label: m.nav_performance(), count: perfCount },
      { id: "graphics" as Tab, label: m.nav_graphics(), count: gfxCount },
      { id: "overlay" as Tab, label: m.nav_overlay(), count: overlayCount },
      { id: "proton" as Tab, label: m.nav_proton(), count: protonCount },
      { id: "notes" as Tab, label: m.gameForm_tabNotes(), count: 0 },
    ].filter((tabItem) => tabItem.id !== "proton" || isProton),
  );
  const activeTab = $derived(tabs.some((t) => t.id === tab) ? tab : "general");

  async function pickExe() {
    const selected = await open({
      filters: [{ name: m.gameForm_exeFilterName(), extensions: ["exe"] }],
    });
    if (typeof selected === "string") {
      exePath = selected;
      if (!name) {
        const fileName = selected.split(/[/\\]/).pop() ?? "";
        name = prettifyExeName(fileName);
      }
    }
  }

  // The required fields still empty; marked once a save was tried.
  const missing = $derived({
    name: !name.trim(),
    exe: !exePath,
    prefix: !prefixPath,
    runner: !runnerId,
  });
  let showMissing = $state(false);
  const wrongEnvLines = $derived(invalidEnvLines(envVarsText));

  async function handleSubmit(event: Event) {
    event.preventDefault();
    if (Object.values(missing).some(Boolean)) {
      showMissing = true;
      tab = "general";
      return;
    }
    // Skipping them silently would leave a variable the user believes is set.
    if (wrongEnvLines.length > 0) {
      tab = "general";
      return;
    }
    error = null;
    submitting = true;
    try {
      if (existingGame) {
        await updateGame(existingGame.id, input());
        if (umuId !== existingGame.umu_id) {
          // It says which game it is, for the badges and the description too.
          Promise.allSettled([refreshLibraryMeta(), refreshCompatibility([gameKey(existingGame)], true)]);
        }
      } else {
        await addGame(input());
      }
      onSuccess?.();
    } catch (e) {
      error = e;
    } finally {
      submitting = false;
    }
  }

  function input(): GameInput {
    return {
      name,
      exe_path: exePath,
      prefix_path: prefixPath,
      ...runnerFields(runner, existingGame),
      env_vars: parseEnvVars(envVarsText),
      launch_args: launchArgs.trim(),
      notes: notes.trim(),
      umu_id: umuId,
      umu_store: umuStore,
      overrides: $state.snapshot({ performance: perf, graphics: gfx, overlay, proton, fsr4_model: fsr4Model }),
    };
  }

  // Compared with what the form opened with.
  const opened = untrack(input);
  guardUnsaved(() => !sameSettings(input(), opened) || envVarsText !== defaults.envVarsText);
</script>

{#snippet protonTabLink()}
  <button type="button" class="link" onclick={() => (tab = "proton")}>{m.nav_proton()}</button>
{/snippet}

{#snippet requiredHint(isMissing: boolean)}
  {#if showMissing && isMissing}
    <span class="error required">{m.gameForm_required()}</span>
  {/if}
{/snippet}

{#snippet inheritHint(page: string)}
  <p class="hint">{m.gameForm_inheritHint({ page })}</p>
{/snippet}

<form onsubmit={handleSubmit}>
  <div class="tabs" role="tablist">
    {#each tabs as tabItem (tabItem.id)}
      <button type="button" role="tab" aria-selected={activeTab === tabItem.id} class:active={activeTab === tabItem.id} onclick={() => (tab = tabItem.id)}>
        {tabItem.label}
        {#if tabItem.count > 0}
          <span class="count" title={m.gameForm_tabCount({ count: tabItem.count })}>{tabItem.count}</span>
        {/if}
      </button>
    {/each}
  </div>

  {#if activeTab === "general"}
    <label>
      {m.gameForm_nameLabel()}
      <input bind:value={name} placeholder={m.gameForm_namePlaceholder()} aria-invalid={showMissing && missing.name}>
      {@render requiredHint(missing.name)}
    </label>

    <label>
      {m.gameForm_exeLabel()}
      <div class="row">
        <input bind:value={exePath} readonly placeholder={m.gameForm_exePlaceholder()} aria-invalid={showMissing && missing.exe}>
        <button type="button" onclick={pickExe}>{m.gameForm_exeChoose()}</button>
      </div>
      {@render requiredHint(missing.exe)}
    </label>

    <label>
      {m.gameForm_prefixLabel()}
      <PrefixSelect bind:value={prefixPath} invalid={showMissing && missing.prefix}>
        {#snippet first()}
          <option value="" disabled selected>{m.gameForm_prefixChoose()}</option>
        {/snippet}
      </PrefixSelect>
      {#if $prefixes.length === 0}
        <span class="hint">{m.gameForm_prefixEmptyHint()}</span>
      {/if}
      {@render requiredHint(missing.prefix)}
    </label>

    <label>
      {m.gameForm_runnerLabel()}
      <RunnerSelect withLatest bind:value={runner} invalid={showMissing && missing.runner} />
      {#if isProton && !umuId}
        <span class="hint">
          <Message message={m.gameForm_runnerNoProtonfixesHint} parts={{ tab: protonTabLink }} />
        </span>
      {/if}
      {@render requiredHint(missing.runner)}
    </label>

    <label>
      {m.gameForm_envVarsLabel()}
      <textarea placeholder={m.gameForm_envVarsPlaceholder()} bind:value={envVarsText} aria-invalid={wrongEnvLines.length > 0}></textarea>
      {#if wrongEnvLines.length > 0}
        <span class="error">{m.gameForm_envVarsInvalid({ lines: wrongEnvLines.join(", ") })}</span>
      {/if}
      <span class="hint">{m.gameForm_envVarsHint()}</span>
    </label>

    <label>
      {m.gameForm_launchArgsLabel()}
      <input placeholder={m.gameForm_launchArgsPlaceholder()} bind:value={launchArgs}>
    </label>
  {:else if activeTab === "notes"}
    <label>
      {m.gameForm_notesLabel()}
      <textarea class="notes" placeholder={m.gameForm_notesPlaceholder()} bind:value={notes}></textarea>
      <span class="hint">{m.gameForm_notesFormatHint()}</span>
      <span class="hint">{m.gameForm_notesHint()}</span>
    </label>
  {:else if activeTab === "performance"}
    {@render inheritHint(m.nav_performance())}
    <PerformanceEditor value={perfShown} onchange={changePerf} overrides={perfHooks} />
  {:else if activeTab === "graphics"}
    {@render inheritHint(m.nav_graphics())}
    <GraphicsEditor value={gfxShown} onchange={changeGfx} overrides={gfxHooks} compact />
  {:else if activeTab === "overlay"}
    {@render inheritHint(m.nav_overlay())}
    <OverlayEditor value={overlayShown} onchange={changeOverlay} overrides={overlayHooks} />
  {:else if activeTab === "proton"}
    <UmuIdPicker
      {umuId}
      {umuStore}
      {name}
      steamgriddbId={existingGame?.steamgriddb_id ?? null}
      onchange={(id, store) => {
        umuId = id;
        umuStore = store;
      }}
    />
    {@render inheritHint(m.nav_proton())}
    <ProtonEditor
      options={protonOptions}
      values={proton}
      inherited={$protonConfig?.options ?? {}}
      error={backendError(protonOptionsError)}
      onchange={(next) => (proton = next)}
      {fsr4Model}
      inheritedFsr4Model={$protonConfig?.fsr4_model ?? "auto"}
      onFsr4Model={(model) => (fsr4Model = model)}
    />
  {/if}

  {#if showMissing && Object.values(missing).some(Boolean)}
    <p class="error" role="alert">{m.gameForm_missingFields()}</p>
  {/if}
  {#if error}
    <p class="error">{backendError(error)}</p>
  {/if}

  <div class="submit">
    <button type="submit" class="primary" disabled={submitting}>
      {#if submitting}
        {existingGame ? m.gameForm_submitSaving() : m.gameForm_submitAdding()}
      {:else}
        {existingGame ? m.common_save() : m.gameForm_submitAdd()}
      {/if}
    </button>
  </div>
</form>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 1em;
  }

  /* The tabs and the submit button stick to the edges of the dialog's
     scrolling body, so switching tabs and saving never needs a scroll. The
     negative offsets cancel the body's padding. */
  .tabs {
    position: sticky;
    top: -1.2em;
    z-index: 2;
    margin-top: -1.2em;
    padding: 1.2em 0 0.7em;
    background: var(--surface);
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    border-bottom: 1px solid var(--border);
  }

  .submit {
    position: sticky;
    bottom: -1.2em;
    z-index: 1;
    display: flex;
    justify-content: flex-end;
    margin: 0 -1.2em -1.2em;
    padding: 0.9em 1.2em;
    border-top: 1px solid var(--border);
    background: var(--surface);
  }

  .tabs button {
    background: none;
    border-color: transparent;
    color: var(--text-muted);
    min-height: 2.1rem;
    padding: 0 0.8rem;
  }

  .tabs button:hover {
    background: var(--hover);
    color: var(--text-strong);
  }

  .tabs button.active {
    background: var(--active);
    color: var(--text-strong);
  }

  .count {
    min-width: 1.25rem;
    padding: 0 0.35rem;
    border-radius: 999px;
    background: var(--accent);
    color: var(--on-accent);
    font-size: 0.75rem;
    font-weight: 650;
    line-height: 1.25rem;
    text-align: center;
  }

  .row {
    display: flex;
    gap: 0.5em;
  }

  .row input {
    flex: 1;
  }

  textarea {
    min-height: 4em;
    resize: vertical;
  }

  textarea.notes {
    min-height: 22em;
    line-height: 1.5;
  }

  .error {
    color: var(--danger);
  }

  .required {
    font-size: 0.85em;
  }

  .hint {
    color: var(--text-muted);
    font-size: 0.87rem;
    margin: 0;
  }

  .link {
    min-height: 0;
    background: none;
    border: none;
    padding: 0;
    color: var(--text-strong);
    font-size: inherit;
    text-decoration: underline;
  }
</style>
