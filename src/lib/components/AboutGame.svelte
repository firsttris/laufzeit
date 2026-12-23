<!--
  A game's long description as its makers laid it out in the store: texts with
  pictures and short clips between. It starts folded, however long it is.
-->
<script lang="ts">
  import { aboutStart } from "#lib/about.ts";
  import * as m from "#lib/paraglide/messages.js";
  import type { TextBlock } from "#lib/types.ts";
  import AboutMedia from "./AboutMedia.svelte";

  let { blocks }: { blocks: TextBlock[] } = $props();

  let all = $state(false);
  let start = $derived(aboutStart(blocks));
</script>

<section>
  <h2>{m.details_about()}</h2>
  {#each all ? blocks : start as block (block)}
    {#if block.media}
      <AboutMedia media={block.media} />
    {:else if block.kind === "heading"}
      <h3>{block.text}</h3>
    {:else if block.kind === "item"}
      <p class="item">{block.text}</p>
    {:else}
      <p>{block.text}</p>
    {/if}
  {/each}
  {#if start.length < blocks.length}
    <button type="button" class="ghost more" aria-expanded={all} onclick={() => (all = !all)}>
      {all ? m.details_less() : m.details_more()}
    </button>
  {/if}
</section>

<style>
  section {
    line-height: 1.65;
  }

  h2 {
    margin-bottom: 0.8rem;
    font-size: 1.05rem;
  }

  h3 {
    margin: 1.1rem 0 0.6rem;
    font-size: 0.95rem;
    color: var(--text-strong);
  }

  p {
    margin-bottom: 0.8rem;
  }

  .item {
    margin: 0 0 0.35rem 1.2rem;
    display: list-item;
    list-style: disc;
  }

  .more {
    margin-left: -0.8rem;
  }
</style>
