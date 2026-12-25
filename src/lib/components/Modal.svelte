<script lang="ts">
  import X from "@lucide/svelte/icons/x";
  import * as m from "#lib/paraglide/messages.js";
  import type { Snippet } from "svelte";
  import Boundary from "#lib/components/Boundary.svelte";
  import { closesPicker, isTopLayer, openLayer, trapTab } from "#lib/layers.ts";

  let {
    open,
    title,
    onClose,
    wide = false,
    closable = true,
    children,
  }: {
    open: boolean;
    title: string;
    onClose: () => void;
    // For content with side-by-side layouts, like the game settings tabs.
    wide?: boolean;
    // False while the content is in the middle of something it has to
    // see through (e.g. a running installer): Escape, a backdrop click and
    // the close button then do nothing.
    closable?: boolean;
    children: Snippet;
  } = $props();

  function close() {
    if (closable) onClose();
  }

  const titleId = $props.id();
  let panel = $state<HTMLDivElement>();
  let pressedBackdrop = false;

  // Focus moves into the dialog when it opens, and back to whatever had it
  // (usually the button that opened it) when it closes.
  $effect(() => {
    if (!panel) return;
    const opener = document.activeElement;
    panel.focus();
    return () => {
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    };
  });

  // Only the topmost dialog answers Escape and Tab (see `layers`).
  let layer: ReturnType<typeof openLayer> | null = null;
  $effect(() => {
    if (!open) return;
    layer = openLayer();
    return () => {
      layer?.close();
      layer = null;
    };
  });

  /**
   * Moves the dialog to the page's body: a card that isn't drawn off the
   * screen (`content-visibility`) would hold it, and cut it off.
   */
  function onBody(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }

  function handleKeydown(event: KeyboardEvent) {
    if (!layer || !isTopLayer(layer.id)) return;
    if (event.key === "Escape") {
      // A dialog that `onClose` opens (dropping changes?) listens in time to
      // see this same key press; it's handled once.
      if (event.defaultPrevented || closesPicker(event)) return;
      event.preventDefault();
      close();
      return;
    }
    if (panel) trapTab(event, panel);
  }
</script>

<svelte:window onkeydown={open ? handleKeydown : undefined} />

{#if open}
  <!-- Only a click on the backdrop itself closes: neither one inside the panel, nor one that began
       there (selecting text and letting go outside counts as a click on the backdrop). -->
  <div
    use:onBody
    class="backdrop"
    onpointerdown={(e) => (pressedBackdrop = e.target === e.currentTarget)}
    onclick={(e) => e.target === e.currentTarget && pressedBackdrop && close()}
    role="presentation"
  >
    <div bind:this={panel} class="panel" class:wide role="dialog" aria-modal="true" aria-labelledby={titleId} tabindex="-1">
      <header>
        <h2 id={titleId}>{title}</h2>
        <button type="button" class="icon-btn ghost-icon" onclick={close} disabled={!closable} aria-label={m.common_close()}>
          <X size="1.15rem" aria-hidden="true" />
        </button>
      </header>
      <div class="body">
        <Boundary {children} />
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(4, 4, 6, 0.7);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
    padding: 1.5rem;
  }

  .panel {
    outline: none;
    background: var(--surface);
    border: 1px solid var(--border-strong);
    border-radius: 14px;
    /* In rem, to grow with the text in Big Picture. */
    width: min(34.7rem, 100%);
    /* As tall as the window allows; only the body scrolls, so the title
       and close button stay in view however long the content is. */
    max-height: 100%;
    display: flex;
    flex-direction: column;
    box-shadow: var(--shadow-lg);
  }

  .panel.wide {
    width: min(57.4rem, 100%);
  }

  header {
    flex-shrink: 0;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    padding: 0.9rem 0.9rem 0.9rem 1.2rem;
    border-bottom: 1px solid var(--border);
  }

  .body {
    padding: 1.2em;
    overflow-y: auto;
    min-height: 0;
    /* What sticks to its bottom keeps to the panel's round corners. */
    border-radius: 0 0 13px 13px;
  }

  h2 {
    font-size: 1.1rem;
  }
</style>
