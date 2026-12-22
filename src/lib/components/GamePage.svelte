<!--
  A game's own page: its artwork, what it's about (from Steam or the store it's from),
  play time, how well it runs and was tested to, its categories and notes,
  what it's set up with, and everything that can be done with it. Shown
  instead of the library's list, for installed games and for a store's
  games still to install.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import ArrowLeft from "@lucide/svelte/icons/arrow-left";
  import Check from "@lucide/svelte/icons/check";
  import CircleAlert from "@lucide/svelte/icons/circle-alert";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import CircleX from "@lucide/svelte/icons/circle-x";
  import Download from "@lucide/svelte/icons/download";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import Eye from "@lucide/svelte/icons/eye";
  import EyeOff from "@lucide/svelte/icons/eye-off";
  import * as m from "#lib/paraglide/messages.js";
  import type { Entry } from "#lib/libraryView.ts";
  import type { Game, GameInfo, StoreGame, StoreInstallInfo, TestStatus } from "#lib/types.ts";
  import { gameRunState, steamGameIds } from "#lib/stores/games.ts";
  import {
    cancelStoreInstall,
    dismissStoreInstallError,
    formatBytes,
    getStoreInstallDefaults,
    storeCoverUrl,
    storeInstallErrors,
    storeInstalls,
    storeQueue,
    storeName,
  } from "#lib/stores/gameStores.ts";
  import { getGameCover } from "#lib/stores/steamgriddb.ts";
  import { getGameInfo } from "#lib/stores/gameInfo.ts";
  import {
    categoryIdsOf,
    compatibility,
    formatPlaytime,
    libraryMeta,
    setFavorite,
    setInCategory,
    setHidden,
    setTestStatus,
    testOf,
  } from "#lib/stores/libraryMeta.ts";
  import { TEST_STATUSES, testLabel, testedOn } from "#lib/testStatus.ts";
  import { backendError, getLocale } from "#lib/i18n/index.svelte.ts";
  import CompatBadges, { tierName } from "./CompatBadges.svelte";
  import FavoriteStar from "./FavoriteStar.svelte";
  import GamePageActions from "./GamePageActions.svelte";
  import GameFallbackIcon from "./GameFallbackIcon.svelte";
  import Play from "@lucide/svelte/icons/play";
  import QuickSettings from "./QuickSettings.svelte";
  import TrailerPlayer from "./TrailerPlayer.svelte";
  import StoreInstallError from "./StoreInstallError.svelte";

  let {
    entry,
    onBack,
    onEdit,
    onEditArtwork,
    onInstallStoreGame,
    onShowPrefix,
    onRemove,
    onExportToSteam,
    onRemoveFromSteam,
  }: {
    entry: Entry;
    onBack: () => void;
    onEdit: (game: Game) => void;
    onEditArtwork: (game: Game) => void;
    onInstallStoreGame: (game: StoreGame) => void;
    // To the prefixes page, at this game's prefix.
    onShowPrefix?: (path: string) => void;
    onRemove: (game: Game) => void;
    onExportToSteam: (game: Game) => void;
    onRemoveFromSteam: (game: Game) => void;
  } = $props();

  // The keyboard goes on from here: what opened the page is hidden now.
  let page: HTMLElement;
  // With a controller (BigPicture.svelte), straight at the button to play or install.
  onMount(() => {
    const play = document.documentElement.classList.contains("big-picture") ? page.querySelector<HTMLElement>("button.main, button.install") : null;
    (play ?? page).focus({ preventScroll: true });
  });

  let key = $derived(entry.key);
  let game = $derived(entry.kind === "game" ? entry.game : null);
  let storeGame = $derived(entry.kind === "store" ? entry.storeGame : null);
  let favorite = $derived($libraryMeta.favorites.includes(key));
  let hidden = $derived($libraryMeta.hidden.includes(key));
  let inCategories = $derived(categoryIdsOf($libraryMeta, key));
  let activity = $derived($libraryMeta.activity[key]);
  let compat = $derived($compatibility[key]);
  let test = $derived(testOf($libraryMeta, key, game ?? undefined));
  let runState = $derived(game ? $gameRunState[game.id] : undefined);
  let source = $derived(game?.store ? storeName(game.store.store) : storeGame ? storeName(storeGame.store) : null);

  let progress = $derived($storeInstalls[key]);
  let queued = $derived($storeQueue.includes(key));
  let installError = $derived($storeInstallErrors[key]);

  // The page of another game starts over.
  let name = $derived(entry.name);
  let steamAppId = $derived(compat?.steam_app_id ?? null);
  let store = $derived(storeGame?.store ?? game?.store?.store ?? null);
  let appName = $derived(storeGame?.app_name ?? game?.store?.app_name ?? null);
  let info = $state<GameInfo | null>(null);
  $effect(() => {
    let stale = false;
    getGameInfo(name, steamAppId, store, appName, getLocale())
      .then((found) => {
        if (!stale) info = found;
      })
      .catch(() => {});
    return () => {
      stale = true;
      info = null;
    };
  });

  // The user's own choice first; then what the store has, skipping pictures
  // that don't load; the cover, blurred, when there's nothing wide.
  let brokenHeroes = $state<string[]>([]);
  let heroSrc = $derived([game?.artwork.hero, ...(info?.heroes ?? [])].find((url) => url && !brokenHeroes.includes(url)) ?? null);

  let cover = $state<string | null>(null);
  let coverSrc = $derived(storeGame ? storeCoverUrl(storeGame) : cover);
  $effect(() => {
    cover = null;
    if (!game?.cover_url) return;
    let stale = false;
    getGameCover(game.id, game.cover_grid_id)
      .then((src) => {
        if (!stale) cover = src;
      })
      .catch(() => {});
    return () => {
      stale = true;
    };
  });

  // Pictures that don't load (offline) are left out, the gallery with them.
  let brokenShots = $state<string[]>([]);
  let screenshots = $derived((info?.screenshots ?? []).filter((shot) => !brokenShots.includes(shot.full)));
  let chosen = $state<string | null>(null);
  let shot = $derived(
    Math.max(
      0,
      screenshots.findIndex(({ full }) => full === chosen),
    ),
  );
  let picture = $derived(screenshots[shot]);
  // A trailer only starts when it's picked: nothing plays by itself.
  let trailers = $derived(info?.trailers ?? []);
  let playing = $state<string | null>(null);
  let trailer = $derived(trailers.find(({ manifest }) => manifest === playing));

  // GOG gives a plain date; Steam has written it out already.
  let released = $derived.by(() => {
    const text = info?.release_date ?? null;
    if (!text || !/^\d{4}-\d{2}-\d{2}$/.test(text)) return text;
    return new Date(`${text}T12:00:00`).toLocaleDateString(getLocale(), { dateStyle: "long" });
  });

  const TEST_ICON: Record<TestStatus, typeof Check> = { works: CircleCheck, issues: CircleAlert, broken: CircleX };

  let allText = $state(false);
  let about = $derived(info?.about ?? []);
  let longText = $derived(about.length > 6);

  // A store game's size, asked of the store's tool when the page opens.
  let sizes = $state<StoreInstallInfo | "loading" | null>(null);
  $effect(() => {
    sizes = null;
    if (!storeGame) return;
    const { store, app_name } = storeGame;
    let stale = false;
    sizes = "loading";
    getStoreInstallDefaults(store, app_name)
      .then((defaults) => {
        if (!stale) sizes = defaults.sizes;
      })
      .catch(() => {
        if (!stale) sizes = null;
      });
    return () => {
      stale = true;
    };
  });

  let error = $state<unknown>(null);
  async function attempt(action: () => Promise<void>) {
    try {
      await action();
      error = null;
    } catch (e) {
      error = e;
    }
  }

  // A note an agent wrote stays when the status is changed here.
  function setTest(status: TestStatus | null, note = test?.result.note ?? "") {
    const id = game?.id;
    if (id) attempt(() => setTestStatus(id, status, note));
  }

  function toggleCategory(id: string) {
    attempt(() => setInCategory(id, key, !inCategories.includes(id)));
  }

  function date(secs: number | null | undefined): string {
    if (!secs) return m.details_never();
    return new Date(secs * 1000).toLocaleDateString(getLocale(), {
      day: "numeric",
      month: "long",
      year: "numeric",
    });
  }
</script>
<article bind:this={page} class="page" aria-label={entry.name} tabindex="-1">
  <div class="hero" class:blurred={!heroSrc}>
    {#if heroSrc}
      {#key heroSrc}
        <img class="wide" src={heroSrc} alt="" onerror={() => heroSrc && brokenHeroes.push(heroSrc)}>
      {/key}
    {:else if coverSrc}
      <img class="wide" src={coverSrc} alt="">
    {/if}
    <button type="button" class="back" onclick={onBack}>
      <ArrowLeft size="1.05rem" aria-hidden="true" />
      {m.nav_library()}
    </button>
  </div>

  <header class="head">
    <div class="cover">
      {#if coverSrc}
        <img class="fill-box" src={coverSrc} alt="">
      {:else}
        <GameFallbackIcon class="fallback" />
      {/if}
    </div>
    <div class="intro">
      <h1>{entry.name}</h1>
      <div class="badges">
        <span class="badge">{source ?? m.details_ownGame()}</span>
        <span class="badge" class:ok={!!game}>{game ? m.details_installed() : m.details_notInstalled()}</span>
        <CompatBadges {compat} />
      </div>
      <div class="bar">
        <div class="do">
          {#if game}
            <GamePageActions
              {game}
              {runState}
              inSteam={$steamGameIds.has(game.id)}
              onEdit={() => onEdit(game)}
              onEditArtwork={() => onEditArtwork(game)}
              onExportToSteam={() => onExportToSteam(game)}
              onRemoveFromSteam={() => onRemoveFromSteam(game)}
              onRemove={() => onRemove(game)}
            />
          {:else if storeGame && progress !== undefined}
            <div class="installing">
              <div class="progress-row">
                <span>{queued ? m.storeGame_queued() : m.storeGame_installing()}</span>
                {#if !queued}
                  <span>{m.storeGame_percent({ percent: Math.floor(progress) })}</span>
                {/if}
              </div>
              <div
                class="progress"
                role="progressbar"
                aria-label={m.storeGame_progressLabel({ name: entry.name })}
                aria-valuemin="0"
                aria-valuemax="100"
                aria-valuenow={Math.floor(progress)}
              >
                <div class="fill" style:width="{progress}%"></div>
              </div>
            </div>
            <button type="button" onclick={() => attempt(() => cancelStoreInstall(storeGame.store, storeGame.app_name))}>{m.common_cancel()}</button>
          {:else if storeGame}
            <button type="button" class="primary install" onclick={() => onInstallStoreGame(storeGame)}>
              <Download size="1.1rem" aria-hidden="true" />
              {m.details_install()}
            </button>
          {/if}
        </div>
        <span class="star"><FavoriteStar {favorite} onToggle={() => attempt(() => setFavorite(key, !favorite))} /></span>
        <dl class="stats">
          {#if game || activity?.last_played || activity?.playtime_secs}
            <div>
              <dt>{m.details_playtime()}</dt>
              <dd>{formatPlaytime(activity?.playtime_secs ?? 0) ?? m.details_noPlaytime()}</dd>
            </div>
            <div>
              <dt>{m.details_lastPlayed()}</dt>
              <dd>{date(activity?.last_played)}</dd>
            </div>
          {/if}
          {#if !game}
            <div>
              <dt>{m.details_size()}</dt>
              <dd>
                {#if sizes === "loading"}
                  {m.details_sizeLoading()}
                {:else if sizes && (sizes.download_size || sizes.disk_size)}
                  {m.details_downloadSize({
                    download: formatBytes(sizes.download_size, getLocale()) ?? "?",
                    disk: formatBytes(sizes.disk_size, getLocale()) ?? "?",
                  })}
                {:else}
                  {m.details_unknown()}
                {/if}
              </dd>
            </div>
          {/if}
        </dl>
      </div>
      {#if storeGame && installError}
        <StoreInstallError
          message={backendError(installError)}
          error={installError}
          inline
          onDismiss={() => dismissStoreInstallError(storeGame.store, storeGame.app_name)}
        />
      {/if}
      {#if error}
        <p class="error" role="alert">{backendError(error)}</p>
      {/if}
    </div>
  </header>

  <div class="columns-page" class:bare={!info && !game}>
    <div class="story">
      {#if info?.summary}
        <p class="summary">{info.summary}</p>
      {/if}

      <div class="shown">
        {#if picture || trailers.length > 0}
          <section class="gallery" aria-label={m.details_screenshots()}>
            {#if trailer}
              {#key trailer.manifest}
                <TrailerPlayer {trailer} />
              {/key}
            {:else if picture}
              <img
                class="picture"
                src={picture.full}
                onerror={() => brokenShots.push(picture.full)}
                alt={m.details_screenshotOf({ n: shot + 1, count: screenshots.length })}
              >
            {/if}
            {#if trailers.length > 0 || screenshots.length > 1}
              <div class="strip">
                {#each trailers as { name, thumb, manifest } (manifest)}
                  <button
                    type="button"
                    class="video"
                    class:active={manifest === playing}
                    aria-pressed={manifest === playing}
                    aria-label={m.trailer_open({ name })}
                    title={name}
                    onclick={() => (playing = manifest)}
                  >
                    <img class="fill-box" src={thumb} alt="" loading="lazy">
                    <span class="play"><Play size="1.1rem" fill="currentColor" aria-hidden="true" /></span>
                  </button>
                {/each}
                {#each screenshots as { thumb, full }, i (full)}
                  <button
                    type="button"
                    class:active={!trailer && i === shot}
                    aria-pressed={!trailer && i === shot}
                    aria-label={m.details_screenshotOf({ n: i + 1, count: screenshots.length })}
                    onclick={() => {
                      chosen = full;
                      playing = null;
                    }}
                  >
                    <img class="fill-box" src={thumb} alt="" loading="lazy">
                  </button>
                {/each}
              </div>
            {/if}
          </section>
        {/if}

        {#if game}
          <div class="own">
            {#if game.notes}
              <section class="card-box">
                <h2>{m.details_notes()}</h2>
                <p class="notes">{game.notes}</p>
              </section>
            {/if}
            <section class="card-box">
              <h2>{m.details_setup()}</h2>
              <dl class="facts">
                <dt>{m.details_runner()}</dt>
                <dd>{game.runner_id}</dd>
                <dt>{m.details_prefix()}</dt>
                <dd>
                  <span class="path">{game.prefix_path}</span>
                  {#if onShowPrefix}
                    <button type="button" class="link" onclick={() => onShowPrefix(game.prefix_path)}>{m.details_showPrefix()}</button>
                  {/if}
                </dd>
                <dt>{m.details_exe()}</dt>
                <dd><span class="path">{game.exe_path}</span></dd>
                {#if activity?.added_at}
                  <dt>{m.details_added()}</dt>
                  <dd>{date(activity.added_at)}</dd>
                {/if}
              </dl>
            </section>
          </div>
        {/if}
      </div>

      {#if about.length > 0}
        <section class="about">
          <h2>{m.details_about()}</h2>
          {#each allText || !longText ? about : about.slice(0, 5) as block, i (i)}
            {#if block.kind === "heading"}
              <h3>{block.text}</h3>
            {:else if block.kind === "item"}
              <p class="item">{block.text}</p>
            {:else}
              <p>{block.text}</p>
            {/if}
          {/each}
          {#if longText}
            <button type="button" class="ghost more" aria-expanded={allText} onclick={() => (allText = !allText)}>
              {allText ? m.details_less() : m.details_more()}
            </button>
          {/if}
        </section>
      {/if}
    </div>

    <aside class="side">
      {#if info}
        <section class="card-box">
          <h2>{m.details_info()}</h2>
          <dl class="facts">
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
          {#if info.page_url}
            <a class="out" href={info.page_url} target="_blank" rel="noreferrer">
              {m.details_storePage({ store: info.source })}
              <ExternalLink size="0.9rem" aria-hidden="true" />
            </a>
          {/if}
        </section>
      {/if}

      {#if game}
        <QuickSettings {game} onMore={() => onEdit(game)} />
      {/if}

      <section class="card-box">
        <h2>{m.details_compatibility()}</h2>
        {#if compat?.umu_id || compat?.protondb_tier}
          {#if compat.protondb_tier}
            <p>{m.details_protondb({ tier: tierName(compat.protondb_tier) })}</p>
          {/if}
          {#if compat.umu_id}
            <p class="muted">{m.details_umuFix({ id: compat.umu_id })}</p>
          {/if}
          {#if compat.steam_app_id}
            <a class="out" href="https://www.protondb.com/app/{compat.steam_app_id}" target="_blank" rel="noreferrer">
              {m.details_protondbLink()}
              <ExternalLink size="0.9rem" aria-hidden="true" />
            </a>
          {/if}
        {:else}
          <p class="muted">{m.details_noUmuFix()}</p>
        {/if}

        {#if game}
          <h3>{m.details_test()}</h3>
          <div class="chips" role="group" aria-label={m.details_test()}>
            {#each TEST_STATUSES as status (status)}
              {@const chosen = test?.result.status === status}
              {@const Icon = TEST_ICON[status]}
              <button
                type="button"
                class="chip"
                class:active={chosen}
                aria-pressed={chosen}
                title={chosen ? m.details_testClear() : undefined}
                onclick={() => setTest(chosen ? null : status)}
              >
                <span class="test {status}"><Icon size="0.95rem" aria-hidden="true" /></span>
                {testLabel(status)}
              </button>
            {/each}
          </div>
          {#if test}
            <p class="muted">{testedOn(test.result.tested_at)}</p>
            {#if test.result.note}
              <p class="notes">{test.result.note}</p>
            {/if}
            {#if !test.current}
              <p class="muted">{m.details_testOutdated({ runner: test.result.runner_id })}</p>
            {/if}
          {:else}
            <p class="muted">{m.details_untested()}</p>
          {/if}
        {/if}
      </section>

      <section class="card-box">
        <h2>{m.details_categories()}</h2>
        {#if $libraryMeta.categories.length === 0}
          <p class="muted">{m.details_noCategories()}</p>
        {:else}
          <div class="chips">
            {#each $libraryMeta.categories as category (category.id)}
              {@const member = inCategories.includes(category.id)}
              <button type="button" class="chip" class:active={member} aria-pressed={member} onclick={() => toggleCategory(category.id)}>
                {#if member}
                  <Check size="0.9rem" aria-hidden="true" />
                {/if}
                {category.name}
              </button>
            {/each}
          </div>
        {/if}
        {#if hidden}
          <p class="muted">{m.details_hiddenNote()}</p>
        {/if}
        <button type="button" class="ghost hide" onclick={() => attempt(() => setHidden(key, !hidden))}>
          {#if hidden}
            <Eye size="1rem" aria-hidden="true" />
            {m.details_unhide()}
          {:else}
            <EyeOff size="1rem" aria-hidden="true" />
            {m.details_hide()}
          {/if}
        </button>
      </section>

      {#if info}
        <p class="muted source">{m.details_infoFrom({ store: info.source })}</p>
      {/if}
    </aside>
  </div>
</article>

<style>
  /* The artwork reaches the edges of the window: over main's padding. */
  .page {
    margin: -1.9rem -2.2rem 0;
    container: game-page / inline-size;
    outline: none;
  }

  .hero {
    position: relative;
    height: clamp(13rem, 42vh, 30rem);
    overflow: hidden;
    background: var(--surface-raised);
  }

  .wide {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 25%;
    display: block;
  }

  .blurred .wide {
    filter: blur(40px) saturate(1.2) brightness(0.7);
    transform: scale(1.2);
  }

  .hero::after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(to top, var(--bg) 0%, transparent 65%);
    pointer-events: none;
  }

  .back {
    position: absolute;
    top: 1.2rem;
    left: 2.2rem;
    z-index: 1;
    background: rgba(12, 12, 15, 0.72);
    border-color: rgba(255, 255, 255, 0.16);
    color: #fff;
  }

  .back:hover:not(:disabled) {
    background: rgba(12, 12, 15, 0.92);
  }

  /* The cover stands in the artwork, the name on its lower edge. */
  .head {
    position: relative;
    display: flex;
    align-items: flex-end;
    gap: 1.8rem;
    margin-top: -7.5rem;
    padding: 0 2.2rem;
  }

  .cover {
    flex-shrink: 0;
    width: 11rem;
    aspect-ratio: 2 / 3;
    display: grid;
    place-items: center;
    overflow: hidden;
    border-radius: var(--radius);
    background: var(--surface-raised);
    box-shadow: var(--shadow-lg);
    outline: 1px solid rgba(255, 255, 255, 0.12);
    outline-offset: -1px;
  }

  .fill-box {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .cover :global(.fallback) {
    width: 40%;
    color: var(--text-dim);
  }

  .intro {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
  }

  h1 {
    font-size: clamp(1.7rem, 3.4cqi, 2.8rem);
    line-height: 1.12;
    overflow-wrap: anywhere;
    text-wrap: balance;
    text-shadow: 0 2px 16px rgba(0, 0, 0, 0.6);
  }

  .badges {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.8rem 1.2rem;
  }

  .do {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.6rem;
  }

  .install {
    min-width: 10rem;
    min-height: 2.9rem;
    font-size: 1.05rem;
  }

  .installing {
    width: 16rem;
  }

  .progress-row {
    display: flex;
    justify-content: space-between;
    margin-bottom: 0.4rem;
    font-size: 0.87rem;
  }

  dt {
    color: var(--text-muted);
  }

  dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .stats {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem 2rem;
    margin: 0;
  }

  .stats dt {
    font-size: 0.8rem;
  }

  .stats dd {
    font-weight: 550;
    color: var(--text-strong);
  }

  .story,
  .shown,
  .side {
    display: flex;
    flex-direction: column;
    gap: 1.4rem;
    min-width: 0;
  }

  .side {
    gap: 1rem;
  }

  .columns-page {
    /* Above the cover's shadow. */
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 1.6rem;
    align-items: start;
    margin-top: 2rem;
    padding: 0 2.2rem;
  }

  @container game-page (min-width: 900px) {
    .columns-page {
      grid-template-columns: minmax(0, 1fr) minmax(19rem, 26%);
      gap: 2.2rem;
    }
  }

  /* Nothing known to tell: the boxes take the whole width. */
  .bare .story {
    display: none;
  }

  @container game-page (min-width: 700px) {
    .bare {
      grid-template-columns: minmax(0, 1fr);
    }

    .bare .side {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  /* The notes and the setup, in a row as wide as the pictures. */
  .own {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(19rem, 100%), 1fr));
    gap: 1rem;
  }

  /*
   * On a very wide window the text stands beside the pictures and the boxes,
   * so they stay where they are however long it gets.
   */
  @container game-page (min-width: 1700px) {
    .story:has(.gallery):has(.about) {
      display: grid;
      grid-template-columns: minmax(0, 1.35fr) minmax(0, 1fr);
      align-items: start;
    }

    .story:has(.gallery) > .summary {
      grid-column: 1 / -1;
    }
  }

  .summary {
    max-width: 75ch;
    font-size: 1.1rem;
    line-height: 1.6;
  }

  .gallery {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    min-width: 0;
  }

  .picture {
    width: 100%;
    aspect-ratio: 16 / 9;
    object-fit: cover;
    border-radius: var(--radius);
    background: var(--surface);
  }

  .strip {
    display: flex;
    gap: 0.5rem;
    overflow-x: auto;
    padding: 2px 2px 0.5rem;
  }

  .strip button {
    flex: 0 0 8rem;
    min-height: 0;
    padding: 0;
    overflow: hidden;
    aspect-ratio: 16 / 9;
    border: none;
    border-radius: 7px;
    opacity: 0.6;
  }

  .strip button:hover,
  .strip button.active {
    opacity: 1;
  }

  .video {
    position: relative;
  }

  .play {
    position: absolute;
    inset: 0;
    margin: auto;
    width: 2rem;
    height: 2rem;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: rgba(12, 12, 15, 0.75);
    color: #fff;
  }

  .strip button.active {
    outline: 2px solid var(--accent);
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

  .about {
    max-width: 80ch;
    line-height: 1.65;
  }

  .about p {
    margin-bottom: 0.8rem;
  }

  .about .item {
    margin: 0 0 0.35rem 1.2rem;
    display: list-item;
    list-style: disc;
  }

  .more {
    margin-left: -0.8rem;
  }

  .card-box {
    padding: 1.1rem 1.2rem;
  }

  .facts {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 0.5rem 1.2rem;
    margin: 0;
    font-size: 0.93rem;
  }

  .path {
    font-family: var(--mono);
    font-size: 0.87rem;
    user-select: text;
  }

  .link {
    display: block;
    min-height: 0;
    margin-top: 0.2rem;
    padding: 0;
    border: none;
    background: none;
    font-size: 0.87rem;
    color: var(--text-muted);
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .link:hover {
    background: none;
    color: var(--text-strong);
  }

  .out {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    margin-top: 0.8rem;
    font-size: 0.9rem;
  }

  .muted {
    margin-top: 0.4rem;
    color: var(--text-muted);
    font-size: 0.88rem;
  }

  .source {
    text-align: right;
  }

  .test {
    display: inline-flex;
  }

  .chip:not(.active) .test.works {
    color: var(--success);
  }

  .chip:not(.active) .test.issues {
    color: var(--warning);
  }

  .chip:not(.active) .test.broken {
    color: var(--danger);
  }

  .notes {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
    font-size: 0.93rem;
  }

  .hide {
    margin: 0.8rem 0 -0.4rem -0.8rem;
  }

  .error {
    color: var(--danger);
  }

  @container game-page (max-width: 640px) {
    .cover {
      width: 7.5rem;
    }
  }
</style>
