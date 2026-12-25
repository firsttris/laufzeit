<!--
  A place in the library's grid or list whose game is only in the page while
  it's near the screen. Elsewhere there's just an empty box of the same size,
  so a library of thousands is as quick as a small one.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { watchNear } from "#lib/nearScreen.ts";

  let { row, near: startsNear, children }: { row: boolean; near: boolean; children: Snippet } = $props();

  // Where it starts; from then on the observer says.
  // svelte-ignore state_referenced_locally
  let near = $state(startsNear);
  let height = $state<number | null>(null);

  const watch = (element: HTMLElement) =>
    watchNear(element, (isNear, lastHeight) => {
      // Not away from under the keyboard, or an open menu.
      if (!isNear && element.contains(document.activeElement)) return;
      // An error under a game makes it higher than the others.
      if (!isNear) height = lastHeight;
      near = isNear;
    });
</script>

<div class={["entry", { row }]} style:height={near || height === null ? undefined : `${height}px`} {@attach watch}>
  {#if near}
    {@render children()}
  {:else if height === null && !row}
    <div class="cover-space"></div>
  {/if}
</div>

<style>
  .entry {
    min-width: 0;
  }

  .row {
    min-height: 4rem;
  }

  .cover-space {
    aspect-ratio: 2 / 3;
  }
</style>
