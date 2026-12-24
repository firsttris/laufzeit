<!-- A library entry's menu, on its card and its list row. -->
<script lang="ts">
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import ShieldCheck from "@lucide/svelte/icons/shield-check";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import Pencil from "@lucide/svelte/icons/pencil";
  import NotebookText from "@lucide/svelte/icons/notebook-text";
  import Monitor from "@lucide/svelte/icons/monitor";
  import Minus from "@lucide/svelte/icons/minus";
  import LayoutGrid from "@lucide/svelte/icons/layout-grid";
  import Download from "@lucide/svelte/icons/download";
  import Image from "@lucide/svelte/icons/image";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import * as m from "#lib/paraglide/messages.js";
  import type { Snippet } from "svelte";
  import { maintainStoreGame, storeInstalls, storeUpdates } from "#lib/stores/gameStores.ts";
  import Menu from "./Menu.svelte";
  import type { GameItem } from "./gameItem.svelte";

  let {
    item,
    inSteam,
    label,
    triggerClass,
    trigger,
    onEdit,
    onEditArtwork,
    onExportToSteam,
    onRemoveFromSteam,
    onShowNotes,
  }: {
    item: GameItem;
    inSteam: boolean;
    label: string;
    triggerClass?: string;
    trigger: Snippet;
    onEdit: () => void;
    onEditArtwork: () => void;
    onExportToSteam: () => void;
    onRemoveFromSteam: () => void;
    // Only given for a game that has notes.
    onShowNotes?: () => void;
  } = $props();
</script>

<Menu {label} {triggerClass} {trigger}>
  {#snippet items(close)}
    {#if onShowNotes}
      <button
        type="button"
        role="menuitem"
        onclick={() => {
          close();
          onShowNotes();
        }}
      >
        <NotebookText size="1rem" aria-hidden="true" />
        {m.gameCard_menuShowNotes()}
      </button>
    {/if}
    <button
      type="button"
      role="menuitem"
      onclick={() => {
        close();
        onEditArtwork();
      }}
    >
      <Image size="1rem" aria-hidden="true" />
      {m.library_selectArtworkTitle()}
    </button>
    <button
      type="button"
      role="menuitem"
      onclick={() => {
        close();
        onEdit();
      }}
    >
      <Pencil size="1rem" aria-hidden="true" />
      {m.library_editGameTitle()}
    </button>
    <span class="divider" role="separator"></span>
    <button
      type="button"
      role="menuitem"
      onclick={() => {
        close();
        item.showInFileManager();
      }}
    >
      <FolderOpen size="1rem" aria-hidden="true" />
      {m.gameCard_menuShowInFileManager()}
    </button>
    <button
      type="button"
      role="menuitem"
      disabled={item.shortcutState === "creating"}
      onclick={() => {
        close();
        item.createShortcut("desktop");
      }}
    >
      <Monitor size="1rem" aria-hidden="true" />
      {m.gameCard_menuDesktopShortcut()}
    </button>
    <button
      type="button"
      role="menuitem"
      disabled={item.shortcutState === "creating"}
      onclick={() => {
        close();
        item.createShortcut("menu");
      }}
    >
      <LayoutGrid size="1rem" aria-hidden="true" />
      {m.gameCard_menuMenuShortcut()}
    </button>
    <button
      type="button"
      role="menuitem"
      onclick={() => {
        close();
        onExportToSteam();
      }}
    >
      <RefreshCw size="1rem" aria-hidden="true" />
      {inSteam ? m.gameCard_menuUpdateInSteam() : m.gameCard_menuAddToSteam()}
    </button>
    {#if inSteam}
      <button
        type="button"
        role="menuitem"
        onclick={() => {
          close();
          onRemoveFromSteam();
        }}
      >
        <Minus size="1rem" aria-hidden="true" />
        {m.gameCard_menuRemoveFromSteam()}
      </button>
    {/if}
    {#if item.storeKey}
      <span class="divider" role="separator"></span>
      {#if $storeUpdates.has(item.game.id)}
        <button
          type="button"
          role="menuitem"
          disabled={item.storeKey in $storeInstalls}
          onclick={() => {
            close();
            maintainStoreGame(item.game, "update");
          }}
        >
          <Download size="1rem" aria-hidden="true" />
          {m.gameCard_menuUpdate()}
        </button>
      {/if}
      <button
        type="button"
        role="menuitem"
        disabled={item.storeKey in $storeInstalls}
        onclick={() => {
          close();
          maintainStoreGame(item.game, "repair");
        }}
      >
        <ShieldCheck size="1rem" aria-hidden="true" />
        {m.gameCard_menuRepair()}
      </button>
    {/if}
    <span class="divider" role="separator"></span>
    <button
      type="button"
      role="menuitem"
      class="danger"
      onclick={() => {
        close();
        item.confirmingRemove = true;
      }}
    >
      <Trash2 size="1rem" aria-hidden="true" />
      {item.fromStore ? m.gameCard_menuUninstall() : m.common_remove()}
    </button>
  {/snippet}
</Menu>
