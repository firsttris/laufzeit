<!-- Where a game and its prefix are, on its page. A click opens the folder. -->
<script lang="ts">
  import { revealItemsInDir } from "@tauri-apps/plugin-opener";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import * as m from "#lib/paraglide/messages.js";
  import { attempt } from "#lib/stores/actionError.ts";
  import type { Game } from "#lib/types.ts";

  let {
    game,
    added,
    onShowPrefix,
  }: {
    game: Game;
    // When it came into the library, written out.
    added: string | null;
    // To the prefixes page, at this game's prefix.
    onShowPrefix?: (path: string) => void;
  } = $props();

  const openGame = () => attempt(() => revealItemsInDir(game.exe_path));

  // Into the prefix rather than the folder it's in, once there's something.
  const openPrefix = () => attempt(() => revealItemsInDir(`${game.prefix_path}/drive_c`).catch(() => revealItemsInDir(game.prefix_path)));
</script>

<section class="card-box">
  <h2>{m.details_setup()}</h2>
  {#each [
    { label: m.details_gameFolder(), path: game.exe_path, open: openGame },
    { label: m.details_prefix(), path: game.prefix_path, open: openPrefix },
  ] as { label, path, open } (label)}
    <button type="button" class="folder" title={`${m.details_openFolder()}: ${path}`} onclick={open}>
      <FolderOpen size="1.1rem" aria-hidden="true" />
      <span class="text">
        <span class="label">{label}</span>
        <span class="path"><bdi>{path}</bdi></span>
      </span>
    </button>
  {/each}
  <div class="foot">
    {#if onShowPrefix}
      <button type="button" class="link" onclick={() => onShowPrefix(game.prefix_path)}>{m.details_showPrefix()}</button>
    {/if}
    {#if added}
      <span>{m.details_addedOn({ date: added })}</span>
    {/if}
  </div>
</section>

<style>
  section {
    padding: 1.1rem 1.2rem;
  }

  h2 {
    margin-bottom: 0.6rem;
    font-size: 1.05rem;
  }

  .folder {
    display: flex;
    justify-content: flex-start;
    gap: 0.8rem;
    width: calc(100% + 1.2rem);
    margin: 0 -0.6rem;
    padding: 0.45rem 0.6rem;
    border-color: transparent;
    background: none;
    color: var(--text-muted);
    text-align: left;
  }

  .folder:hover {
    background: var(--hover);
    color: var(--text-strong);
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .label {
    color: var(--text);
    font-size: 0.93rem;
  }

  /* Cut off at its start: the end tells the folders apart. */
  .path {
    overflow: hidden;
    direction: rtl;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--mono);
    font-size: 0.8rem;
    font-weight: 400;
    color: var(--text-muted);
  }

  .foot {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 0.3rem 1rem;
    margin-top: 0.6rem;
    font-size: 0.87rem;
    color: var(--text-muted);
  }

  .link {
    min-height: 0;
    padding: 0;
    border: none;
    background: none;
    font-size: inherit;
    color: var(--text-muted);
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .link:hover {
    background: none;
    color: var(--text-strong);
  }
</style>
