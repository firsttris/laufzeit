<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import InfoIcon from "#lib/components/InfoIcon.svelte";
  import SettingToggle from "#lib/components/SettingToggle.svelte";
  import ExtensionHint from "#lib/components/ExtensionHint.svelte";
  import { msgGroup } from "#lib/i18n/msg-groups.ts";
  import { pickMsg } from "#lib/i18n/index.svelte.ts";
  import { makoAvailable, refreshMakoAvailable } from "#lib/stores/graphics.ts";
  import type { OverrideHooks } from "#lib/settings.ts";
  import type {
    GamescopeFilter,
    GamescopeSettings,
    GraphicsConfig,
    GraphicsOverrides,
    LaunchMonitor,
    MakoMode,
    MakoSettings,
    VkBasaltSettings,
  } from "#lib/types.ts";

  // Bild — see settings.ts for how the editors are shared between the global
  // page and the game dialog. gamescope, vkBasalt and MAKO are each overridden as
  // a whole block (see `GraphicsOverrides` in models.rs). The monitor choice
  // is global only, so the game dialog (with `overrides`) leaves it out.
  let {
    value,
    onchange,
    overrides,
    compact = false,
  }: {
    value: GraphicsConfig;
    onchange: (patch: {
      gamescope?: Partial<GamescopeSettings>;
      vkbasalt?: Partial<VkBasaltSettings>;
      mako?: Partial<MakoSettings>;
      launch_monitor?: LaunchMonitor;
    }) => void;
    overrides?: OverrideHooks<keyof GraphicsOverrides>;
    // Leaves out the vkBasalt preview, for the narrower game dialog.
    compact?: boolean;
  } = $props();

  const monitorChoices: { value: LaunchMonitor; label: string }[] = [
    { value: "primary", label: m.graphicsEditor_monitorPrimary() },
    { value: "laufzeit", label: m.graphicsEditor_monitorLaufzeit() },
  ];

  const filters: GamescopeFilter[] = ["fsr", "nis", "linear", "nearest", "pixel", "integer"];
  const makoModes: MakoMode[] = ["quality", "balanced", "performance", "extra-performance"];
  const sharpens = $derived(value.gamescope.filter === "fsr" || value.gamescope.filter === "nis");
  // What gamescope uses on its own: 2 on its scale, where 0 is the sharpest.
  const DEFAULT_SHARPNESS = 18;

  onMount(() => {
    refreshMakoAvailable().catch(() => {});
  });

  // Emptied number inputs read as NaN; 0 is no valid size or limit either.
  function numberOrNull(input: HTMLInputElement): number | null {
    const n = input.valueAsNumber;
    return Number.isFinite(n) && n > 0 ? n : null;
  }

  const previewFilter = $derived.by(() => {
    const vk = value.vkbasalt;
    let filter = "";
    if (vk.sharpen) {
      filter += ` contrast(${1 + vk.sharpness * 0.35}) saturate(${1 + vk.sharpness * 0.2})`;
    }
    if (vk.smaa) filter += " blur(0.4px)";
    return filter.trim() || "none";
  });
</script>

<div class="list">
  <SettingToggle
    label={m.graphicsEditor_gamescopeLabel()}
    description={m.graphicsEditor_gamescopeDescription()}
    info={m.graphicsEditor_gamescopeInfo()}
    checked={value.gamescope.enabled}
    onToggle={(enabled) => onchange({ gamescope: { enabled } })}
    overridden={overrides?.isOverridden("gamescope")}
    resetTitle={overrides?.resetTitle("gamescope")}
    onReset={overrides && (() => overrides.reset("gamescope"))}
  >
    {#if value.gamescope.enabled}
      <ExtensionHint tool="gamescope" name="Gamescope" />
      <div class="field-grid">
        <label>
          {m.graphicsEditor_widthLabel()}
          <input
            type="number"
            min="0"
            placeholder={m.graphicsEditor_widthPlaceholder()}
            value={value.gamescope.width ?? ""}
            oninput={(e) => onchange({ gamescope: { width: numberOrNull(e.currentTarget) } })}
          >
        </label>
        <label>
          {m.graphicsEditor_heightLabel()}
          <input
            type="number"
            min="0"
            placeholder={m.graphicsEditor_heightPlaceholder()}
            value={value.gamescope.height ?? ""}
            oninput={(e) => onchange({ gamescope: { height: numberOrNull(e.currentTarget) } })}
          >
        </label>
        <label>
          {m.graphicsEditor_outputWidthLabel()}
          <input
            type="number"
            min="0"
            placeholder={m.graphicsEditor_outputPlaceholder()}
            value={value.gamescope.output_width ?? ""}
            oninput={(e) => onchange({ gamescope: { output_width: numberOrNull(e.currentTarget) } })}
          >
        </label>
        <label>
          {m.graphicsEditor_outputHeightLabel()}
          <input
            type="number"
            min="0"
            placeholder={m.graphicsEditor_outputPlaceholder()}
            value={value.gamescope.output_height ?? ""}
            oninput={(e) => onchange({ gamescope: { output_height: numberOrNull(e.currentTarget) } })}
          >
        </label>
        <label>
          {m.graphicsEditor_filterLabel()}
          <select
            value={value.gamescope.filter ?? ""}
            onchange={(e) => onchange({ gamescope: { filter: (e.currentTarget.value || null) as GamescopeFilter | null } })}
          >
            <option value="">{pickMsg(msgGroup.gamescopeFilters, "default")}</option>
            {#each filters as filter (filter)}
              <option value={filter}>{pickMsg(msgGroup.gamescopeFilters, filter)}</option>
            {/each}
          </select>
        </label>
        <label>
          {m.graphicsEditor_fpsLimitLabel()}
          <input
            type="number"
            min="0"
            placeholder={m.graphicsEditor_fpsLimitPlaceholder()}
            value={value.gamescope.fps_limit ?? ""}
            oninput={(e) => onchange({ gamescope: { fps_limit: numberOrNull(e.currentTarget) } })}
          >
        </label>
      </div>
      {#if sharpens}
        <label>
          {m.graphicsEditor_filterSharpnessLabel({ value: value.gamescope.sharpness ?? DEFAULT_SHARPNESS })}
          <input
            type="range"
            min="0"
            max="20"
            step="1"
            value={value.gamescope.sharpness ?? DEFAULT_SHARPNESS}
            oninput={(e) => onchange({ gamescope: { sharpness: e.currentTarget.valueAsNumber } })}
          >
        </label>
      {/if}
      <p class="desc">{m.graphicsEditor_scalingHint()}</p>
      <label class="check">
        <input type="checkbox" checked={value.gamescope.fullscreen} onchange={(e) => onchange({ gamescope: { fullscreen: e.currentTarget.checked } })}>
        {m.graphicsEditor_forceFullscreen()}
      </label>
    {/if}
  </SettingToggle>

  <SettingToggle
    label={m.graphicsEditor_vkbasaltLabel()}
    description={m.graphicsEditor_vkbasaltDescription()}
    info={m.graphicsEditor_vkbasaltInfo()}
    checked={value.vkbasalt.enabled}
    onToggle={(enabled) => onchange({ vkbasalt: { enabled } })}
    overridden={overrides?.isOverridden("vkbasalt")}
    resetTitle={overrides?.resetTitle("vkbasalt")}
    onReset={overrides && (() => overrides.reset("vkbasalt"))}
  >
    {#if value.vkbasalt.enabled}
      <ExtensionHint tool="vkbasalt" name="vkBasalt" />
      <div class="vkbasalt" class:compact>
        {#if !compact}
          <div class="preview">
            <span class="title">{m.graphicsEditor_previewTitle()}</span>
            <div class="preview-screen">
              <div class="preview-image" style={`filter:${previewFilter}`}></div>
            </div>
          </div>
        {/if}
        <div class="effects">
          <div class="check-row">
            <label class="check">
              <input type="checkbox" checked={value.vkbasalt.sharpen} onchange={(e) => onchange({ vkbasalt: { sharpen: e.currentTarget.checked } })}>
              {m.graphicsEditor_sharpenLabel()}
            </label>
            <InfoIcon text={m.graphicsEditor_sharpenInfo()} />
          </div>
          {#if value.vkbasalt.sharpen}
            <label class="sharpness">
              {m.graphicsEditor_sharpnessLabel({ value: value.vkbasalt.sharpness.toFixed(2) })}
              <input
                type="range"
                min="0"
                max="1"
                step="0.05"
                value={value.vkbasalt.sharpness}
                oninput={(e) => onchange({ vkbasalt: { sharpness: e.currentTarget.valueAsNumber } })}
              >
            </label>
          {/if}
          <div class="check-row">
            <label class="check">
              <input type="checkbox" checked={value.vkbasalt.smaa} onchange={(e) => onchange({ vkbasalt: { smaa: e.currentTarget.checked } })}>
              {m.graphicsEditor_smaaLabel()}
            </label>
            <InfoIcon text={m.graphicsEditor_smaaInfo()} />
          </div>
        </div>
      </div>
    {/if}
  </SettingToggle>

  <SettingToggle
    label={m.graphicsEditor_makoLabel()}
    description={m.graphicsEditor_makoDescription()}
    info={m.graphicsEditor_makoInfo()}
    checked={value.mako.enabled}
    onToggle={(enabled) => onchange({ mako: { enabled } })}
    overridden={overrides?.isOverridden("mako")}
    resetTitle={overrides?.resetTitle("mako")}
    onReset={overrides && (() => overrides.reset("mako"))}
  >
    {#if value.mako.enabled}
      {#if $makoAvailable === false}
        <p class="desc">
          {m.graphicsEditor_makoMissing()}
          <a href="https://github.com/eugeniosegala/MAKO#use-mako-renderer-directly" target="_blank" rel="noreferrer">MAKO ↗</a>
        </p>
      {/if}
      <div class="field-grid">
        <label>
          {m.graphicsEditor_makoMultiplierLabel()}
          <select value={value.mako.multiplier} onchange={(e) => onchange({ mako: { multiplier: Number(e.currentTarget.value) } })}>
            {#each [2, 3, 4, 5] as factor (factor)}
              <option value={factor}>{factor}×</option>
            {/each}
          </select>
        </label>
        <label>
          {m.graphicsEditor_makoModeLabel()}
          <select value={value.mako.mode} onchange={(e) => onchange({ mako: { mode: e.currentTarget.value as MakoMode } })}>
            {#each makoModes as mode (mode)}
              <option value={mode}>{pickMsg(msgGroup.makoModes, mode)}</option>
            {/each}
          </select>
        </label>
      </div>
    {/if}
  </SettingToggle>

  {#if !overrides}
    <div class="setting">
      <span class="label">
        {m.graphicsEditor_monitorLabel()}
        <InfoIcon text={m.graphicsEditor_monitorInfo()} />
      </span>
      <p class="desc">{m.graphicsEditor_monitorDescription()}</p>
      <div class="choice" role="radiogroup" aria-label={m.graphicsEditor_monitorLabel()}>
        {#each monitorChoices as choice (choice.value)}
          <label class:active={value.launch_monitor === choice.value}>
            <input
              type="radio"
              name="launch-monitor"
              checked={value.launch_monitor === choice.value}
              onchange={() => onchange({ launch_monitor: choice.value })}
            >
            {choice.label}
          </label>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .setting {
    border-radius: 10px;
    background: var(--surface-raised);
    border: 1px solid var(--border);
    padding: 0.7em 0.9em;
  }

  .label {
    font-weight: 600;
    color: var(--text);
    display: block;
  }

  .desc {
    color: var(--text-muted);
    font-size: 0.82em;
    margin: 0.25em 0 0;
    max-width: 52ch;
  }

  .choice {
    display: inline-flex;
    margin-top: 0.7em;
    border: 1px solid var(--border);
    border-radius: 8px;
    overflow: hidden;
  }

  .choice label {
    display: flex;
    flex-direction: row;
    align-items: center;
    padding: 0.35em 0.9em;
    font-size: 0.9em;
    cursor: pointer;
    color: var(--text-muted);
  }

  .choice label + label {
    border-left: 1px solid var(--border);
  }

  .choice label.active {
    background: var(--accent);
    color: #fff;
  }

  .choice label:has(input:focus-visible) {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .choice input {
    position: absolute;
    opacity: 0;
    width: 1px;
    height: 1px;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 0.7em;
  }

  @container settings-panel (min-width: 960px) {
    .list {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      align-items: start;
    }
  }

  .field-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(8em, 1fr));
    gap: 0.7em;
  }

  .field-grid input,
  .field-grid select {
    width: 100%;
  }

  .check {
    display: flex;
    flex-direction: row;
    align-items: center;
    gap: 0.5em;
    font-size: 0.9em;
    color: var(--text);
  }

  .check input {
    width: auto;
    padding: 0;
  }

  .check-row {
    display: flex;
    align-items: center;
    gap: 0.5em;
  }

  .vkbasalt {
    display: grid;
    grid-template-columns: 1.1fr 1fr;
    gap: 1.4em;
    align-items: start;
  }

  .vkbasalt.compact {
    grid-template-columns: 1fr;
  }

  @media (max-width: 640px) {
    .vkbasalt {
      grid-template-columns: 1fr;
    }
  }

  .title {
    display: block;
    font-size: 0.85em;
    color: var(--text-muted);
    margin-bottom: 0.5em;
  }

  .preview {
    min-width: 0;
  }

  .preview-screen {
    width: 100%;
    height: 200px;
    border-radius: var(--radius);
    overflow: hidden;
    border: 1px solid var(--border);
  }

  .preview-image {
    width: 100%;
    height: 100%;
    background:
      radial-gradient(circle at 25% 30%, #ff9f6b, transparent 45%), radial-gradient(circle at 70% 60%, #5b8cff, transparent 50%),
      linear-gradient(160deg, #1c2436, #0b0d13 80%);
    transition: filter 0.15s;
  }

  .effects {
    display: flex;
    flex-direction: column;
    gap: 0.7em;
    min-width: 0;
  }

  .sharpness {
    padding-left: 1.6em;
  }
</style>
