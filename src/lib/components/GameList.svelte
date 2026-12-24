<script lang="ts">
  import { attempt } from "#lib/stores/actionError.ts";
  import { handleGridKey } from "#lib/spatial.ts";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import Gamepad2 from "@lucide/svelte/icons/gamepad-2";
  import List from "@lucide/svelte/icons/list";
  import LayoutGrid from "@lucide/svelte/icons/layout-grid";
  import Search from "@lucide/svelte/icons/search";
  import { closesPicker, hasLayer } from "#lib/layers.ts";
  import * as m from "#lib/paraglide/messages.js";
  import { onDestroy, onMount, tick, type Snippet } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import {
    games,
    gameRunState,
    refreshGames,
    removeGame,
    initGameEvents,
    exportToSteam,
    removeFromSteam,
    steamGameIds,
    refreshSteamGames,
  } from "#lib/stores/games.ts";
  import {
    storeGames,
    storeInstalls,
    storeInstallErrors,
    storeName,
    refreshStoreGames,
    initStoreEvents,
    cancelStoreInstall,
    dismissStoreInstallError,
    uninstallStoreGame,
  } from "#lib/stores/gameStores.ts";
  import {
    compatibility,
    libraryMeta,
    libraryMetaLoaded,
    refreshCompatibility,
    refreshLibraryMeta,
    setFavorite,
    TEST_STATUSES,
    testOf,
  } from "#lib/stores/libraryMeta.ts";
  import {
    collectionCounts,
    entriesOf,
    libraryView,
    recentlyPlayed,
    sourceCounts,
    type Collection,
    type Entry,
    type SortBy,
    type Source,
  } from "#lib/libraryView.ts";
  import { isNumberIn, isOneOf, isStringList, loadSetting, saveSetting } from "#lib/persisted.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import BigPicture from "./BigPicture.svelte";
  import FirstSteps from "./FirstSteps.svelte";
  import GameCard from "./GameCard.svelte";
  import GameListRow from "./GameListRow.svelte";
  import StoreGameCard from "./StoreGameCard.svelte";
  import StoreGameRow from "./StoreGameRow.svelte";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import NotesDialog from "./NotesDialog.svelte";
  import LazyEntry from "./LazyEntry.svelte";
  import LibraryChips from "./LibraryChips.svelte";
  import GamePage from "./GamePage.svelte";
  import type { Game, StoreGame, StoreKind } from "#lib/types.ts";

  let {
    onEdit,
    onEditArtwork,
    onAddNew,
    onRunSetup,
    onImport,
    onConnectStore,
    onInstallStoreGame,
    onShowPrefix,
    openKey = $bindable(null),
    onExitBig,
    header,
  }: {
    onEdit: (game: Game) => void;
    onEditArtwork: (game: Game) => void;
    onAddNew: () => void;
    onRunSetup: () => void;
    // Taking over the games of Heroic and Lutris.
    onImport: () => void;
    onConnectStore: () => void;
    onInstallStoreGame: (game: StoreGame) => void;
    onShowPrefix?: (path: string) => void;
    // The key of the game whose page is open, instead of the list.
    openKey?: string | null;
    // Shows the games for a controller (BigPicture.svelte); called to leave that.
    onExitBig?: () => void;
    header: Snippet;
  } = $props();

  let showingNotes = $state<Game | null>(null);

  const VIEW_MODE_KEY = "library-view-mode";

  function loadViewMode(): "grid" | "list" {
    try {
      const stored = localStorage.getItem(VIEW_MODE_KEY);
      if (stored === "grid" || stored === "list") return stored;
    } catch {
      // localStorage unavailable (e.g. private mode) — fall back silently.
    }
    return "grid";
  }

  const SORTS = ["name-asc", "name-desc", "last-played", "recently-added", "playtime", "runner"] as const satisfies readonly SortBy[];
  const isSource = (value: unknown): value is Source => isOneOf("all", "local", "epic", "gog", "amazon")(value);
  const isCollection = (value: unknown): value is Collection =>
    isOneOf("all", "installed", "favorites", "hidden")(value) ||
    (typeof value === "string" && (value.startsWith("category:") || TEST_STATUSES.some((status) => value === `tested:${status}`)));

  let viewMode = $state<"grid" | "list">(loadViewMode());
  let query = $state("");
  let sortBy = $state<SortBy>(loadSetting("library-sort", "name-asc", isOneOf(...SORTS)));
  // Where games come from: added by hand ("local") or from a store.
  let source = $state<Source>(loadSetting("library-source", "all", isSource));
  let collection = $state<Collection>(loadSetting("library-collection", "all", isCollection));
  let cardSize = $state(loadSetting("library-card-size", 170, isNumberIn(130, 260)));
  let collapsed = $state<string[]>(loadSetting("library-collapsed", [], isStringList));

  $effect(() => saveSetting("library-sort", sortBy));
  $effect(() => saveSetting("library-source", source));
  $effect(() => saveSetting("library-collection", collection));
  $effect(() => saveSetting("library-card-size", cardSize));
  $effect(() => saveSetting("library-collapsed", collapsed));

  // A category that was deleted (here or from the command line) shows all;
  // not before the categories have loaded, which would drop a kept choice.
  $effect(() => {
    if ($libraryMetaLoaded && collection.startsWith("category:") && !$libraryMeta.categories.some((c) => `category:${c.id}` === collection)) {
      collection = "all";
    }
  });

  let entries = $derived(entriesOf($games, $storeGames));
  let storesInLibrary = $derived([...new Set($storeGames.map((game) => game.store))] as StoreKind[]);
  let hasAnything = $derived(entries.length > 0);
  // A kept store choice stays offered while that store has no games (logged
  // out, not loaded yet), so the filter can always be switched back.
  let sourceOptions = $derived(["all", "local", ...new Set([...storesInLibrary, ...(source === "all" || source === "local" ? [] : [source])])] as Source[]);
  let shown = $derived(libraryView(entries, { query, sortBy, source, collection }, $libraryMeta));
  let counts = $derived(collectionCounts(entries, $libraryMeta, source));
  let perSource = $derived(sourceCounts(entries, $libraryMeta));
  let continuePlaying = $derived(!query.trim() && collection === "all" && source === "all" ? recentlyPlayed(entries, $libraryMeta, 8) : []);
  let openEntry = $derived(entries.find((entry) => entry.key === openKey) ?? null);

  // The list stays in the page while a game's is open, so going back is
  // instant and ends where it started: same place, same focus.
  let list = $state<HTMLElement>();
  let cameFrom: { scrollTop: number; opener: Element | null } | null = null;

  function openGame(key: string) {
    const scroller = list?.closest("main");
    cameFrom = { scrollTop: scroller?.scrollTop ?? 0, opener: document.activeElement };
    openKey = key;
    tick().then(() => {
      if (scroller) scroller.scrollTop = 0;
    });
  }

  // However it closed: the back button, the sidebar, or the game is gone.
  $effect(() => {
    if (openEntry) return;
    // Or its page would open by itself once the game is back.
    openKey = null;
    if (!cameFrom) return;
    const { scrollTop, opener } = cameFrom;
    cameFrom = null;
    const scroller = list?.closest("main");
    if (scroller) scroller.scrollTop = scrollTop;
    if (opener instanceof HTMLElement && opener.isConnected) opener.focus({ preventScroll: true });
  });

  $effect(() => {
    try {
      localStorage.setItem(VIEW_MODE_KEY, viewMode);
    } catch {
      // Ignore — view mode just won't persist across restarts.
    }
  });

  $effect(() => {
    refreshCompatibility(entries.map((entry) => entry.key));
  });

  function toggleSection(id: string) {
    collapsed = collapsed.includes(id) ? collapsed.filter((c) => c !== id) : [...collapsed, id];
  }

  let searchInput = $state<HTMLInputElement>();

  // "/" jumps to the search, as on many sites; not while typing elsewhere.
  function handleKeydown(event: KeyboardEvent) {
    const target = event.target as HTMLElement | null;
    const typing = target?.closest("input, textarea, select, [contenteditable='true'], [role='dialog']") != null;
    if (openEntry) {
      if (hasLayer()) return;
      if (event.key === "Escape" && document.fullscreenElement) {
        document.exitFullscreen().catch(() => {});
        return;
      }
      // Moving a trailer's position or changing a quick setting isn't typing.
      const writing = typing && !target?.matches("input[type='range'], input[type='checkbox'], select");
      const back = (event.key === "Escape" && !closesPicker(event)) || (event.key === "ArrowLeft" && event.altKey);
      // Later, so a menu or dialog on top can take the key first.
      if (back && !writing)
        setTimeout(() => {
          if (!event.defaultPrevented) openKey = null;
        });
      return;
    }
    if (event.key === "/" && !typing && !event.ctrlKey && !event.metaKey && !event.altKey) {
      event.preventDefault();
      searchInput?.focus();
    }
  }

  // A library that failed to load must not look like an empty one.
  let loadError = $state<unknown>(null);
  let loaded = $state(false);

  // In the Flatpak, the native build's library, for the empty library's hint
  // on moving it over (see `native_library`).
  let nativeLibrary = $state<string | null>(null);

  onMount(() => {
    invoke<string | null>("native_library")
      .then((path) => (nativeLibrary = path))
      .catch(() => {});
    initGameEvents();
    refreshGames()
      .catch((e) => (loadError = e))
      .finally(() => (loaded = true));
    // Only marks which games are in Steam; without it, none are.
    refreshSteamGames().catch(() => {});
    // A store that can't be read leaves just the library's own games.
    refreshStoreGames().catch(() => {});
    initStoreEvents();
    refreshLibraryMeta().catch(() => {});
    // The play time of a game that just ended is recorded by then.
    const unlisten = listen("game-exited", () => refreshLibraryMeta().catch(() => {}));
    return () => {
      unlisten.then((stop) => stop());
    };
  });

  // Steam changes run from here for both views, since a running Steam first
  // needs the user's OK to be quit (see steam.rs). "remove-game" takes the
  // game out of Steam before removing it from the library.
  type SteamAction = "export" | "remove" | "remove-game";

  // `closeFirst`: in the Flatpak, where Laufzeit can't see or quit Steam, the
  // user closes it instead of Laufzeit restarting it.
  let steamConfirm = $state<{ game: Game; action: SteamAction; closeFirst: boolean } | null>(null);
  let steamNotice = $state<{ text: string; kind: "busy" | "done" | "error" } | null>(null);
  let noticeTimer: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => clearTimeout(noticeTimer));

  function notify(text: string, kind: "busy" | "done" | "error") {
    clearTimeout(noticeTimer);
    steamNotice = { text, kind };
    if (kind !== "busy") {
      noticeTimer = setTimeout(() => (steamNotice = null), kind === "error" ? 10000 : 5000);
    }
  }

  // `steamClosed`: the user confirmed in the Flatpak that Steam is closed, so
  // the backend writes the change without quitting Steam (`close_steam_first`).
  async function runSteamAction(game: Game, action: SteamAction, shutdownSteam = false, steamClosed = false) {
    steamConfirm = null;
    notify(
      shutdownSteam && !steamClosed
        ? m.gameList_steam_busyQuitting()
        : action === "export"
          ? m.gameList_steam_busyExporting({ name: game.name })
          : m.gameList_steam_busyRemoving({ name: game.name }),
      "busy",
    );
    try {
      const result = action === "export" ? await exportToSteam(game.id, shutdownSteam) : await removeFromSteam(game.id, shutdownSteam);
      if (result.status === "steam_running" || result.status === "close_steam_first") {
        steamNotice = null;
        steamConfirm = { game, action, closeFirst: result.status === "close_steam_first" };
        return;
      }
      await refreshSteamGames();
      const restarted = result.restarted_steam ? m.gameList_steam_restartedSuffix() : "";
      if (action === "remove-game") {
        const removed = await removeOrUninstall(game);
        notify(
          removed ? m.gameList_steam_doneRemovedBoth({ name: game.name, restarted }) : m.gameList_steam_doneRemoved({ name: game.name, restarted }),
          "done",
        );
      } else if (action === "remove") {
        notify(m.gameList_steam_doneRemoved({ name: game.name, restarted }), "done");
      } else {
        notify(
          m.gameList_steam_doneAdded({
            name: game.name,
            restarted: restarted || m.gameList_steam_doneAddedNextStartSuffix(),
          }),
          "done",
        );
      }
    } catch (e) {
      notify(m.gameList_steam_errorPrefix({ error: backendError(e) }), "error");
    }
  }

  // A store game's files go with it: they belong to the store's install.
  // False when they aren't there, which the user is asked about.
  async function removeOrUninstall(game: Game): Promise<boolean> {
    if (!game.store) {
      await removeGame(game.id);
      return true;
    }
    try {
      await uninstallStoreGame(game.id);
      return true;
    } catch (e) {
      if ((e as { code?: string } | null)?.code !== "store_files_missing") throw e;
      filesMissing = { game, message: backendError(e) };
      return false;
    }
  }

  let filesMissing = $state<{ game: Game; message: string } | null>(null);

  function removeWithoutFiles() {
    const game = filesMissing?.game;
    filesMissing = null;
    if (!game) return;
    uninstallStoreGame(game.id, true).catch((e) => notify(m.gameList_steam_removeFailed({ name: game.name, error: backendError(e) }), "error"));
  }

  function handleRemove(game: Game) {
    if ($steamGameIds.has(game.id)) {
      runSteamAction(game, "remove-game");
    } else {
      removeOrUninstall(game).catch((e) => notify(m.gameList_steam_removeFailed({ name: game.name, error: backendError(e) }), "error"));
    }
  }
</script>

<svelte:window
  onkeydown={handleKeydown}
  onmouseup={(event) => {
    // The mouse's back button.
    if (event.button === 3 && openEntry && !hasLayer()) openKey = null;
  }}
/>

{#snippet entryView(entry: Entry, asRow: boolean)}
  {@const favorite = $libraryMeta.favorites.includes(entry.key)}
  {@const compat = $compatibility[entry.key]}
  {#if entry.kind === "game"}
    {@const game = entry.game}
    {@const props = {
      game,
      runState: $gameRunState[game.id],
      inSteam: $steamGameIds.has(game.id),
      onEdit: () => onEdit(game),
      onEditArtwork: () => onEditArtwork(game),
      onRemove: () => handleRemove(game),
      onExportToSteam: () => runSteamAction(game, "export"),
      onRemoveFromSteam: () => runSteamAction(game, "remove"),
      onShowNotes: () => (showingNotes = game),
      favorite,
      compat,
      onToggleFavorite: () => attempt(() => setFavorite(entry.key, !favorite)),
      onOpenDetails: () => openGame(entry.key),
      test: testOf($libraryMeta, entry.key, game),
    }}
    {#if asRow}
      <GameListRow {...props} />
    {:else}
      <GameCard {...props} />
    {/if}
  {:else}
    {@const game = entry.storeGame}
    {@const props = {
      game,
      progress: $storeInstalls[entry.key],
      error: $storeInstallErrors[entry.key],
      onInstall: () => onInstallStoreGame(game),
      onCancel: () => attempt(() => cancelStoreInstall(game.store, game.app_name)),
      onDismissError: () => dismissStoreInstallError(game.store, game.app_name),
      favorite,
      compat,
      onToggleFavorite: () => attempt(() => setFavorite(entry.key, !favorite)),
      onOpenDetails: () => openGame(entry.key),
    }}
    {#if asRow}
      <StoreGameRow {...props} />
    {:else}
      <StoreGameCard {...props} />
    {/if}
  {/if}
{/snippet}

{#snippet entryList(list: Entry[])}
  {@const grid = viewMode === "grid"}
  <div class={grid ? "grid" : "list"} style:--card-min="{cardSize}px">
    {#each list as entry, index (entry.key)}
      <LazyEntry row={!grid} near={index < 24}> {@render entryView(entry, !grid)} </LazyEntry>
    {/each}
  </div>
{/snippet}

{#snippet section(id: string, title: string, list: Entry[])}
  {@const isCollapsed = collapsed.includes(id)}
  <section class="section">
    <h2 class="section-title">
      <button type="button" class="section-toggle" aria-expanded={!isCollapsed} title={m.gameList_section_toggle()} onclick={() => toggleSection(id)}>
        <span class="chevron" class:collapsed={isCollapsed} aria-hidden="true"><ChevronDown size="1.05rem" /></span>
        {title}
        <span class="count">{list.length}</span>
      </button>
    </h2>
    {#if !isCollapsed}
      {@render entryList(list)}
    {/if}
  </section>
{/snippet}

{#if onExitBig}
  <div hidden={openEntry !== null}>
    <BigPicture {entries} loading={!loaded} error={loadError} active={openEntry === null} onOpen={openGame} onExit={onExitBig} />
  </div>
{/if}

{#if openEntry}
  {#key openEntry.key}
    <GamePage
      entry={openEntry}
      onBack={() => (openKey = null)}
      {onEdit}
      {onEditArtwork}
      {onInstallStoreGame}
      {onShowPrefix}
      onRemove={handleRemove}
      onExportToSteam={(game) => runSteamAction(game, "export")}
      onRemoveFromSteam={(game) => runSteamAction(game, "remove")}
    />
  {/key}
{/if}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div bind:this={list} hidden={openEntry !== null || onExitBig !== undefined} onkeydown={(event) => list && handleGridKey(event, list)}>
  {@render header()}
  {#if hasAnything}
    <div class="toolbar">
      <div class="search">
        <Search size="1.05rem" aria-hidden="true" />
        <input
          bind:this={searchInput}
          type="search"
          placeholder={m.gameList_toolbar_searchShortcut()}
          bind:value={query}
          aria-label={m.gameList_toolbar_searchLabel()}
        >
      </div>

      {#if storesInLibrary.length > 0 || source !== "all"}
        <select bind:value={source} aria-label={m.gameList_sources_label()}>
          {#each sourceOptions as option (option)}
            <option value={option}>
              {option === "all" ? m.gameList_sources_all() : option === "local" ? m.gameList_sources_local() : storeName(option)}
              ({perSource[option] ?? 0})
            </option>
          {/each}
        </select>
      {/if}

      <select bind:value={sortBy} aria-label={m.gameList_toolbar_sortLabel()}>
        <option value="name-asc">{m.gameList_toolbar_sortNameAsc()}</option>
        <option value="name-desc">{m.gameList_toolbar_sortNameDesc()}</option>
        <option value="last-played">{m.gameList_toolbar_sortLastPlayed()}</option>
        <option value="recently-added">{m.gameList_toolbar_sortRecentlyAdded()}</option>
        <option value="playtime">{m.gameList_toolbar_sortPlaytime()}</option>
        <option value="runner">{m.gameList_toolbar_sortRunner()}</option>
      </select>

      <div class="toolbar-end">
        {#if viewMode === "grid"}
          <input
            type="range"
            class="size"
            min="130"
            max="260"
            step="10"
            bind:value={cardSize}
            aria-label={m.gameList_toolbar_cardSize()}
            title={m.gameList_toolbar_cardSize()}
          >
        {/if}

        <div class="segmented" role="group" aria-label={m.gameList_toolbar_viewToggleLabel()}>
          <button
            type="button"
            class:active={viewMode === "grid"}
            aria-pressed={viewMode === "grid"}
            onclick={() => (viewMode = "grid")}
            aria-label={m.gameList_toolbar_gridView()}
            title={m.gameList_toolbar_gridView()}
          >
            <LayoutGrid size="1.1rem" aria-hidden="true" />
          </button>
          <button
            type="button"
            class:active={viewMode === "list"}
            aria-pressed={viewMode === "list"}
            onclick={() => (viewMode = "list")}
            aria-label={m.gameList_toolbar_listView()}
            title={m.gameList_toolbar_listView()}
          >
            <List size="1.1rem" aria-hidden="true" />
          </button>
        </div>
      </div>
    </div>

    <LibraryChips bind:collection {counts} categories={$libraryMeta.categories} />
  {/if}

  {#if loadError && !hasAnything}
    <p class="load-error">{m.gameList_loadFailed({ error: backendError(loadError) })}</p>
  {:else if !hasAnything}
    <div class="empty-state">
      <span class="empty-icon"><Gamepad2 size="1.5rem" aria-hidden="true" /></span>
      <h3>{m.gameList_emptyLibrary_title()}</h3>
      <p>{m.gameList_emptyLibrary_hint()}</p>
      {#if nativeLibrary}
        <p class="native-library">{m.gameList_emptyLibrary_nativeFound({ path: nativeLibrary })}</p>
      {/if}
      <FirstSteps {onAddNew} {onRunSetup} {onConnectStore} {onImport} />
    </div>
  {:else if shown.installed.length === 0 && shown.available.length === 0}
    {#if query.trim()}
      <div class="empty-state">
        <span class="empty-icon"><Search size="1.5rem" aria-hidden="true" /></span>
        <h3>{m.gameList_emptySearch_title()}</h3>
        <p>{m.gameList_emptySearch_hint({ query })}</p>
      </div>
    {:else}
      <div class="empty-state">
        <span class="empty-icon"><FolderOpen size="1.5rem" aria-hidden="true" /></span>
        <h3>{m.gameList_emptyCollection_title()}</h3>
        <p>{m.gameList_emptyCollection_hint()}</p>
      </div>
    {/if}
  {:else}
    {#if continuePlaying.length > 0}
      <section class="section">
        <h2 class="section-title">{m.gameList_section_continue()}</h2>
        <div class="strip" style:--card-min="{cardSize}px">
          {#each continuePlaying as entry (entry.key)}
            {@render entryView(entry, false)}
          {/each}
        </div>
      </section>
    {/if}
    {#if shown.installed.length > 0}
      {@render section("installed", m.gameList_section_installed(), shown.installed)}
    {/if}
    {#if shown.available.length > 0}
      {@render section("available", m.gameList_section_available(), shown.available)}
    {/if}
  {/if}
</div>

{#if steamNotice}
  <div class="notice {steamNotice.kind}" role="status">{steamNotice.text}</div>
{/if}

<NotesDialog game={showingNotes} onClose={() => (showingNotes = null)} />

<ConfirmDialog
  open={filesMissing !== null}
  title={m.gameList_filesMissing_title()}
  message={m.gameList_filesMissing_message({ reason: filesMissing?.message ?? "" })}
  confirmLabel={m.gameList_filesMissing_confirm()}
  onConfirm={removeWithoutFiles}
  onCancel={() => (filesMissing = null)}
/>

<ConfirmDialog
  open={steamConfirm !== null}
  title={steamConfirm?.closeFirst ? m.gameList_steam_closeFirstTitle() : m.gameList_steam_confirmTitle()}
  message={steamConfirm?.closeFirst
    ? m.gameList_steam_closeFirstMessage({
        action:
          steamConfirm.action === "export"
            ? m.gameList_steam_closeFirstActionExport({ name: steamConfirm.game.name })
            : m.gameList_steam_closeFirstActionRemove({ name: steamConfirm.game.name }),
      })
    : steamConfirm
      ? m.gameList_steam_confirmMessage({
          action:
            steamConfirm.action === "export"
              ? m.gameList_steam_confirmActionExport({ name: steamConfirm.game.name })
              : m.gameList_steam_confirmActionRemove({ name: steamConfirm.game.name }),
        })
      : ""}
  confirmLabel={steamConfirm?.closeFirst ? m.gameList_steam_closeFirstButton() : m.gameList_steam_confirmButton()}
  onConfirm={() => steamConfirm && runSteamAction(steamConfirm.game, steamConfirm.action, true, steamConfirm.closeFirst)}
  onCancel={() => (steamConfirm = null)}
/>

<style>
  .notice {
    position: fixed;
    bottom: 1.4rem;
    left: 50%;
    transform: translateX(-50%);
    z-index: 20;
    max-width: min(36rem, calc(100vw - 2rem));
    padding: 0.75rem 1.1rem;
    border: 1px solid var(--border-strong);
    border-radius: 10px;
    background: var(--popover);
    color: var(--text);
    box-shadow: var(--shadow-md);
  }

  .notice.done {
    border-color: var(--success-line);
    color: var(--success);
  }

  .load-error {
    color: var(--danger);
  }

  .notice.error {
    border-color: var(--danger-line);
    color: var(--danger);
  }

  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.6rem;
    margin-bottom: 1rem;
  }

  .toolbar select {
    width: auto;
  }

  /* One line in a small window too: the cards' size stays as it was set. */
  @media (max-width: 1100px) {
    .toolbar {
      flex-wrap: nowrap;
    }

    .toolbar select {
      flex: 0 1 9rem;
      min-width: 6rem;
      white-space: nowrap;
    }

    .toolbar .search {
      min-width: 7rem;
    }

    .size {
      display: none;
    }
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(var(--card-min, 170px), 1fr));
    gap: 1.1em;
  }

  /* One row of cards at the grid's size; scrolls sideways when it's more. */
  .strip {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: var(--card-min, 170px);
    gap: 1.1em;
    overflow-x: auto;
    /* Room at the top for a card to rise when it's pointed at. */
    margin-top: -4px;
    padding: 4px 0 0.4em;
  }

  .toolbar-end {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 1.1rem;
  }

  .size {
    width: 8rem;
  }

  .count {
    color: var(--text-dim);
    font-size: 0.93rem;
    font-weight: 500;
  }

  .section {
    margin-bottom: 2.2rem;
  }

  .section-title {
    margin-bottom: 0.9rem;
    font-size: 1.1rem;
  }

  .section-toggle {
    gap: 0.45rem;
    min-height: 0;
    margin-left: -0.25rem;
    padding: 0.15rem 0.5rem 0.15rem 0.2rem;
    background: none;
    border: none;
    color: var(--text-strong);
    font-size: 1.1rem;
    font-weight: 600;
  }

  .section-toggle:hover:not(:disabled) {
    color: var(--text);
  }

  .chevron {
    display: inline-flex;
    color: var(--text-dim);
    transition: transform 0.15s;
  }

  .chevron.collapsed {
    transform: rotate(-90deg);
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 0.5em;
  }

  .native-library {
    max-width: 60ch;
    font-size: 0.9em;
  }

  .search {
    position: relative;
    flex: 1;
    min-width: 12rem;
    max-width: 26rem;
    color: var(--text-dim);
  }

  .search :global(svg) {
    position: absolute;
    top: 50%;
    left: 0.75rem;
    transform: translateY(-50%);
    pointer-events: none;
  }

  .search input {
    padding-left: 2.3rem;
  }
</style>
