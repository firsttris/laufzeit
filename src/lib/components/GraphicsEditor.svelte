<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import InfoIcon from "#lib/components/InfoIcon.svelte";
  import SettingToggle from "#lib/components/SettingToggle.svelte";
  import GamescopeFields from "#lib/components/GamescopeFields.svelte";
  import ExtensionHint from "#lib/components/ExtensionHint.svelte";
  import { msgGroup } from "#lib/i18n/msg-groups.ts";
  import { pickMsg } from "#lib/i18n/index.svelte.ts";
  import { graphicsCards, makoAvailable, refreshGraphicsCards, refreshMakoAvailable } from "#lib/stores/graphics.ts";
  import type { OverrideHooks } from "#lib/settings.ts";
  import type { GamescopeSettings, GraphicsConfig, GraphicsOverrides, LaunchMonitor, MakoMode, MakoSettings, VkBasaltSettings } from "#lib/types.ts";

  // Bild — see settings.ts for how the editors are shared between the global
  // page and the game dialog. gamescope, vkBasalt and MAKO are each overridden as
  // a whole block (see `GraphicsOverrides` in models.rs). The monitor
  // and the graphics card are global only, so the game dialog (with
  // `overrides`) leaves them out.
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
      gpu?: string | null;
    }) => void;
    overrides?: OverrideHooks<keyof GraphicsOverrides>;
    // Leaves out the vkBasalt preview, for the narrower game dialog.
    compact?: boolean;
  } = $props();

  const id = $props.id();

  const monitorChoices = $derived<{ value: LaunchMonitor; label: string }[]>([
    { value: "primary", label: m.graphicsEditor_monitorPrimary() },
    { value: "laufzeit", label: m.graphicsEditor_monitorLaufzeit() },
  ]);

  const makoModes: MakoMode[] = ["quality", "balanced", "performance", "extra-performance"];

  onMount(() => {
    refreshMakoAvailable().catch(() => {});
    refreshGraphicsCards().catch(() => {});
  });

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
      <GamescopeFields value={value.gamescope} onchange={(gamescope) => onchange({ gamescope })} />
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
      <div class={["vkbasalt", { compact }]}>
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
          <a href="https://github.com/eugeniosegala/MAKO#use-mako-renderer-directly" target="_blank" rel="noreferrer">MAKO</a>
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
      <div class="choice segmented" role="radiogroup" aria-label={m.graphicsEditor_monitorLabel()}>
        {#each monitorChoices as choice (choice.value)}
          <label class={{ active: value.launch_monitor === choice.value }}>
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
    {#if $graphicsCards.length > 1 || value.gpu}
      <div class="setting">
        <label class="label" for="{id}-gpu">{m.graphicsEditor_gpuLabel()}</label>
        <p class="desc">{m.graphicsEditor_gpuDescription()}</p>
        <select id="{id}-gpu" class="choice" value={value.gpu ?? ""} onchange={(e) => onchange({ gpu: e.currentTarget.value || null })}>
          <option value="">{m.graphicsEditor_gpuAutomatic()}</option>
          {#each $graphicsCards as card (card.id)}
            <option value={card.id}>{card.name}</option>
          {/each}
          {#if value.gpu && !$graphicsCards.some((card) => card.id === value.gpu)}
            <option value={value.gpu}>{m.graphicsEditor_gpuGone({ id: value.gpu })}</option>
          {/if}
        </select>
      </div>
    {/if}
  {/if}
</div>

<style>
  .setting {
    border-radius: var(--radius);
    background: var(--surface);
    border: 1px solid var(--border);
    padding: 1rem 1.15rem;
  }

  .label {
    font-size: 1rem;
    font-weight: 550;
    color: var(--text-strong);
    display: block;
  }

  .desc {
    color: var(--text-muted);
    font-size: 0.87rem;
    margin: 0.2rem 0 0;
    max-width: 62ch;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  @container settings-panel (min-width: 960px) {
    .list {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  .field-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr));
    gap: 0.9rem;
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
      radial-gradient(circle at 25% 30%, #ff9f6b, transparent 45%), radial-gradient(circle at 70% 60%, #8d7bd8, transparent 50%),
      linear-gradient(160deg, #2b2735, #0d0d10 80%);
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

  .choice {
    margin-top: 0.8rem;
  }
</style>
