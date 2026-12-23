<!--
  Which game on Steam a game of the library is: the ones of its name, with
  picture, developer and release, as names aren't unique. A click is the choice.
-->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import * as m from "#lib/paraglide/messages.js";
  import type { SteamGame } from "#lib/types.ts";
  import { backendError, getLocale } from "#lib/i18n/index.svelte.ts";
  import { searchSteamGames } from "#lib/stores/gameInfo.ts";
  import { setSteamGame } from "#lib/stores/libraryMeta.ts";

  let {
    key,
    name,
    current,
    onDone,
  }: {
    // The game's library key.
    key: string;
    name: string;
    // The app its description is from now.
    current: number | null;
    onDone: () => void;
  } = $props();

  let query = $state(untrack(() => name));
  // What the results are for, which the field may have moved on from.
  let searched = $state("");
  let found = $state<SteamGame[]>([]);
  let loading = $state(false);
  let saving = $state(false);
  let error = $state<unknown>(null);

  async function search() {
    const wanted = query.trim();
    if (!wanted || loading) return;
    loading = true;
    error = null;
    found = [];
    try {
      found = await searchSteamGames(wanted, getLocale());
    } catch (e) {
      error = e;
    } finally {
      searched = wanted;
      loading = false;
    }
  }

  onMount(() => {
    search();
  });

  async function choose(appId: number | null) {
    saving = true;
    error = null;
    try {
      await setSteamGame(key, appId);
      onDone();
    } catch (e) {
      error = e;
    } finally {
      saving = false;
    }
  }
</script>

<div class="picker">
  <p class="intro">{m.steamGame_intro()}</p>
  <form
    onsubmit={(e) => {
      e.preventDefault();
      search();
    }}
  >
    <input type="search" placeholder={m.steamGame_search()} aria-label={m.steamGame_search()} bind:value={query}>
    <button type="submit" disabled={loading}>{m.artworkPicker_searchButton()}</button>
  </form>

  <!-- As tall whatever it holds, so nothing moves when the answer comes. -->
  <div class="results">
    {#if error}
      <p class="error" role="alert">{backendError(error)}</p>
    {/if}
    {#if loading}
      <p class="empty" role="status">
        <span class="spin"><LoaderCircle size="1.6rem" aria-hidden="true" /></span>
        <span class="visually-hidden">{m.steamGame_loading()}</span>
      </p>
    {:else if found.length > 0}
      <ul>
        {#each found as { app_id, name, image, developers, release_date } (app_id)}
          <li>
            <button type="button" class="game" aria-current={app_id === current} disabled={saving} onclick={() => choose(app_id)}>
              <span class="image">
                {#if image}
                  <img src={image} alt="" loading="lazy">
                {/if}
              </span>
              <span class="text">
                <strong>{name}</strong>
                <span>{[...developers, release_date].filter(Boolean).join(" · ")}</span>
              </span>
              {#if app_id === current}
                <span class="badge">{m.steamGame_current()}</span>
              {/if}
            </button>
          </li>
        {/each}
      </ul>
    {:else if !error}
      <p class="empty">{m.steamGame_noMatches({ query: searched })}</p>
    {/if}
  </div>

  <button type="button" class="none" disabled={saving} onclick={() => choose(null)}>{m.steamGame_none()}</button>
</div>

<style>
  .picker {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  .intro {
    color: var(--text-muted);
    font-size: 0.92rem;
  }

  form {
    display: flex;
    gap: 0.6rem;
  }

  input {
    flex: 1;
    min-width: 0;
  }

  .results {
    height: min(24rem, 45vh);
    overflow-y: auto;
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .game {
    display: flex;
    justify-content: flex-start;
    align-items: center;
    gap: 0.9rem;
    width: 100%;
    padding: 0.5rem;
    text-align: left;
    background: none;
    border-color: transparent;
  }

  .game:hover:not(:disabled) {
    background: var(--surface-raised);
  }

  .game[aria-current="true"] {
    border-color: var(--border-strong);
  }

  .image {
    flex-shrink: 0;
    width: 8rem;
    aspect-ratio: 231 / 87;
    overflow: hidden;
    border-radius: 6px;
    background: var(--surface-raised);
  }

  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    overflow-wrap: anywhere;
    white-space: normal;
  }

  .text span {
    color: var(--text-muted);
    font-size: 0.87rem;
    font-weight: 400;
  }

  .empty {
    display: grid;
    place-items: center;
    height: 100%;
    color: var(--text-muted);
  }

  .spin :global(svg) {
    animation: spin 0.9s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .error {
    color: var(--danger);
  }

  .none {
    align-self: flex-start;
  }
</style>
