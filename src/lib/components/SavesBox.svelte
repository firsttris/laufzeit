<!-- A game's save backups on its page: make one, restore or delete one. -->
<script lang="ts">
  import Archive from "@lucide/svelte/icons/archive";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import * as m from "#lib/paraglide/messages.js";
  import { backendError, getLocale } from "#lib/i18n/index.svelte.ts";
  import { formatBytes } from "#lib/stores/gameStores.ts";
  import { backUpSaves, deleteSaveBackup, listSaveBackups, restoreSaves } from "#lib/stores/saves.ts";
  import type { Game, SaveBackup, SaveBackups } from "#lib/types.ts";
  import { cloudStates, mayHaveCloudSaves } from "#lib/stores/cloudSaves.ts";
  import CloudSaves from "./CloudSaves.svelte";
  import ConfirmDialog from "./ConfirmDialog.svelte";

  let { game }: { game: Game } = $props();

  // The newest few; the rest on request.
  const SHOWN = 3;

  let saves = $state<SaveBackups>({ backups: [], shared_with: [], linked_documents: null });
  let busy = $state(false);
  let error = $state<unknown>(null);
  let restored = $state(false);
  let all = $state(false);
  let asking = $state<{ action: "restore" | "delete"; backup: SaveBackup } | null>(null);

  const gameId = $derived(game.id);
  const prefix = $derived(game.prefix_path);
  const list = $derived(all ? saves.backups : saves.backups.slice(0, SHOWN));
  const shared = $derived(saves.shared_with.join(", "));

  // A download backs up the saves it replaces.
  const cloudResult = $derived($cloudStates[game.id]?.result);

  $effect(() => {
    void prefix;
    void cloudResult;
    let stale = false;
    listSaveBackups(gameId)
      .then((found) => {
        if (!stale) saves = found;
      })
      .catch(() => {});
    return () => {
      stale = true;
    };
  });

  async function run(work: () => Promise<unknown>) {
    busy = true;
    error = null;
    restored = false;
    try {
      await work();
      saves = await listSaveBackups(gameId);
    } catch (e) {
      error = e;
    } finally {
      busy = false;
    }
  }

  function confirm() {
    const asked = asking;
    asking = null;
    if (asked?.action === "delete") run(() => deleteSaveBackup(gameId, asked.backup.path));
    if (asked?.action === "restore") {
      run(async () => {
        await restoreSaves(gameId, asked.backup.path);
        restored = true;
      });
    }
  }

  const when = (backup: SaveBackup) => new Date(backup.created_at * 1000).toLocaleString(getLocale(), { dateStyle: "medium", timeStyle: "short" });
</script>

<section class="card-box">
  <h2>{m.saves_title()}</h2>
  {#if list.length > 0}
    <ul>
      {#each list as backup (backup.path)}
        <li>
          <span class="text">
            <span class="when">{when(backup)}</span>
            <span class="muted"> {backup.before_restore ? `${m.saves_beforeRestore()} · ` : ""}{formatBytes(backup.size_bytes, getLocale())} </span>
          </span>
          <button type="button" class="small" disabled={busy} onclick={() => (asking = { action: "restore", backup })}>{m.saves_restore()}</button>
          <button
            type="button"
            class="icon-btn ghost-icon"
            disabled={busy}
            title={m.saves_delete()}
            aria-label={m.saves_deleteFrom({ date: when(backup) })}
            onclick={() => (asking = { action: "delete", backup })}
          >
            <Trash2 size="1rem" aria-hidden="true" />
          </button>
        </li>
      {/each}
    </ul>
    {#if saves.backups.length > SHOWN}
      <button type="button" class="ghost more" aria-expanded={all} onclick={() => (all = !all)}>{all ? m.details_less() : m.details_more()}</button>
    {/if}
  {:else}
    <p class="muted">{m.saves_none()}</p>
  {/if}
  {#if shared}
    <p class="muted">{m.saves_shared({ games: shared })}</p>
  {/if}
  {#if saves.linked_documents}
    <p class="muted">{m.saves_linkedDocuments({ path: saves.linked_documents })}</p>
  {/if}
  {#if error}
    <p class="error" role="alert">{backendError(error)}</p>
  {:else if restored}
    <p class="muted" role="status">{m.saves_restored()}</p>
  {/if}
  <button type="button" class="small" disabled={busy} onclick={() => run(() => backUpSaves(gameId))}>
    <Archive size="0.9rem" aria-hidden="true" />
    {busy ? m.saves_busy() : m.saves_backUp()}
  </button>
  {#if mayHaveCloudSaves(game)}
    <CloudSaves {game} />
  {/if}
</section>

<ConfirmDialog
  open={asking !== null}
  title={asking?.action === "delete" ? m.saves_deleteTitle() : m.saves_restoreTitle()}
  message={asking === null
    ? ""
    : asking.action === "delete"
      ? m.saves_deleteMessage({ date: when(asking.backup) })
      : `${m.saves_restoreMessage({ date: when(asking.backup) })}${shared ? ` ${m.saves_shared({ games: shared })}` : ""}`}
  confirmLabel={asking?.action === "delete" ? m.saves_delete() : m.saves_restore()}
  onConfirm={confirm}
  onCancel={() => (asking = null)}
/>

<style>
  section {
    padding: 1.1rem 1.2rem;
    font-size: 0.93rem;
  }

  h2 {
    margin-bottom: 0.6rem;
    font-size: 1.05rem;
  }

  ul {
    margin: 0 0 0.7rem;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.25rem 0;
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .when {
    color: var(--text);
  }

  .muted {
    font-size: 0.87rem;
    color: var(--text-muted);
  }

  p {
    margin: 0 0 0.7rem;
  }

  .error {
    color: var(--danger);
    font-size: 0.87rem;
    overflow-wrap: anywhere;
  }

  .more {
    margin: -0.4rem 0 0.5rem -0.8rem;
  }
</style>
