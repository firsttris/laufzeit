<script lang="ts">
  import Info from "@lucide/svelte/icons/info";
  import * as m from "#lib/paraglide/messages.js";
  import { openLayer } from "#lib/layers.ts";

  let { text }: { text: string } = $props();

  let open = $state(false);
  let root: HTMLElement | undefined;
  let popup: HTMLElement | undefined = $state();
  // Opens to the right of the icon, unless that would run past the
  // window's edge, as for an icon in the right column of a wide page.
  // Measured once, as it opens (before it could be flipped).
  const flip = $derived(!!popup && popup.getBoundingClientRect().right > document.documentElement.clientWidth - 8);

  function toggle() {
    open = !open;
  }

  function handleWindowClick(e: MouseEvent) {
    if (root && !root.contains(e.target as Node)) {
      open = false;
    }
  }

  // Escape closes just this, not the dialog it's in as well.
  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "Tab") open = false;
    if (e.key !== "Escape") return;
    e.stopImmediatePropagation();
    open = false;
  }

  // Only listening while open: a settings page has dozens of these. On top
  // of the dialog, so that one leaves Escape alone even when it hears it
  // first.
  $effect(() => {
    if (!open) return;
    const layer = openLayer();
    window.addEventListener("click", handleWindowClick);
    window.addEventListener("keydown", handleKeydown);
    return () => {
      layer.close();
      window.removeEventListener("click", handleWindowClick);
      window.removeEventListener("keydown", handleKeydown);
    };
  });
</script>

<span class="info-wrap" bind:this={root}>
  <button type="button" class={["info-icon", { active: open }]} onclick={toggle} aria-expanded={open} aria-label={m.common_moreInfo()}>
    <Info size="1rem" aria-hidden="true" />
  </button>
  {#if open}
    <div class={["info-popup", { flip }]} role="tooltip" bind:this={popup}>{text}</div>
  {/if}
</span>

<style>
  .info-wrap {
    position: relative;
    display: inline-block;
  }

  .info-icon {
    width: 1.5rem;
    min-height: 1.5rem;
    margin: -0.2rem 0 -0.2rem 0.15rem;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: transparent;
    color: var(--text-dim);
    vertical-align: middle;
  }

  .info-icon:hover,
  .info-icon.active {
    color: var(--text-strong);
    background: var(--active);
  }

  .info-popup {
    position: absolute;
    top: calc(100% + 0.4em);
    left: 0;
    z-index: 20;
    width: max-content;
    max-width: 320px;
    padding: 0.75rem 0.95rem;
    border-radius: 10px;
    background: var(--popover);
    border: 1px solid var(--border-strong);
    box-shadow: var(--shadow-md);
    color: var(--text);
    font-size: 0.87rem;
    font-weight: 400;
    line-height: 1.5;
  }

  .info-popup.flip {
    left: auto;
    right: 0;
  }
</style>
