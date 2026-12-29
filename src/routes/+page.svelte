<script lang="ts">
  import Disc3 from "@lucide/svelte/icons/disc-3";
  import Plus from "@lucide/svelte/icons/plus";
  import * as m from "#lib/paraglide/messages.js";
  import { initCloudSaves } from "#lib/stores/cloudSaves.ts";
  import { onMount, tick } from "svelte";
  import { isSettingsView, neighborView, type View } from "#lib/navigation.ts";
  import Sidebar from "#lib/components/Sidebar.svelte";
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
  import { followGamepads } from "#lib/gamepad.ts";
  import { jumpShelf, setFullscreen, startsInBigPicture } from "#lib/bigPicture.ts";
  import { hasUnsaved, unsavedMessage } from "#lib/unsaved.ts";
  import Modal from "#lib/components/Modal.svelte";
  import Boundary from "#lib/components/Boundary.svelte";
  import Toasts from "#lib/components/Toasts.svelte";
  import UpdateDialog from "#lib/components/UpdateDialog.svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { attempt } from "#lib/stores/actionError.ts";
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
  import { notInstalled, storeGames, watchStoreUpdates } from "#lib/stores/gameStores.ts";
  import { gameKey } from "#lib/stores/libraryMeta.ts";
  import { refreshAppVersion } from "#lib/stores/system.ts";
  import { watchForUpdates } from "#lib/stores/updates.ts";
  import type { Game, StoreGame } from "#lib/types.ts";

  // Right after a restore (which reloads the window), back on the Backup
  // page, saying what was restored.
  const restoredBackup = takeRestoredBackup();
  let view = $state<View>(restoredBackup ? "backup" : "library");
  // The prefix the prefixes page opens at, when a game's details sent us there.
  let prefixFocus = $state<string | null>(null);

  // Where "Settings" leads: the page last open there.
  let lastSettings = $state<View>("performance");
  $effect(() => {
    if (isSettingsView(view)) lastSettings = view;
  });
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

  async function openGame(key: string) {
    view = "library";
    openGameKey = key;
    await tick();
    mainEl.scrollTop = 0;
  }

  // To the page of a game just added: in the list, the search or a filter may
  // hide it. Once its form is gone, and not away from another one's changes.
  async function showAdded(game: Game | undefined) {
    await tick();
    if (game && !hasUnsaved()) openGame(gameKey(game));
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
  const waitingInstallers = $state<string[]>([]);
  const dialogOpen = $derived(editing !== null || importing || pickingArtworkFor !== null || installingStoreGame !== null || installingExePath !== null);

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
    show(neighborView(view, step, lastSettings));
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
    // The window fills the screen there from the start (big_picture.rs).
    startsInBigPicture()
      .then((starts) => {
        if (!starts || restoredBackup) return;
        // It shows the library, whatever was opened until the answer.
        view = "library";
        big = true;
      })
      .catch(() => {});
  });

  // In the background; the library shows what it finds.
  onMount(watchStoreUpdates);

  let updatesOpen = $state(false);
  onMount(watchForUpdates);
</script>

<div class="shell">
  <Sidebar {view} hidden={big} {lastSettings} onShow={show} onBigPicture={enterBigPicture} onUpdates={() => (updatesOpen = true)} />

  <main bind:this={mainEl}>
    {#key view}
      <Boundary>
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
      </Boundary>
    {/key}
  </main>
</div>

<Modal open={editing !== null} title={modalTitle} wide onClose={() => leave(() => (editing = null))}>
  <GameForm
    existingGame={modalGame}
    onSuccess={(added) => {
      editing = null;
      showAdded(added);
    }}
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
    <InstallDialog
      exePath={installingExePath}
      onClose={(added) => {
        installingExePath = null;
        showAdded(added);
      }}
      onBusyChange={(busy) => (installerRunning = busy)}
    />
  {/if}
</Modal>

<UpdateDialog open={updatesOpen} onClose={() => (updatesOpen = false)} />

<Toasts showsError={(key) => view === "library" && (openGameKey === key || (openGameKey === null && !big))} onOpenGame={(key) => leave(() => openGame(key))} />

<ConfirmDialog
  open={leaving !== null}
  title={m.unsaved_title()}
  message={unsavedMessage() ?? m.unsaved_message()}
  confirmLabel={m.unsaved_discard()}
  onConfirm={() => {
    leaving?.();
    leaving = null;
  }}
  onCancel={() => (leaving = null)}
/>

<style>
  /* Beside the heading in a small window too. */
  .page-header > :first-child {
    min-width: min(12rem, 100%);
  }

  .header-actions {
    display: flex;
    flex-shrink: 0;
    flex-wrap: wrap;
    gap: 0.6rem;
  }

  .shell {
    display: flex;
    height: 100vh;
  }

  main {
    flex: 1;
    min-width: 0;
    padding: 1.9rem 2.2rem 2.5rem;
    overflow-y: auto;
    scrollbar-gutter: stable;
  }
</style>
