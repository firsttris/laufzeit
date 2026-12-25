<!-- What Gamescope is started with, on the graphics page and in the game dialog. -->
<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import ExtensionHint from "#lib/components/ExtensionHint.svelte";
  import InfoIcon from "#lib/components/InfoIcon.svelte";
  import { msgGroup } from "#lib/i18n/msg-groups.ts";
  import { pickMsg } from "#lib/i18n/index.svelte.ts";
  import type { GamescopeFilter, GamescopeSettings } from "#lib/types.ts";

  let {
    value,
    onchange,
  }: {
    value: GamescopeSettings;
    onchange: (patch: Partial<GamescopeSettings>) => void;
  } = $props();

  const filters: GamescopeFilter[] = ["fsr", "nis", "linear", "nearest", "pixel", "integer"];
  const sharpens = $derived(value.filter === "fsr" || value.filter === "nis");
  // What gamescope uses on its own: 2 on its scale, where 0 is the sharpest.
  const DEFAULT_SHARPNESS = 18;
  const switches = $derived([
    { key: "hdr", label: m.graphicsEditor_gamescopeHdr(), info: m.graphicsEditor_gamescopeHdrInfo() },
    { key: "adaptive_sync", label: m.graphicsEditor_gamescopeVrr(), info: m.graphicsEditor_gamescopeVrrInfo() },
    { key: "grab_cursor", label: m.graphicsEditor_gamescopeGrab(), info: m.graphicsEditor_gamescopeGrabInfo() },
  ] as const);

  // Emptied number inputs read as NaN; 0 is no valid size or limit either.
  function numberOrNull(input: HTMLInputElement): number | null {
    const n = input.valueAsNumber;
    return Number.isFinite(n) && n > 0 ? n : null;
  }
</script>

<ExtensionHint tool="gamescope" name="Gamescope" />
<div class="field-grid">
  <label>
    {m.graphicsEditor_widthLabel()}
    <input
      type="number"
      min="0"
      placeholder={m.graphicsEditor_widthPlaceholder()}
      value={value.width ?? ""}
      oninput={(e) => onchange({ width: numberOrNull(e.currentTarget) })}
    >
  </label>
  <label>
    {m.graphicsEditor_heightLabel()}
    <input
      type="number"
      min="0"
      placeholder={m.graphicsEditor_heightPlaceholder()}
      value={value.height ?? ""}
      oninput={(e) => onchange({ height: numberOrNull(e.currentTarget) })}
    >
  </label>
  <label>
    {m.graphicsEditor_outputWidthLabel()}
    <input
      type="number"
      min="0"
      placeholder={m.graphicsEditor_outputPlaceholder()}
      value={value.output_width ?? ""}
      oninput={(e) => onchange({ output_width: numberOrNull(e.currentTarget) })}
    >
  </label>
  <label>
    {m.graphicsEditor_outputHeightLabel()}
    <input
      type="number"
      min="0"
      placeholder={m.graphicsEditor_outputPlaceholder()}
      value={value.output_height ?? ""}
      oninput={(e) => onchange({ output_height: numberOrNull(e.currentTarget) })}
    >
  </label>
  <label>
    {m.graphicsEditor_filterLabel()}
    <select value={value.filter ?? ""} onchange={(e) => onchange({ filter: (e.currentTarget.value || null) as GamescopeFilter | null })}>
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
      value={value.fps_limit ?? ""}
      oninput={(e) => onchange({ fps_limit: numberOrNull(e.currentTarget) })}
    >
  </label>
</div>
{#if sharpens}
  <label>
    {m.graphicsEditor_filterSharpnessLabel({ value: value.sharpness ?? DEFAULT_SHARPNESS })}
    <input
      type="range"
      min="0"
      max="20"
      step="1"
      value={value.sharpness ?? DEFAULT_SHARPNESS}
      oninput={(e) => onchange({ sharpness: e.currentTarget.valueAsNumber })}
    >
  </label>
{/if}
<p class="desc">{m.graphicsEditor_scalingHint()}</p>
<label class="check">
  <input type="checkbox" checked={value.fullscreen} onchange={(e) => onchange({ fullscreen: e.currentTarget.checked })}>
  {m.graphicsEditor_forceFullscreen()}
</label>
{#each switches as { key, label, info } (key)}
  <div class="check-row">
    <label class="check">
      <input type="checkbox" checked={value[key]} onchange={(e) => onchange({ [key]: e.currentTarget.checked })}>
      {label}
    </label>
    <InfoIcon text={info} />
  </div>
{/each}
<label>
  {m.graphicsEditor_gamescopeArgs()}
  <input placeholder={m.graphicsEditor_gamescopeArgsPlaceholder()} value={value.extra_args} oninput={(e) => onchange({ extra_args: e.currentTarget.value })}>
</label>

<style>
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

  .desc {
    color: var(--text-muted);
    font-size: 0.87rem;
    margin: 0.2rem 0 0;
    max-width: 62ch;
  }
</style>
