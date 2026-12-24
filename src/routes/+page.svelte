<script lang="ts">
  import ChartColumn from "@lucide/svelte/icons/chart-column";
  import Tv from "@lucide/svelte/icons/tv";
  import CircleArrowUp from "@lucide/svelte/icons/circle-arrow-up";
  import Disc3 from "@lucide/svelte/icons/disc-3";
  import Plus from "@lucide/svelte/icons/plus";
  import X from "@lucide/svelte/icons/x";
  import Archive from "@lucide/svelte/icons/archive";
  import Image from "@lucide/svelte/icons/image";
  import Store from "@lucide/svelte/icons/store";
  import Atom from "@lucide/svelte/icons/atom";
  import ChartLine from "@lucide/svelte/icons/chart-line";
  import Monitor from "@lucide/svelte/icons/monitor";
  import Gauge from "@lucide/svelte/icons/gauge";
  import Layers from "@lucide/svelte/icons/layers";
  import BookOpen from "@lucide/svelte/icons/book-open";
  import Box from "@lucide/svelte/icons/box";
  import Download from "@lucide/svelte/icons/download";
  import Library from "@lucide/svelte/icons/library";
  import * as m from "#lib/paraglide/messages.js";
  import { initCloudSaves } from "#lib/stores/cloudSaves.ts";
  import { onMount } from "svelte";
  import GameList from "#lib/components/GameList.svelte";
  import GameForm from "#lib/components/GameForm.svelte";
  import RunnerList from "#lib/components/RunnerList.svelte";
  import PrefixManager from "#lib/components/PrefixManager.svelte";
  import PerformanceSettings from "#lib/components/PerformanceSettings.svelte";
  import GraphicsSettings from "#lib/components/GraphicsSettings.svelte";
  import OverlaySettings from "#lib/components/OverlaySettings.svelte";
  import ProtonSettings from "#lib/components/ProtonSettings.svelte";
  import GameSourcesSettings from "#lib/components/GameSourcesSettings.svelte";
  import SteamGridDbSettings from "#lib/components/SteamGridDbSettings.svelte";
  import ArtworkPicker from "#lib/components/ArtworkPicker.svelte";
  import ImportDialog from "#lib/components/ImportDialog.svelte";
  import InstallDialog from "#lib/components/InstallDialog.svelte";
  import StoreInstallDialog from "#lib/components/StoreInstallDialog.svelte";
  import StatisticsView from "#lib/components/StatisticsView.svelte";
  import StoresSettings from "#lib/components/StoresSettings.svelte";
  import BackupSettings from "#lib/components/BackupSettings.svelte";
  import { takeRestoredBackup } from "#lib/stores/backup.ts";
  import DownloadsView from "#lib/components/DownloadsView.svelte";
  import ConfirmDialog from "#lib/components/ConfirmDialog.svelte";
  import { actionError } from "#lib/stores/actionError.ts";
  import { followGamepads } from "#lib/gamepad.ts";
  import { jumpShelf, setFullscreen, startsInBigPicture } from "#lib/bigPicture.ts";
  import { hasUnsaved } from "#lib/unsaved.ts";
  import Modal from "#lib/components/Modal.svelte";
  import UpdateDialog from "#lib/components/UpdateDialog.svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { attempt } from "#lib/stores/actionError.ts";
  import { backendError, getLocale, setLocale, type Locale } from "#lib/i18n/index.svelte.ts";
  import {
    games,
    initGameEvents,
    launchGame,
    listenForPendingInstall,
    takePendingInstall,
    takePendingLaunch,
    listenForPendingLaunch,
  } from "#lib/stores/games.ts";
  import { listenForConfigChanges } from "#lib/stores/library.ts";
  import { checkStoreUpdates, notInstalled, storeGames, storeInstallErrors, storeInstalls } from "#lib/stores/gameStores.ts";
  import { appVersion, refreshAppVersion } from "#lib/stores/system.ts";
  import { update, watchForUpdates } from "#lib/stores/updates.ts";
  import type { Game, StoreGame } from "#lib/types.ts";

  type View =
    | "library"
    | "statistics"
    | "prefixes"
    | "runners"
    | "performance"
    | "graphics"
    | "overlay"
    | "proton"
    | "stores"
    | "downloads"
    | "steamgriddb"
    | "gameSources"
    | "backup";
  // Right after a restore (which reloads the window), back on the Backup
  // page, saying what was restored.
  const restoredBackup = takeRestoredBackup();
  let view = $state<View>(restoredBackup ? "backup" : "library");
  // The prefix the prefixes page opens at, when a game's details sent us there.
  let prefixFocus = $state<string | null>(null);

  type NavItem = { view: View; label: () => string; icon: typeof Library };
  // Games and what's needed to run them; the settings every game starts
  // with (overridable in the game dialog's tabs of the same names); and
  // Laufzeit's own.
  const NAV: { label?: () => string; title?: () => string; items: NavItem[] }[] = [
    {
      items: [
        { view: "library", label: () => m.nav_library(), icon: Library },
        { view: "downloads", label: () => m.nav_downloads(), icon: Download },
        { view: "statistics", label: () => m.nav_statistics(), icon: ChartColumn },
        { view: "prefixes", label: () => m.nav_prefixes(), icon: Box },
        { view: "runners", label: () => m.nav_runners(), icon: Layers },
      ],
    },
    {
      label: () => m.nav_perGameGroupLabel(),
      title: () => m.nav_perGameGroupTitle(),
      items: [
        { view: "performance", label: () => m.nav_performance(), icon: Gauge },
        { view: "graphics", label: () => m.nav_graphics(), icon: Monitor },
        { view: "overlay", label: () => m.nav_overlay(), icon: ChartLine },
        { view: "proton", label: () => m.nav_proton(), icon: Atom },
      ],
    },
    {
      label: () => m.nav_appGroupLabel(),
      items: [
        { view: "stores", label: () => m.nav_stores(), icon: Store },
        { view: "steamgriddb", label: () => m.nav_steamgriddb(), icon: Image },
        { view: "gameSources", label: () => m.nav_gameSources(), icon: BookOpen },
        { view: "backup", label: () => m.nav_backup(), icon: Archive },
      ],
    },
  ];
  let mainEl: HTMLElement;
  // Each page starts at its top.
  $effect(() => {
    void view;
    mainEl.scrollTop = 0;
  });
  // The game whose page is open in the library.
  let openGameKey = $state<string | null>(null);
  let importing = $state(false);
  let editing = $state<Game | "new" | null>(null);
  let pickingArtworkFor = $state<Game | null>(null);
  // As it is now: the dialog stays open and shows what was chosen
  const artworkGame = $derived($games.find((game) => game.id === pickingArtworkFor?.id) ?? pickingArtworkFor);
  let installingExePath = $state<string | null>(null);
  let installerRunning = $state(false);
  let installingStoreGame = $state<StoreGame | null>(null);

  let availableCount = $derived(notInstalled($storeGames).length);
  let downloadCount = $derived(new Set([...Object.keys($storeInstalls), ...Object.keys($storeInstallErrors)]).size);
  // What to do once the user agreed to drop the changes in the open form.
  let leaving = $state<(() => void) | null>(null);

  function leave(action: () => void) {
    if (hasUnsaved()) leaving = action;
    else action();
  }

  function show(next: View) {
    if (next === view && next === "library") openGameKey = null;
    if (next === view && next !== "prefixes") return;
    leave(() => {
      prefixFocus = null;
      openGameKey = null;
      view = next;
    });
  }

  let modalGame = $derived(editing && editing !== "new" ? editing : undefined);
  let modalTitle = $derived(editing === "new" ? m.library_addGameTitle() : m.library_editGameTitle());

  // If the app was started via a desktop shortcut (--launch <id>), jump
  // straight into starting that game instead of just showing the library.
  // If it was started via the "Mit Laufzeit installieren" context menu entry
  // (--install <exe-path>) — or a second such click handed its path off to
  // this already-running instance — open the install dialog instead.
  // The listeners go in first: a handoff arriving while the startup
  // arguments are still being read would otherwise be lost.
  onMount(() => {
    const listeners = Promise.all([
      listenForPendingLaunch((gameId) => {
        initGameEvents();
        initCloudSaves();
        launchGame(gameId);
      }),
      listenForPendingInstall(openInstaller),
      listenForConfigChanges(),
    ]);
    listeners.then(takePending);
    refreshAppVersion().catch(() => {});
    return () => {
      listeners.then((unlisten) => {
        for (const stop of unlisten) stop();
      });
    };
  });

  async function takePending() {
    // Each on its own, so one that fails doesn't skip the other.
    const [pendingGameId, pendingExePath] = await Promise.all([takePendingLaunch().catch(() => null), takePendingInstall().catch(() => null)]);
    if (pendingGameId) {
      view = "library";
      initGameEvents();
      initCloudSaves();
      launchGame(pendingGameId);
    }
    if (pendingExePath) openInstaller(pendingExePath);
  }

  // "Install with Laufzeit" while a dialog is open: after it, so nothing in
  // it is lost.
  let waitingInstallers = $state<string[]>([]);
  const dialogOpen = $derived(editing !== null || pickingArtworkFor !== null || installingStoreGame !== null || installingExePath !== null);

  function openInstaller(exePath: string) {
    if (exePath !== installingExePath && !waitingInstallers.includes(exePath)) waitingInstallers.push(exePath);
  }

  async function pickSetup() {
    const selected = await open({ filters: [{ name: m.library_setupFilterName(), extensions: ["exe", "msi", "iso", "EXE", "MSI", "ISO"] }] });
    if (typeof selected === "string") openInstaller(selected);
  }

  $effect(() => {
    if (!dialogOpen && leaving === null && waitingInstallers.length > 0) installingExePath = waitingInstallers.shift()!;
  });

  // The gamepad's shoulder buttons.
  function turnPage(step: 1 | -1) {
    if (big) {
      if (openGameKey === null) jumpShelf(step);
      return;
    }
    const views = NAV.flatMap((group) => group.items.map((item) => item.view));
    show(views[(views.indexOf(view) + step + views.length) % views.length]!);
  }

  onMount(() => followGamepads(turnPage));

  // The view for a controller: the library alone, larger and filling the screen.
  let big = $state(false);

  function enterBigPicture() {
    leave(() => {
      view = "library";
      openGameKey = null;
      big = true;
      setFullscreen(true).catch(() => {});
    });
  }

  function exitBigPicture() {
    big = false;
    openGameKey = null;
    setFullscreen(false).catch(() => {});
  }

  $effect(() => {
    document.documentElement.classList.toggle("big-picture", big);
  });

  onMount(() => {
    // Gamescope fills the screen with it already.
    startsInBigPicture()
      .then((starts) => {
        if (!starts || restoredBackup) return;
        // It shows the library, whatever was opened until the answer.
        view = "library";
        big = true;
      })
      .catch(() => {});
  });

  // Once a day, in the background; the library shows what it finds.
  onMount(() => {
    checkStoreUpdates().catch(() => {});
  });

  let updatesOpen = $state(false);
  onMount(watchForUpdates);
</script>

<div class="shell">
  <nav class="sidebar" hidden={big}>
    <div class="brand"><img src="/favicon.png" alt="">Laufzeit</div>
    {#each NAV as group (group.items[0].view)}
      {#if group.label}
        <div class="nav-group" title={group.title?.()}>{group.label()}</div>
      {/if}
      {#each group.items as item (item.view)}
        <button
          type="button"
          class="nav-item"
          class:active={view === item.view}
          aria-current={view === item.view ? "page" : undefined}
          onclick={() => show(item.view)}
        >
          <item.icon size="1.15rem" aria-hidden="true" />
          {item.label()}
          {#if item.view === "downloads" && downloadCount > 0}
            <span class="nav-badge" class:failed={Object.keys($storeInstalls).length === 0}>{downloadCount}</span>
          {/if}
        </button>
      {/each}
    {/each}
    <div class="nav-spacer"></div>
    <button type="button" class="nav-item" title={m.nav_bigPictureTitle()} onclick={enterBigPicture}>
      <Tv size="1.15rem" aria-hidden="true" />
      {m.nav_bigPicture()}
    </button>
    <div class="lang-switch segmented" role="group" aria-label={m.nav_languageSwitcher()}>
      {#each ["de", "en"] as const as lng (lng)}
        <button type="button" class:active={getLocale() === lng} aria-pressed={getLocale() === lng} onclick={() => setLocale(lng as Locale)}>
          {lng.toUpperCase()}
        </button>
      {/each}
    </div>
    {#if $appVersion}
      {#if $update.kind === "available" || $update.kind === "ready"}
        <button type="button" class="update" onclick={() => (updatesOpen = true)}>
          <CircleArrowUp size="1.1rem" aria-hidden="true" />
          {$update.kind === "ready" ? m.updates_restart() : m.nav_updateAvailable({ version: $update.version })}
        </button>
      {/if}
      <button type="button" class="version" title={m.updates_versionTitle()} onclick={() => (updatesOpen = true)}>v{$appVersion}</button>
    {/if}
  </nav>

  <main bind:this={mainEl}>
    {#if view === "library"}
      <GameList
        onEdit={(game) => {
          editing = game;
        }}
        onEditArtwork={(game) => (pickingArtworkFor = game)}
        onAddNew={() => {
          editing = "new";
        }}
        onRunSetup={() => attempt(pickSetup)}
        onImport={() => (importing = true)}
        onConnectStore={() => show("stores")}
        onInstallStoreGame={(game) => (installingStoreGame = game)}
        onShowPrefix={(path) => {
          // Its page is only in the desktop view.
          if (big) exitBigPicture();
          prefixFocus = path;
          view = "prefixes";
        }}
        bind:openKey={openGameKey}
        onExitBig={big ? exitBigPicture : undefined}
      >
        {#snippet header()}
          <div class="page-header">
            <div>
              <h1>{m.library_heading()}</h1>
              {#if $games.length > 0 || availableCount > 0}
                <p class="subtitle">
                  {m.library_gameCount({ count: $games.length })}
                  {#if availableCount > 0}
                    · {m.library_storeAvailableCount({ count: availableCount })}
                  {/if}
                </p>
              {/if}
            </div>
            <div class="header-actions">
              <button type="button" title={m.library_runSetupTitle()} onclick={() => attempt(pickSetup)}>
                <Disc3 size="1.1em" aria-hidden="true" />
                {m.library_runSetup()}
              </button>
              <button
                type="button"
                class="primary"
                onclick={() => {
                  editing = "new";
                }}
              >
                <Plus size="1.1em" aria-hidden="true" />
                {m.library_addGame()}
              </button>
            </div>
          </div>
        {/snippet}
      </GameList>
    {:else if view === "statistics"}
      <StatisticsView
        onOpen={(key) => {
          show("library");
          openGameKey = key;
        }}
      />
    {:else if view === "prefixes"}
      <PrefixManager
        focusPath={prefixFocus}
        onEditGame={(game) => {
          editing = game;
        }}
      />
    {:else if view === "runners"}
      <RunnerList
        onEditGame={(game) => {
          editing = game;
        }}
      />
    {:else if view === "performance"}
      <PerformanceSettings />
    {:else if view === "graphics"}
      <GraphicsSettings />
    {:else if view === "overlay"}
      <OverlaySettings />
    {:else if view === "proton"}
      <ProtonSettings />
    {:else if view === "downloads"}
      <div class="page-header">
        <h1>{m.downloads_heading()}</h1>
      </div>
      <DownloadsView onInstallStoreGame={(game) => (installingStoreGame = game)} />
    {:else if view === "stores"}
      <StoresSettings />
    {:else if view === "backup"}
      <BackupSettings restored={restoredBackup} />
    {:else if view === "gameSources"}
      <GameSourcesSettings />
    {:else}
      <SteamGridDbSettings />
    {/if}
  </main>
</div>

<Modal open={editing !== null} title={modalTitle} wide onClose={() => leave(() => (editing = null))}>
  <GameForm
    existingGame={modalGame}
    onSuccess={() => (editing = null)}
    onRunSetup={(path) => {
      editing = null;
      openInstaller(path);
    }}
    onImport={() => {
      editing = null;
      importing = true;
    }}
  />
</Modal>

<ImportDialog open={importing} onClose={() => (importing = false)} />

<Modal
  open={artworkGame !== null}
  title={artworkGame ? m.artworkPicker_title({ name: artworkGame.name }) : m.library_selectArtworkTitle()}
  wide
  onClose={() => (pickingArtworkFor = null)}
>
  {#if artworkGame}
    <ArtworkPicker game={artworkGame} />
  {/if}
</Modal>

<Modal
  open={installingStoreGame !== null}
  title={installingStoreGame ? m.storeInstall_title({ name: installingStoreGame.title }) : m.storeInstall_titleFallback()}
  onClose={() => (installingStoreGame = null)}
>
  {#if installingStoreGame}
    <StoreInstallDialog game={installingStoreGame} onClose={() => (installingStoreGame = null)} />
  {/if}
</Modal>

<Modal open={installingExePath !== null} title={m.library_installTitle()} closable={!installerRunning} onClose={() => leave(() => (installingExePath = null))}>
  {#if installingExePath}
    <InstallDialog exePath={installingExePath} onClose={() => (installingExePath = null)} onBusyChange={(busy) => (installerRunning = busy)} />
  {/if}
</Modal>

<UpdateDialog open={updatesOpen} onClose={() => (updatesOpen = false)} />

{#if $actionError}
  <div class="action-error" role="alert">
    <span>{backendError($actionError)}</span>
    <button type="button" class="icon-btn ghost-icon" aria-label={m.common_close()} onclick={() => ($actionError = null)}>
      <X size="1.05rem" aria-hidden="true" />
    </button>
  </div>
{/if}

<ConfirmDialog
  open={leaving !== null}
  title={m.unsaved_title()}
  message={m.unsaved_message()}
  confirmLabel={m.unsaved_discard()}
  onConfirm={() => {
    leaving?.();
    leaving = null;
  }}
  onCancel={() => (leaving = null)}
/>

<style>
  .header-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
  }

  .action-error {
    position: fixed;
    right: 1.5rem;
    bottom: 1.5rem;
    z-index: 200;
    max-width: 32rem;
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.6rem 0.7rem 0.6rem 1.1rem;
    border: 1px solid var(--danger-line);
    border-radius: 10px;
    background: var(--popover);
    color: var(--danger);
    box-shadow: var(--shadow-lg);
  }

  .shell {
    display: flex;
    height: 100vh;
  }

  .sidebar {
    width: 236px;
    flex-shrink: 0;
    background: var(--sidebar);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    padding: 1.1rem 0.8rem 0.9rem;
    gap: 2px;
    overflow-y: auto;
  }

  .sidebar[hidden] {
    display: none;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    padding: 0.2rem 0.6rem 1.2rem;
    color: var(--text-strong);
    font-weight: 650;
    font-size: 1.2rem;
    letter-spacing: -0.02em;
  }

  .nav-item {
    justify-content: flex-start;
    gap: 0.8rem;
    min-height: 2.35rem;
    flex-shrink: 0;
    padding: 0 0.7rem;
    background: transparent;
    border-color: transparent;
    color: var(--text-muted);
  }

  .nav-item:hover {
    background: var(--hover);
    border-color: transparent;
    color: var(--text-strong);
  }

  .nav-group {
    margin-top: 1.1rem;
    padding: 0.3rem 0.7rem;
    font-size: 0.78rem;
    font-weight: 500;
    color: var(--text-dim);
  }

  .nav-badge {
    margin-left: auto;
    min-width: 1.35rem;
    padding: 0 0.4rem;
    border-radius: 999px;
    background: var(--brand);
    color: var(--on-brand);
    font-size: 0.75rem;
    font-weight: 650;
    line-height: 1.35rem;
    text-align: center;
  }

  .nav-badge.failed {
    background: var(--danger-fill);
    color: #fff;
  }

  .nav-item.active {
    background: var(--active);
    color: var(--text-strong);
  }

  .nav-spacer {
    flex: 1;
  }

  .lang-switch {
    align-self: stretch;
    margin: 0.8rem 0.2rem 0.3rem;
  }

  .update {
    justify-content: flex-start;
    gap: 0.6rem;
    margin: 0.4rem 0.2rem 0.5rem;
    padding: 0 0.7rem;
  }

  .update :global(svg) {
    color: var(--brand);
  }

  .version {
    align-self: flex-start;
    min-height: 0;
    margin: 0 0.6rem;
    padding: 0.1rem 0;
    background: transparent;
    border: none;
    color: var(--text-dim);
    font-size: 0.78rem;
    font-weight: 400;
  }

  .version:hover {
    background: transparent;
    text-decoration: underline;
  }

  main {
    flex: 1;
    min-width: 0;
    padding: 1.9rem 2.2rem 2.5rem;
    overflow-y: auto;
    scrollbar-gutter: stable;
  }

  .brand img {
    width: 2rem;
    height: 2rem;
  }

  .lang-switch button {
    flex: 1;
  }
</style>
