<!-- A game's notes on its page: the start of long ones, and writing them. -->
<script lang="ts">
  import { tick } from "svelte";
  import Pencil from "@lucide/svelte/icons/pencil";
  import * as m from "#lib/paraglide/messages.js";
  import type { Game } from "#lib/types.ts";
  import NotesDialog from "./NotesDialog.svelte";
  import NotesText from "./NotesText.svelte";

  let { game }: { game: Game } = $props();

  let writing = $state(false);
  let section: HTMLElement;
  let all = $state(false);
  let height = $state(0);
  let shown = $state(0);
  // The few pixels are for rounding, and not worth a button.
  let long = $derived(all || height > shown + 8);

  // The first note replaces the button that opened the dialog, and so does
  // taking the last one away: the keyboard goes on from the new one.
  async function close() {
    writing = false;
    await tick();
    if (document.activeElement === document.body) section.querySelector("button")?.focus();
  }
</script>

<section bind:this={section} class="card-box">
  <header>
    <h2>{m.details_notes()}</h2>
    {#if game.notes}
      <button type="button" class="icon-btn ghost-icon" title={m.details_editNotes()} aria-label={m.details_editNotes()} onclick={() => (writing = true)}>
        <Pencil size="1rem" aria-hidden="true" />
      </button>
    {/if}
  </header>
  {#if game.notes}
    <div class="clip" class:all class:long bind:clientHeight={shown}>
      <div bind:clientHeight={height}>
        <NotesText notes={game.notes} />
      </div>
    </div>
    {#if long}
      <button type="button" class="ghost more" aria-expanded={all} onclick={() => (all = !all)}>{all ? m.details_less() : m.details_more()}</button>
    {/if}
  {:else}
    <button type="button" class="small" onclick={() => (writing = true)}>
      <Pencil size="0.9rem" aria-hidden="true" />
      {m.details_writeNotes()}
    </button>
  {/if}
</section>

<NotesDialog game={writing ? game : null} startEditing onClose={close} />

<style>
  section {
    padding: 1.1rem 1.2rem;
    font-size: 0.93rem;
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin: -0.4rem -0.5rem 0.4rem 0;
    min-height: var(--control-height);
  }

  h2 {
    font-size: 1.05rem;
  }

  .clip {
    max-height: 13rem;
    overflow: hidden;
  }

  .clip.all {
    max-height: none;
  }

  .clip.long:not(.all) {
    mask-image: linear-gradient(to top, transparent, #000 4rem);
  }

  .more {
    margin: 0.4rem 0 -0.4rem -0.8rem;
  }
</style>
