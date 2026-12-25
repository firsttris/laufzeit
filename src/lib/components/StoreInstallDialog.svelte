<!--
  Installing a store game: where it goes, which prefix and runner it gets.
  Everything is filled in already, so "Install" is usually all it takes.
  The install itself runs on after the dialog closes; its card shows the
  progress.
-->
<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import RunnerSelect from "#lib/components/RunnerSelect.svelte";
  import PrefixSelect from "#lib/components/PrefixSelect.svelte";
  import { loadAll } from "#lib/load.ts";
  import { getLocale } from "#lib/i18n/index.svelte.ts";
  import { refreshPrefixes } from "#lib/stores/prefixes.ts";
  import { latestValue, newestRunner, runnerFields } from "#lib/runnerChoice.ts";
  import { runners, refreshRunners } from "#lib/stores/runners.ts";
  import { formatBytes, freeDiskSpace, getStoreInstallDefaults, installStoreGame, storeName } from "#lib/stores/gameStores.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import { languageName, pickLanguage } from "#lib/storeContent.ts";
  import type { StoreGame, StoreInstallDefaults } from "#lib/types.ts";

  let {
    game,
    onClose,
  }: {
    game: StoreGame;
    onClose: () => void;
  } = $props();

  // "" is a prefix of the game's own, created by the install.
  const NEW_PREFIX = "";

  let defaults = $state<StoreInstallDefaults | null>(null);
  let installDir = $state("");
  let prefixPath = $state(NEW_PREFIX);
  let runner = $state("");
  let language = $state("");
  let withDlc = $state(true);
  let loading = $state(true);
  let error = $state<unknown>(null);

  onMount(() => {
    const loads = loadAll(
      getStoreInstallDefaults(game.store, game.app_name).then((d) => {
        defaults = d;
        installDir = d.install_dir;
        language = pickLanguage(d.languages, getLocale());
      }),
      refreshPrefixes(),
      refreshRunners(),
    );
    loads.catch((e) => (error = e)).finally(() => (loading = false));
  });

  // The newest Proton as the default, also later.
  $effect(() => {
    const newest = newestRunner($runners);
    if (!runner && newest) runner = latestValue(newest.id);
  });

  let download = $derived(formatBytes(defaults?.sizes.download_size, getLocale()));
  let disk = $derived(formatBytes(defaults?.sizes.disk_size, getLocale()));
  let free = $state<number | null>(null);
  let tooSmall = $derived(free !== null && defaults?.sizes.disk_size != null && free < defaults.sizes.disk_size);

  $effect(() => {
    const dir = installDir.trim();
    let current = true;
    freeDiskSpace(dir)
      .catch(() => null)
      .then((bytes) => {
        if (current) free = bytes;
      });
    return () => (current = false);
  });

  let canInstall = $derived(!loading && installDir.trim() !== "" && runner !== "");

  async function browse() {
    error = null;
    try {
      const selected = await open({ directory: true, defaultPath: installDir || undefined });
      if (typeof selected === "string") installDir = selected;
    } catch (e) {
      error = e;
    }
  }

  function handleSubmit(event: Event) {
    event.preventDefault();
    if (!canInstall) return;
    // Runs on in the background; the card shows its progress and any error.
    installStoreGame(game.store, game.app_name, {
      install_dir: installDir.trim(),
      prefix_path: prefixPath === NEW_PREFIX ? null : prefixPath,
      ...runnerFields(runner),
      content: { language: language || null, without_dlc: !withDlc },
    });
    onClose();
  }
</script>

<form class="store-install" onsubmit={handleSubmit}>
  <div class="facts">
    <span class="badge">{storeName(game.store)}</span>
    {#if download}
      <span class="badge">{m.storeInstall_download({ size: download })}</span>
    {/if}
    {#if disk}
      <span class="badge">{m.storeInstall_disk({ size: disk })}</span>
    {/if}
  </div>

  <label>
    {m.storeInstall_folderLabel()}
    <div class="row">
      <input type="text" bind:value={installDir} disabled={loading}>
      <button type="button" onclick={browse} disabled={loading}>{m.storeInstall_browse()}</button>
    </div>
    <span class="hint">{m.storeInstall_folderHint()}</span>
    {#if free !== null}
      <span class={["hint", { warn: tooSmall }]}>
        {tooSmall
          ? m.storeInstall_tooSmall({ free: formatBytes(free, getLocale()) ?? "", needed: disk ?? "" })
          : m.storeInstall_free({ free: formatBytes(free, getLocale()) ?? "" })}
      </span>
    {/if}
  </label>

  <div class="two">
    <label>
      {m.gameForm_prefixLabel()}
      <PrefixSelect bind:value={prefixPath} disabled={loading}>
        {#snippet first()}
          <option value={NEW_PREFIX}>{m.storeInstall_newPrefix()}</option>
        {/snippet}
      </PrefixSelect>
    </label>
    <label>
      {m.gameForm_runnerLabel()}
      <RunnerSelect withLatest bind:value={runner} disabled={loading} />
    </label>
  </div>

  {#if defaults && defaults.languages.length > 1}
    <label>
      {m.storeInstall_languageLabel()}
      <select bind:value={language}>
        {#each defaults.languages as code (code)}
          <option value={code}>{languageName(code, getLocale())}</option>
        {/each}
      </select>
    </label>
  {/if}
  {#if defaults && defaults.dlc.length > 0}
    <label class="check">
      <input type="checkbox" bind:checked={withDlc}>
      <span>
        {m.storeInstall_dlcLabel()}
        <span class="hint">{defaults.dlc.join(", ")}</span>
      </span>
    </label>
  {/if}

  <div class="note">
    <svg viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <circle cx="12" cy="12" r="9" stroke="currentColor" stroke-width="2" />
      <path d="M12 11v5M12 8h.01" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
    </svg>
    <p>
      <strong>{m.storeInstall_noteTitle()}</strong>
      {m.storeInstall_noteText()}
    </p>
  </div>

  {#if error}
    <p class="error">{backendError(error)}</p>
  {/if}

  <div class="actions">
    <button type="button" class="ghost" onclick={onClose}>{m.common_cancel()}</button>
    <button type="submit" class="primary" disabled={!canInstall}>
      {loading ? m.storeInstall_loading() : m.storeGame_install()}
    </button>
  </div>
</form>

<style>
  .store-install {
    display: flex;
    flex-direction: column;
    gap: 1.1em;
  }

  label:not(.check) {
    display: flex;
    flex-direction: column;
    gap: 0.3em;
    font-size: 0.9em;
  }

  .row {
    display: flex;
    gap: 0.5em;
  }

  .row input {
    flex: 1;
  }

  .row button {
    flex-shrink: 0;
  }

  .two {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.9em;
  }

  .hint {
    color: var(--text-muted);
    font-size: 0.85em;
  }

  .hint.warn {
    color: var(--warning);
  }

  .note {
    display: flex;
    gap: 0.75em;
    align-items: flex-start;
    padding: 0.75em 0.9em;
    border-radius: var(--radius);
    background: var(--surface-raised);
    border: 1px solid var(--border);
    font-size: 0.85em;
    color: var(--text-muted);
  }

  .note svg {
    width: 1.3em;
    height: 1.3em;
    flex-shrink: 0;
    color: var(--text-muted);
    margin-top: 0.1em;
  }

  .note strong {
    display: block;
    color: var(--text);
    margin-bottom: 0.15em;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.6em;
  }

  .error {
    color: var(--danger);
  }

  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
</style>
