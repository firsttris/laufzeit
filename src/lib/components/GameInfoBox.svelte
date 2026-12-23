<!--
  Who made a game, when it came out and the like, on its page. From here the
  user says which game it is when that's another one's.
-->
<script lang="ts">
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import * as m from "#lib/paraglide/messages.js";
  import type { GameInfo } from "#lib/types.ts";
  import { getLocale } from "#lib/i18n/index.svelte.ts";
  import { steamAppAt } from "#lib/stores/gameInfo.ts";
  import Modal from "./Modal.svelte";
  import SteamGamePicker from "./SteamGamePicker.svelte";

  let {
    key,
    name,
    info,
  }: {
    // The game's library key.
    key: string;
    name: string;
    info: GameInfo | null;
  } = $props();

  let picking = $state(false);

  // GOG gives a plain date; Steam has written it out already.
  const released = $derived.by(() => {
    const text = info?.release_date ?? null;
    if (!text || !/^\d{4}-\d{2}-\d{2}$/.test(text)) return text;
    return new Date(`${text}T12:00:00`).toLocaleDateString(getLocale(), { dateStyle: "long" });
  });
</script>

<section class="card-box">
  <h2>{m.details_info()}</h2>
  {#if info}
    <dl>
      {#each [
        [m.details_developer(), info.developers],
        [m.details_publisher(), info.publishers],
        [m.details_genres(), info.genres],
      ] as const as [label, values] (label)}
        {#if values.length > 0}
          <dt>{label}</dt>
          <dd>{values.join(", ")}</dd>
        {/if}
      {/each}
      {#if released}
        <dt>{m.details_release()}</dt>
        <dd>{released}</dd>
      {/if}
      {#if info.metacritic}
        <dt>Metacritic</dt>
        <dd>{info.metacritic} / 100</dd>
      {/if}
    </dl>
  {:else}
    <p>{m.details_infoNone()}</p>
  {/if}
  <div class="foot">
    {#if info?.page_url}
      <a href={info.page_url} target="_blank" rel="noreferrer">
        {m.details_storePage({ store: info.source })}
        <ExternalLink size="0.9rem" aria-hidden="true" />
      </a>
    {/if}
    <button type="button" onclick={() => (picking = true)}>{info ? m.details_wrongGame() : m.details_findGame()}</button>
  </div>
</section>

<Modal open={picking} title={m.steamGame_title()} onClose={() => (picking = false)}>
  <SteamGamePicker {key} {name} current={steamAppAt(info?.page_url)} onDone={() => (picking = false)} />
</Modal>

<style>
  section {
    padding: 1.1rem 1.2rem;
  }

  h2 {
    margin-bottom: 0.8rem;
    font-size: 1.05rem;
  }

  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 0.5rem 1.2rem;
    margin: 0;
    font-size: 0.93rem;
  }

  dt,
  p {
    color: var(--text-muted);
  }

  p {
    font-size: 0.88rem;
  }

  dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .foot {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem 1.2rem;
    margin-top: 0.8rem;
    font-size: 0.9rem;
  }

  a {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
  }

  button {
    min-height: 0;
    padding: 0;
    border: none;
    background: none;
    font-size: inherit;
    color: var(--text-muted);
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  button:hover {
    background: none;
    color: var(--text-strong);
  }
</style>
