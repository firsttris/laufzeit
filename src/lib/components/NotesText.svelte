<!-- A game's notes, formatted (see notes.ts). -->
<script lang="ts">
  import Square from "@lucide/svelte/icons/square";
  import SquareCheck from "@lucide/svelte/icons/square-check";
  import { parseItem, parseNotes, parseSpans } from "#lib/notes.ts";

  let { notes }: { notes: string } = $props();

  let blocks = $derived(parseNotes(notes));
</script>

{#snippet line(text: string)}
  {#each parseSpans(text) as span, i (i)}
    {#if span.kind === "bold"}
      <strong>{span.text}</strong>
    {:else if span.kind === "italic"}
      <em>{span.text}</em>
    {:else if span.kind === "code"}
      <code>{span.text}</code>
    {:else if span.kind === "link"}
      <a href={span.href} target="_blank" rel="noreferrer">{span.text}</a>
    {:else}
      {span.text}
    {/if}
  {/each}
{/snippet}

<div class="notes">
  {#each blocks as block, i (i)}
    {#if block.kind === "heading"}
      <h4>{@render line(block.text)}</h4>
    {:else if block.kind === "list"}
      <svelte:element this={block.numbers ? "ol" : "ul"} class="list">
        {#each block.items as item, j (j)}
          {const { done, text } = $derived(parseItem(item))}
          <li value={block.numbers?.[j]} class={{ check: done !== null, done }}>
            {#if done !== null}
              <span class="box">
                {#if done}
                  <SquareCheck size="1em" aria-hidden="true" />
                {:else}
                  <Square size="1em" aria-hidden="true" />
                {/if}
              </span>
            {/if}
            {@render line(text)}
          </li>
        {/each}
      </svelte:element>
    {:else}
      <p>{@render line(block.text)}</p>
    {/if}
  {/each}
</div>

<style>
  /* Selectable, so a login in the notes can be copied. */
  .notes {
    display: flex;
    flex-direction: column;
    gap: 0.6em;
    line-height: 1.55;
    overflow-wrap: anywhere;
    user-select: text;
    -webkit-user-select: text;
  }

  p {
    white-space: pre-line;
  }

  h4 {
    margin: 0.5em 0 0;
    font-size: 0.95em;
    font-weight: 600;
    color: var(--text-strong);
  }

  h4:first-child {
    margin-top: 0;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 0.3em;
    margin: 0;
    padding-left: 1.2em;
  }

  /* Room for "17.", which the box on the game's page would cut off. */
  ol.list {
    padding-left: 1.9em;
  }

  .check {
    position: relative;
    list-style: none;
  }

  .box {
    position: absolute;
    left: -1.35em;
    top: 0.2em;
    display: inline-flex;
    color: var(--text-muted);
  }

  .done {
    color: var(--text-muted);
  }

  code {
    padding: 0.1em 0.35em;
    border-radius: 4px;
    background: var(--surface-raised);
    font-family: var(--mono);
    font-size: 0.9em;
  }
</style>
