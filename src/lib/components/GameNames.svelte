<!--
  The games a prefix or a runner is used by, on one line of a list: the
  first few by name, each opening its settings, then how many more.
-->
<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import type { Game } from "#lib/types.ts";

  let { games, onEditGame }: { games: Game[]; onEditGame?: (game: Game) => void } = $props();

  const SHOWN = 3;
  const more = $derived(games.length - SHOWN);
</script>

<div class="names" title={games.map((g) => g.name).join(", ")}>
  {#each games.slice(0, SHOWN) as game, i (game.id)}
    {#if i > 0}
      <span class="sep">,</span>
    {/if}
    {#if onEditGame}
      <button type="button" class="name" title={m.prefixManager_editGame()} onclick={() => onEditGame(game)}>{game.name}</button>
    {:else}
      <span class="name">{game.name}</span>
    {/if}
  {:else}
    <span class="unused">{m.prefixManager_unused()}</span>
  {/each}
  {#if more > 0}
    <span class="more">{m.prefixManager_moreGames({ count: more })}</span>
  {/if}
</div>

<style>
  .names {
    display: flex;
    align-items: baseline;
    min-width: 0;
    gap: 0.35em;
    white-space: nowrap;
  }

  .name {
    display: block;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    padding: 0;
    border: none;
    background: none;
    color: inherit;
    font-size: inherit;
    font-weight: inherit;
    line-height: inherit;
    text-align: left;
    text-overflow: ellipsis;
  }

  button.name:hover:not(:disabled) {
    background: none;
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .sep {
    margin-left: -0.35em;
    color: var(--text-muted);
  }

  .unused {
    color: var(--text-muted);
    font-weight: 400;
    font-style: italic;
  }

  .more {
    flex-shrink: 0;
    color: var(--text-muted);
    font-size: 0.9em;
    font-weight: 400;
  }
</style>
