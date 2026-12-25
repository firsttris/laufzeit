<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import type { Snippet } from "svelte";
  import InfoIcon from "#lib/components/InfoIcon.svelte";

  // One on/off setting with a label and description, plus optional details
  // shown below it (e.g. gamescope's resolution). `overridden`/`onReset` are
  // only passed in the game dialog — see `OverrideHooks`.
  let {
    label,
    description,
    info,
    checked,
    onToggle,
    overridden = false,
    resetTitle,
    onReset,
    children,
  }: {
    label: string;
    description: string;
    info?: string;
    checked: boolean;
    onToggle: (checked: boolean) => void;
    overridden?: boolean;
    resetTitle?: string;
    onReset?: () => void;
    children?: Snippet;
  } = $props();
</script>

<div class={["setting", { overridden }]}>
  <div class="row">
    <div>
      <span class="label">
        {label}
        {#if info}
          <InfoIcon text={info} />
        {/if}
      </span>
      <p class="desc">{description}</p>
    </div>
    <div class="controls">
      {#if overridden && onReset}
        <button type="button" class="small" title={resetTitle} onclick={onReset}>
          {m.common_reset()}
        </button>
      {/if}
      <label class="switch">
        <input type="checkbox" aria-label={label} {checked} onchange={(e) => onToggle(e.currentTarget.checked)}>
        <span class="track"><span class="thumb"></span></span>
      </label>
    </div>
  </div>
  {#if children}
    <div class="details">
      {@render children()}
    </div>
  {/if}
</div>

<style>
  .setting {
    border-radius: var(--radius);
    background: var(--surface);
    border: 1px solid var(--border);
  }

  .setting.overridden {
    border-color: var(--control-line);
  }

  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1.2rem;
    padding: 1rem 1.15rem;
  }

  .label {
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

  .controls {
    display: flex;
    align-items: center;
    gap: 0.6em;
    flex-shrink: 0;
  }

  .switch {
    display: flex;
    flex-direction: row;
    align-items: center;
    cursor: pointer;
    flex-shrink: 0;
  }

  .switch input {
    position: absolute;
    opacity: 0;
    width: 1px;
    height: 1px;
  }

  .track {
    width: 42px;
    height: 24px;
    border-radius: 999px;
    background: var(--border-strong);
    position: relative;
    transition: background-color 0.15s;
  }

  .switch input:checked + .track {
    background: var(--accent);
  }

  .switch input:focus-visible + .track {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .thumb {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    transition:
      transform 0.15s,
      background-color 0.15s;
  }

  .switch input:checked + .track .thumb {
    transform: translateX(18px);
    background: var(--on-accent);
  }

  .details {
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
    padding: 0 1.15rem 1.15rem;
  }

  /* Details that currently render nothing (e.g. gamescope switched off). */
  .details:empty {
    display: none;
  }
</style>
