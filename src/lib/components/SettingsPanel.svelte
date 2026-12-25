<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import * as m from "#lib/paraglide/messages.js";
  import type { Snippet } from "svelte";

  // Frame for a global settings page: heading, intro and the category's
  // editor, the full width of the window. While the page's draft differs
  // from what's saved (`changed`), a bar to save or drop it sticks to the
  // window's bottom, however far the page is scrolled.
  let {
    title,
    hint,
    changed,
    saving,
    saved,
    error,
    onSave,
    onDiscard,
    children,
  }: {
    title: string;
    hint: string;
    changed: boolean;
    saving: boolean;
    saved: boolean;
    error: string;
    onSave: () => void;
    onDiscard: () => void;
    children: Snippet;
  } = $props();
</script>

<header class="page-header">
  <div>
    <h1>{title}</h1>
    <p class="subtitle">{hint}</p>
  </div>
</header>

<section class="panel">
  {@render children()}

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}

  <div class={["save-row", { shown: changed || saving }]}>
    {#if changed || saving}
      <span class="unsaved">{m.settingsPanel_unsaved()}</span>
      <button type="button" class="ghost" disabled={saving} onclick={onDiscard}>{m.unsaved_discard()}</button>
      <button type="button" class="primary" disabled={saving} onclick={onSave}>
        {saving ? m.common_saving() : m.settingsPanel_saveChanges()}
      </button>
    {:else if saved}
      <span class="saved" role="status"><Check size="1.1em" aria-hidden="true" />{m.common_saved()}</span>
    {/if}
  </div>
</section>

<style>
  /* Two lines, also for an intro that needs one: the settings start equally far down on every page. */
  .subtitle {
    min-height: 3em;
    line-height: 1.5;
    text-wrap: pretty;
  }

  .panel {
    display: flex;
    flex-direction: column;
    gap: 1.4rem;
    /* The editors inside lay themselves out in columns once the panel is wide. */
    container: settings-panel / inline-size;
  }

  .error {
    color: var(--danger);
  }

  .save-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    min-height: 3.4rem;
  }

  .save-row.shown {
    position: sticky;
    bottom: -1.2rem;
    z-index: 5;
    padding: 0.5rem 0.6rem 0.5rem 1.1rem;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--popover);
    box-shadow: var(--shadow-md);
  }

  .unsaved {
    margin-right: auto;
  }

  .saved {
    display: inline-flex;
    align-items: center;
    gap: 0.4em;
    color: var(--success);
  }
</style>
