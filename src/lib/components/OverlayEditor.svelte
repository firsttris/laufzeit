<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { msgGroup } from "#lib/i18n/msg-groups.ts";
  import SettingToggle from "#lib/components/SettingToggle.svelte";
  import ExtensionHint from "#lib/components/ExtensionHint.svelte";
  import { COLORS, POSITIONS, PRESETS, type MangoHudPreset } from "#lib/mangohudPresets.ts";
  import type { OverrideHooks } from "#lib/settings.ts";
  import type { MangoHudConfig, MangoHudLayout } from "#lib/types.ts";
  import { pickMsg } from "#lib/i18n/index.svelte.ts";

  // Overlay — see settings.ts for how the editors are shared between the
  // global page and the game dialog. On/off and the look (`layout`) are
  // overridden separately, see `OverlayOverrides` in models.rs.
  let {
    value,
    onchange,
    overrides,
  }: {
    value: MangoHudConfig;
    onchange: (patch: Partial<MangoHudConfig>) => void;
    overrides?: OverrideHooks<"enabled" | "layout">;
  } = $props();

  function applyPreset(preset: MangoHudPreset) {
    onchange({ ...preset.values, preset: preset.key, enabled: true });
  }

  // Any hand-made change turns the preset selection into "custom".
  function setLayout(patch: Partial<MangoHudLayout>) {
    onchange({ ...patch, preset: "custom" });
  }
</script>

<div class="overlay-editor">
  <SettingToggle
    label={m.overlayEditor_mangohudLabel()}
    description={m.overlayEditor_mangohudDescription()}
    checked={value.enabled}
    onToggle={(enabled) => onchange({ enabled })}
    overridden={overrides?.isOverridden("enabled")}
    resetTitle={overrides?.resetTitle("enabled")}
    onReset={overrides && (() => overrides.reset("enabled"))}
  />
  {#if value.enabled}
    <ExtensionHint tool="mangohud" name="MangoHud" />
  {/if}

  <div class="look" class:overridden={overrides?.isOverridden("layout")}>
    <div class="look-header">
      <span class="look-title">
        {m.overlayEditor_lookTitle()}
        {#if value.preset === "custom"}
          <span class="badge">{m.overlayEditor_custom()}</span>
        {/if}
      </span>
      {#if overrides?.isOverridden("layout")}
        <button type="button" class="small" title={overrides.resetTitle("layout")} onclick={() => overrides.reset("layout")}>
          {m.common_reset()}
        </button>
      {/if}
    </div>
    <div class="presets">
      {#each PRESETS as preset (preset.key)}
        <button
          type="button"
          class="preset-card"
          class:active={value.preset === preset.key}
          aria-pressed={value.preset === preset.key}
          onclick={() => applyPreset(preset)}
        >
          <span class="preset-label">{pickMsg(msgGroup.mangohud_presets_label, preset.key)}</span>
          <span class="preset-description">{pickMsg(msgGroup.mangohud_presets_description, preset.key)}</span>
        </button>
      {/each}
    </div>

    <div class="tune-grid">
      <div class="preview-wrap">
        <span class="tune-title">{m.overlayEditor_previewTitle()}</span>
        <div class="preview-screen">
          <div
            class="overlay-box pos-{value.position}"
            class:rounded={value.round_corners}
            class:horizontal={value.horizontal}
            style={`--overlay-color:#${value.theme_color}; --overlay-alpha:${value.background_alpha};`}
          >
            {#if value.show_gpu_name}
              <div class="stat stat-muted">AMD Radeon RX 7900 XTX</div>
            {/if}
            {#if value.show_driver}
              <div class="stat stat-muted">RADV</div>
            {/if}
            {#if value.show_engine_version}
              <div class="stat stat-muted">DXVK 2.3</div>
            {/if}
            {#if value.show_wine}
              <div class="stat stat-muted">Proton-GE 9-20</div>
            {/if}
            {#if value.show_resolution}
              <div class="stat stat-muted">2560x1440</div>
            {/if}
            {#if value.show_fps}
              <div class="stat stat-fps">144 FPS</div>
            {/if}
            {#if value.show_frametime}
              <div class="graph">
                {#each [40, 70, 55, 90, 65, 50, 80, 60] as h (h)}
                  <span style={`height:${h}%`}></span>
                {/each}
              </div>
            {/if}
            {#if value.show_cpu}
              <div class="stat">CPU 46%{value.show_temps ? " · 65°C" : ""}</div>
            {/if}
            {#if value.show_gpu}
              <div class="stat">GPU 62%{value.show_temps ? " · 71°C" : ""}</div>
            {/if}
            {#if value.show_ram}
              <div class="stat">RAM 8.2/16 GB</div>
            {/if}
            {#if value.show_vram}
              <div class="stat">VRAM 4.1/8 GB</div>
            {/if}
            {#if value.show_gamemode || value.show_vkbasalt || value.show_hdr}
              <div class="badges">
                {#if value.show_gamemode}
                  <span class="hud-badge">GameMode</span>
                {/if}
                {#if value.show_vkbasalt}
                  <span class="hud-badge">vkBasalt</span>
                {/if}
                {#if value.show_hdr}
                  <span class="hud-badge">HDR</span>
                {/if}
              </div>
            {/if}
          </div>
        </div>
      </div>

      <div class="controls">
        <div class="look-controls">
          <div class="control-group">
            <span class="tune-title">{m.overlayEditor_positionTitle()}</span>
            <div class="position-grid">
              {#each POSITIONS as pos (pos.value)}
                <button
                  type="button"
                  class="position-btn pos-{pos.value}"
                  class:active={value.position === pos.value}
                  aria-pressed={value.position === pos.value}
                  aria-label={pickMsg(msgGroup.mangohud_positions, pos.value)}
                  title={pickMsg(msgGroup.mangohud_positions, pos.value)}
                  onclick={() => setLayout({ position: pos.value })}
                ></button>
              {/each}
            </div>
          </div>

          <div class="control-group">
            <span class="tune-title">{m.overlayEditor_colorTitle()}</span>
            <div class="colors">
              {#each COLORS as color (color.hex)}
                <button
                  type="button"
                  class="color-swatch"
                  class:active={value.theme_color === color.hex}
                  aria-pressed={value.theme_color === color.hex}
                  aria-label={pickMsg(msgGroup.mangohud_colors, color.hex)}
                  title={pickMsg(msgGroup.mangohud_colors, color.hex)}
                  style={`--swatch-color:#${color.hex}`}
                  onclick={() => setLayout({ theme_color: color.hex })}
                ></button>
              {/each}
            </div>
            <label class="control-group opacity">
              <span class="tune-title">{m.overlayEditor_backgroundOpacity()}</span>
              <input
                type="range"
                min="0"
                max="1"
                step="0.05"
                value={value.background_alpha}
                oninput={(e) => setLayout({ background_alpha: e.currentTarget.valueAsNumber })}
              >
            </label>
          </div>

          <div class="control-group">
            <span class="tune-title">{m.overlayEditor_shapeTitle()}</span>
            <div class="checkbox-list">
              <label class="check">
                <input type="checkbox" checked={value.round_corners} onchange={(e) => setLayout({ round_corners: e.currentTarget.checked })}>
                {m.overlayEditor_roundedCorners()}
              </label>
              <label class="check">
                <input type="checkbox" checked={value.horizontal} onchange={(e) => setLayout({ horizontal: e.currentTarget.checked })}>
                {m.overlayEditor_horizontalLayout()}
              </label>
            </div>
          </div>
        </div>

        <div class="shows">
          <div class="control-group">
            <span class="tune-title">{m.overlayEditor_perfValuesTitle()}</span>
            <div class="checkbox-list">
              <label class="check">
                <input type="checkbox" checked={value.show_fps} onchange={(e) => setLayout({ show_fps: e.currentTarget.checked })}>
                {m.overlayEditor_fpsCounter()}
              </label>
              <label class="check">
                <input type="checkbox" checked={value.show_frametime} onchange={(e) => setLayout({ show_frametime: e.currentTarget.checked })}>
                {m.overlayEditor_frametimeGraph()}
              </label>
              <label class="check">
                <input type="checkbox" checked={value.show_cpu} onchange={(e) => setLayout({ show_cpu: e.currentTarget.checked })}>
                {m.overlayEditor_cpu()}
              </label>
              <label class="check">
                <input type="checkbox" checked={value.show_gpu} onchange={(e) => setLayout({ show_gpu: e.currentTarget.checked })}>
                {m.overlayEditor_gpu()}
              </label>
              <label class="check">
                <input type="checkbox" checked={value.show_ram} onchange={(e) => setLayout({ show_ram: e.currentTarget.checked })}>
                {m.overlayEditor_ram()}
              </label>
              <label class="check">
                <input type="checkbox" checked={value.show_vram} onchange={(e) => setLayout({ show_vram: e.currentTarget.checked })}>
                {m.overlayEditor_vram()}
              </label>
              <label class="check">
                <input type="checkbox" checked={value.show_temps} onchange={(e) => setLayout({ show_temps: e.currentTarget.checked })}>
                {m.overlayEditor_temps()}
              </label>
            </div>
          </div>

          <div class="control-group">
            <span class="tune-title">{m.overlayEditor_statusIconsTitle()}</span>
            <div class="checkbox-list">
              <label class="check">
                <input type="checkbox" checked={value.show_gamemode} onchange={(e) => setLayout({ show_gamemode: e.currentTarget.checked })}>
                {m.overlayEditor_gamemodeActive()}
              </label>
              <label class="check">
                <input type="checkbox" checked={value.show_vkbasalt} onchange={(e) => setLayout({ show_vkbasalt: e.currentTarget.checked })}>
                {m.overlayEditor_vkbasaltActive()}
              </label>
              <label class="check">
                <input type="checkbox" checked={value.show_hdr} onchange={(e) => setLayout({ show_hdr: e.currentTarget.checked })}>
                {m.overlayEditor_hdrActive()}
              </label>
            </div>
          </div>

          <div class="control-group">
            <span class="tune-title">{m.overlayEditor_techInfoTitle()}</span>
            <div class="checkbox-list">
              <label class="check">
                <input type="checkbox" checked={value.show_driver} onchange={(e) => setLayout({ show_driver: e.currentTarget.checked })}>
                {m.overlayEditor_driver()}
              </label>
              <label class="check">
                <input type="checkbox" checked={value.show_engine_version} onchange={(e) => setLayout({ show_engine_version: e.currentTarget.checked })}>
                {m.overlayEditor_engineVersion()}
              </label>
              <label class="check">
                <input type="checkbox" checked={value.show_wine} onchange={(e) => setLayout({ show_wine: e.currentTarget.checked })}>
                {m.overlayEditor_wineVersion()}
              </label>
              <label class="check">
                <input type="checkbox" checked={value.show_gpu_name} onchange={(e) => setLayout({ show_gpu_name: e.currentTarget.checked })}>
                {m.overlayEditor_gpuName()}
              </label>
              <label class="check">
                <input type="checkbox" checked={value.show_resolution} onchange={(e) => setLayout({ show_resolution: e.currentTarget.checked })}>
                {m.overlayEditor_resolution()}
              </label>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</div>

<style>
  .overlay-editor {
    display: flex;
    flex-direction: column;
    gap: 1.2em;
  }

  .look {
    display: flex;
    flex-direction: column;
    gap: 1.2em;
  }

  .look.overridden {
    border-left: 3px solid var(--accent);
    padding-left: 1rem;
  }

  .look-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1em;
  }

  .look-title {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    font-weight: 600;
  }

  .presets {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
    gap: 0.8rem;
  }

  .preset-card {
    flex-direction: column;
    align-items: flex-start;
    justify-content: flex-start;
    gap: 0.3rem;
    padding: 0.9rem 1rem;
    border-color: var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    text-align: left;
  }

  .preset-card.active {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }

  .preset-label {
    font-weight: 550;
    color: var(--text-strong);
  }

  .preset-description {
    color: var(--text-muted);
    font-size: 0.87rem;
    font-weight: 400;
    line-height: 1.4;
  }

  .tune-grid {
    display: grid;
    grid-template-columns: 1.1fr 1fr;
    gap: 1.4em;
    align-items: start;
  }

  @media (max-width: 640px) {
    .tune-grid {
      grid-template-columns: 1fr;
    }
  }

  .tune-title {
    display: block;
    font-size: 0.87rem;
    font-weight: 500;
    color: var(--text-muted);
    margin-bottom: 0.6rem;
  }

  .preview-wrap {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .preview-screen {
    position: relative;
    width: 100%;
    aspect-ratio: 16 / 9;
    min-height: 15rem;
    border-radius: var(--radius);
    overflow: hidden;
    /* A game at dusk: bright and dark parts, to judge the color and background by. */
    background:
      radial-gradient(75% 26% at 40% 100%, #0c0b12 98%, transparent) 0 0 / 100% 100%,
      radial-gradient(circle at 68% 62%, #ffd9a0 0 3.5%, transparent 4%),
      linear-gradient(#1d2036, #51406a 38%, #b0626a 62%, #e29a6c 78%);
    border: 1px solid var(--border);
  }

  .overlay-box {
    position: absolute;
    display: flex;
    flex-direction: column;
    gap: 0.4em;
    padding: 0.7em 0.95em;
    background: rgba(0, 0, 0, var(--overlay-alpha, 0.4));
    color: var(--overlay-color, #fff);
    font-family: var(--mono);
    font-size: 0.8rem;
    line-height: 1.4;
  }

  .overlay-box.rounded {
    border-radius: 8px;
  }

  .overlay-box.horizontal {
    flex-flow: row wrap;
    align-items: center;
    max-width: calc(100% - 2em);
    gap: 0.45em 1.5em;
  }

  .overlay-box.pos-top-left {
    top: 1em;
    left: 1em;
  }

  .overlay-box.pos-top-right {
    top: 1em;
    right: 1em;
    text-align: right;
  }

  .overlay-box.pos-bottom-left {
    bottom: 1em;
    left: 1em;
  }

  .overlay-box.pos-bottom-right {
    bottom: 1em;
    right: 1em;
    text-align: right;
  }

  .stat-fps {
    font-size: 1.4em;
    font-weight: 700;
  }

  .stat-muted {
    opacity: 0.7;
    font-size: 0.9em;
  }

  .badges {
    display: flex;
    gap: 0.3em;
  }

  .hud-badge {
    font-size: 0.85em;
    padding: 0.15em 0.5em;
    border-radius: 999px;
    border: 1px solid currentColor;
    opacity: 0.85;
  }

  .graph {
    display: flex;
    align-items: flex-end;
    gap: 2px;
    height: 18px;
  }

  .graph span {
    width: 4px;
    background: var(--overlay-color, #fff);
    opacity: 0.7;
    border-radius: 1px;
  }

  .controls {
    display: flex;
    flex-direction: column;
    gap: 1.1em;
    min-width: 0;
  }

  .look-controls,
  .shows {
    display: flex;
    flex-direction: column;
    gap: 1.1em;
  }

  .control-group {
    display: flex;
    flex-direction: column;
  }

  .position-grid {
    width: 104px;
    height: 66px;
    border: 1px solid var(--border-strong);
    border-radius: 10px;
    position: relative;
    background: var(--bg);
  }

  .position-btn {
    position: absolute;
    width: 18px;
    min-height: 18px;
    border-radius: 5px;
    border: 1px solid var(--control-line);
    background: var(--surface-raised);
    padding: 0;
  }

  .position-btn.active {
    background: var(--accent);
    border-color: var(--accent);
  }

  .position-btn.pos-top-left {
    top: 5px;
    left: 5px;
  }

  .position-btn.pos-top-right {
    top: 5px;
    right: 5px;
  }

  .position-btn.pos-bottom-left {
    bottom: 5px;
    left: 5px;
  }

  .position-btn.pos-bottom-right {
    bottom: 5px;
    right: 5px;
  }

  .colors {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    padding: 0.2rem 0;
  }

  .color-swatch {
    flex-shrink: 0;
    width: 1.9rem;
    min-height: 1.9rem;
    border-radius: 50%;
    background: var(--swatch-color);
    border: 1px solid var(--border-strong);
    padding: 0;
  }

  .color-swatch.active {
    box-shadow:
      0 0 0 2px var(--bg),
      0 0 0 4px var(--accent);
  }

  .checkbox-list {
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }

  .opacity {
    margin-top: 1rem;
  }

  /* A maximized window: a big preview, and all options beside it in one box: how it looks above what
     it shows, both in the same three columns with a line between them. */
  @container settings-panel (min-width: 960px) {
    .tune-grid {
      grid-template-columns: minmax(0, 0.65fr) minmax(0, 1.35fr);
      gap: 1rem;
    }

    .controls {
      gap: 0;
      margin-top: 1.9rem;
      border: 1px solid var(--border);
      border-radius: var(--radius);
      background: var(--surface);
    }

    .look-controls,
    .shows {
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: 0;
    }

    .shows {
      flex: 1;
      border-top: 1px solid var(--border);
    }

    :is(.look-controls, .shows) > .control-group {
      min-width: 0;
      padding: 1.1rem 1.1rem 1.25rem;
    }

    :is(.look-controls, .shows) > .control-group + .control-group {
      border-left: 1px solid var(--border);
    }
  }

  @container settings-panel (min-width: 1400px) {
    .tune-grid {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
      align-items: stretch;
    }
  }

  .color-swatch:hover:not(:disabled) {
    background: var(--swatch-color);
  }
</style>
