<!--
  How well a game is liked, what kind of game it is and who made it, on its
  page. From here the user says which game it is when that's another one's.
-->
<script lang="ts">
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import Gamepad2 from "@lucide/svelte/icons/gamepad-2";
  import ThumbsDown from "@lucide/svelte/icons/thumbs-down";
  import ThumbsUp from "@lucide/svelte/icons/thumbs-up";
  import * as m from "#lib/paraglide/messages.js";
  import type { GameInfo, PlayMode, ReviewGrade } from "#lib/types.ts";
  import { getLocale } from "#lib/i18n/index.svelte.ts";
  import { scoreGrade, steamAppAt, steamStudioUrl, steamTagUrl } from "#lib/stores/gameInfo.ts";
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

  const GRADE: Record<ReviewGrade, "good" | "mixed" | "bad"> = { positive: "good", mixed: "mixed", negative: "bad" };

  const MODE: Record<PlayMode, () => string> = {
    single: m.mode_single,
    multi: m.mode_multi,
    coop: m.mode_coop,
    local: m.mode_local,
  };

  // Only Steam's names lead anywhere there.
  const steamApp = $derived(steamAppAt(info?.page_url));
  const reviews = $derived(info?.reviews ?? null);
  const features = $derived(info?.features ?? null);

  // GOG gives a plain date; Steam has written it out already.
  const released = $derived.by(() => {
    const text = info?.release_date ?? null;
    if (!text || !/^\d{4}-\d{2}-\d{2}$/.test(text)) return text;
    return new Date(`${text}T12:00:00`).toLocaleDateString(getLocale(), { dateStyle: "long" });
  });
</script>

{#snippet metacritic(score: number)}
  <span class="score {scoreGrade(score)}">{score}</span>
  <span class="what">
    <strong>Metacritic</strong>
    <span>Metascore</span>
  </span>
{/snippet}

{#snippet studios(label: string, role: "developer" | "publisher", names: string[])}
  {#if names.length > 0}
    <dt>{label}</dt>
    <dd>
      {#each names as studio, i (i)}
        {#if i > 0}
          {", "}
        {/if}{#if steamApp}
          <a href={steamStudioUrl(role, studio)} target="_blank" rel="noreferrer">{studio}</a>
        {:else}
          {studio}
        {/if}
      {/each}
    </dd>
  {/if}
{/snippet}

<section class="card-box">
  <h2>{m.details_info()}</h2>
  {#if info}
    {#if reviews || info.metacritic}
      <div class="ratings">
        {#if reviews}
          <a class="rating" href="{info.page_url}#app_reviews_hash" target="_blank" rel="noreferrer">
            <span class="score {GRADE[reviews.grade]}">
              {#if reviews.grade === "negative"}
                <ThumbsDown size="1.25rem" aria-hidden="true" />
              {:else}
                <ThumbsUp size="1.25rem" aria-hidden="true" />
              {/if}
            </span>
            <span class="what" title={reviews.scope}>
              <strong>{reviews.verdict}</strong>
              <span>{reviews.count}</span>
            </span>
          </a>
        {/if}
        {#if info.metacritic && info.metacritic_url}
          <a class="rating" href={info.metacritic_url} target="_blank" rel="noreferrer" title={m.details_metacritic()}>
            {@render metacritic(info.metacritic)}
          </a>
        {:else if info.metacritic}
          <div class="rating">{@render metacritic(info.metacritic)}</div>
        {/if}
      </div>
    {/if}

    {#if info.tags.length > 0}
      <ul class="tags" aria-label={m.details_tags()}>
        {#each info.tags as tag (tag)}
          <li><a class="badge" href={steamTagUrl(tag, getLocale())} target="_blank" rel="noreferrer">{tag}</a></li>
        {/each}
      </ul>
    {:else if info.genres.length > 0}
      <ul class="tags" aria-label={m.details_genres()}>
        {#each info.genres as genre (genre)}
          <li><span class="badge">{genre}</span></li>
        {/each}
      </ul>
    {/if}

    <dl>
      {@render studios(m.details_developer(), "developer", info.developers)}
      {@render studios(m.details_publisher(), "publisher", info.publishers)}
      {#if released}
        <dt>{m.details_release()}</dt>
        <dd>{released}</dd>
      {/if}
      {#if features?.modes.length}
        <dt>{m.details_modes()}</dt>
        <dd>{features.modes.map((mode) => MODE[mode]()).join(", ")}</dd>
      {/if}
      {#if features?.controller}
        <dt>{m.details_controller()}</dt>
        <dd class="with-icon">
          <Gamepad2 size="1.1rem" aria-hidden="true" />
          {features.controller === "full" ? m.details_controller_full() : m.details_controller_partial()}
        </dd>
      {/if}
      {#if features?.hdr}
        <dt>HDR</dt>
        <dd>{m.details_hdr()}</dd>
      {/if}
      {#if features?.account}
        <dt>{m.details_account()}</dt>
        <dd>{features.account}</dd>
      {/if}
      {#if features?.drm}
        <dt>{m.details_drm()}</dt>
        <dd>{features.drm}</dd>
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
  <SteamGamePicker {key} {name} current={steamApp} onDone={() => (picking = false)} />
</Modal>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 1rem;
    padding: 1.1rem 1.2rem;
  }

  h2 {
    font-size: 1.05rem;
  }

  .ratings {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(10.5rem, 1fr));
    gap: 0.6rem;
  }

  .rating {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    min-width: 0;
    padding: 0.55rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--surface-raised);
    color: var(--text);
    text-decoration: none;
  }

  a.rating:hover {
    border-color: var(--border-strong);
    background: var(--hover);
  }

  .score {
    flex-shrink: 0;
    display: grid;
    place-items: center;
    width: 2.6rem;
    height: 2.6rem;
    border-radius: var(--radius-item);
    font-size: 1.2rem;
    font-weight: 700;
  }

  .good {
    background: var(--success-bg);
    color: var(--success);
  }

  .mixed {
    background: var(--warning-bg);
    color: var(--warning);
  }

  .bad {
    background: var(--danger-bg);
    color: var(--danger);
  }

  .what {
    min-width: 0;
    display: flex;
    flex-direction: column;
    font-size: 0.83rem;
    line-height: 1.35;
    color: var(--text-muted);
  }

  .what strong {
    font-size: 0.93rem;
    color: var(--text-strong);
  }

  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  a.badge {
    text-decoration: none;
  }

  a.badge:hover {
    border-color: var(--control-line);
    color: var(--text-strong);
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

  .with-icon {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }

  .foot {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem 1.2rem;
    font-size: 0.9rem;
  }

  .foot a {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
  }

  .foot button {
    min-height: 0;
    padding: 0;
    border: none;
    background: none;
    font-size: inherit;
    color: var(--text-muted);
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .foot button:hover {
    background: none;
    color: var(--text-strong);
  }
</style>
