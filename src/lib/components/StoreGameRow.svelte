<!-- StoreGameCard for the library's list view, laid out like GameListRow. -->
<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import type { Compatibility, StoreGame } from "#lib/types.ts";
  import { storeCoverUrl, storeGameKey, storeName, storeQueue } from "#lib/stores/gameStores.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import GameFallbackIcon from "./GameFallbackIcon.svelte";
  import CompatBadges from "./CompatBadges.svelte";
  import FavoriteStar from "./FavoriteStar.svelte";
  import StoreInstallError from "./StoreInstallError.svelte";

  let {
    game,
    progress,
    error,
    onInstall,
    onCancel,
    onDismissError,
    favorite,
    compat,
    onToggleFavorite,
    onOpenDetails,
  }: {
    game: StoreGame;
    progress?: number;
    error?: unknown;
    onInstall: () => void;
    onCancel: () => void;
    onDismissError: () => void;
    favorite: boolean;
    compat?: Compatibility;
    onToggleFavorite: () => void;
    onOpenDetails: () => void;
  } = $props();

  let coverSrc = $derived(storeCoverUrl(game));
  let installing = $derived(progress !== undefined);
  let queued = $derived($storeQueue.includes(storeGameKey(game.store, game.app_name)));
</script>

<div class="wrap">
  <div
    class="row"
    role="group"
    aria-label={game.title}
    oncontextmenu={(e) => {
      e.preventDefault();
      onOpenDetails();
    }}
  >
    <div class="thumb">
      {#if coverSrc}
        <img class="cover" src={coverSrc} alt="" loading="lazy" decoding="async">
      {:else}
        <GameFallbackIcon class="icon fallback" />
      {/if}
    </div>

    <FavoriteStar {favorite} onToggle={onToggleFavorite} />
    <div class="meta">
      <button type="button" class="name" title={m.details_open()} onclick={onOpenDetails}>{game.title}</button>
      <span class="pill">{storeName(game.store)} · {m.storeGame_notInstalled()}</span>
      <CompatBadges {compat} />
    </div>

    {#if installing}
      <div
        class="progress"
        role="progressbar"
        aria-label={m.storeGame_progressLabel({ name: game.title })}
        aria-valuemin="0"
        aria-valuemax="100"
        aria-valuenow={Math.floor(progress ?? 0)}
      >
        <div class="fill" style:width="{progress ?? 0}%"></div>
      </div>
      <span class="percent">{queued ? m.storeGame_queued() : m.storeGame_percent({ percent: Math.floor(progress ?? 0) })}</span>
      <button type="button" onclick={onCancel}>{m.common_cancel()}</button>
    {:else}
      <button type="button" class="primary" onclick={onInstall}>{m.storeGame_install()}</button>
    {/if}
  </div>
  {#if error}
    <StoreInstallError message={backendError(error)} {error} inline onDismiss={onDismissError} />
  {/if}
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 1rem;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 0.55rem 0.9rem 0.55rem 0.7rem;
    content-visibility: auto;
    contain-intrinsic-size: auto 4rem;
    overflow-clip-margin: 1rem;
  }

  .thumb {
    flex-shrink: 0;
    width: 2.8em;
    height: 2.8em;
    border-radius: 6px;
    overflow: hidden;
    background: var(--surface-raised);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .thumb .cover {
    width: 100%;
    height: 100%;
    object-fit: cover;
    filter: saturate(0.75) brightness(0.85);
  }

  .thumb :global(.icon) {
    width: 1.7em;
    height: 1.7em;
    opacity: 0.6;
  }

  .meta {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 0.8rem;
  }

  .name {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--text-muted);
  }

  .pill {
    flex-shrink: 0;
    font-size: 0.84rem;
    color: var(--text-muted);
  }

  .percent {
    font-size: 0.8em;
    color: var(--text-muted);
    width: 3em;
    text-align: right;
  }

  button.name {
    display: block;
    min-height: 0;
    padding: 0;
    border: none;
    background: none;
    border-radius: 4px;
    text-align: left;
    font: inherit;
    font-weight: 550;
    color: var(--text);
  }

  button.name:hover {
    background: none;
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .progress {
    width: 10rem;
    flex-shrink: 0;
  }
</style>
