<script lang="ts">
  import Plus from "@lucide/svelte/icons/plus";
  import * as m from "#lib/paraglide/messages.js";
  import RunnerSelect from "#lib/components/RunnerSelect.svelte";
  import PrefixSelect from "#lib/components/PrefixSelect.svelte";
  import { onMount } from "svelte";
  import { guardUnsaved } from "#lib/unsaved.ts";
  import { loadAll } from "#lib/load.ts";
  import { open } from "@tauri-apps/plugin-dialog";
  import { refreshPrefixes, addPrefix, createPrefix } from "#lib/stores/prefixes.ts";
  import { newestRunner } from "#lib/runnerChoice.ts";
  import { refreshRunners, runners } from "#lib/stores/runners.ts";
  import { runInstaller } from "#lib/stores/games.ts";
  import { nameFromSetup, prettifyExeName } from "#lib/gameName.ts";
  import { showLog } from "#lib/logViewer.ts";
  import GameForm from "./GameForm.svelte";
  import type { DetectedShortcut, Game } from "#lib/types.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";

  let {
    exePath,
    onClose,
    onBusyChange,
  }: {
    exePath: string;
    // With the game, once it was added.
    onClose: (added?: Game) => void;
    // Told while the installer runs, so the surrounding modal stays open
    // until its result (the shortcuts it created) is in.
    onBusyChange?: (busy: boolean) => void;
  } = $props();

  let exeName = $derived(exePath.split(/[/\\]/).pop() ?? exePath);

  // "" is a prefix of the game's own, created when the setup starts.
  const NEW_PREFIX = "";
  let prefixPath = $state(NEW_PREFIX);
  let runnerId = $state("");
  // The newest runner until another is picked.
  $effect(() => {
    if (!runnerId) runnerId = newestRunner($runners)?.id ?? "";
  });
  let busy = $state(false);
  $effect(() => onBusyChange?.(busy));
  let creatingPrefix = $state(false);
  let error = $state<unknown>(null);

  // "setup": choose prefix/runner and run the installer.
  // "review": installer finished — pick a detected shortcut, or fall back
  //           to picking the exe by hand.
  // "add": hand the chosen exe off to GameForm to actually add the game.
  let phase = $state<"setup" | "review" | "add">("setup");
  // The setup ran, maybe for an hour; what it installed isn't in the library yet.
  guardUnsaved(() => phase !== "setup", m.installDialog_notAdded);
  let candidates = $state<DetectedShortcut[]>([]);
  let chosenExePath = $state("");
  let chosenName = $state("");
  let logPath = $state("");

  onMount(() => {
    loadAll(refreshPrefixes(), refreshRunners()).catch((e) => (error = e));
  });

  async function createNewPrefix() {
    creatingPrefix = true;
    error = null;
    try {
      const selected = await open({ directory: true });
      if (typeof selected !== "string") return;
      prefixPath = await addPrefix(selected);
    } catch (e) {
      error = e;
    } finally {
      creatingPrefix = false;
    }
  }

  function selectCandidate(candidate: DetectedShortcut) {
    chosenExePath = candidate.exe_path;
    chosenName = prettifyExeName(candidate.name);
  }

  async function handleStart(event: Event) {
    event.preventDefault();
    if (!runnerId) return;
    busy = true;
    error = null;
    try {
      // Kept, so another try after a failed one uses the same.
      if (prefixPath === NEW_PREFIX) prefixPath = await createPrefix(nameFromSetup(exePath));
      const result = await runInstaller(prefixPath, runnerId, exePath);
      candidates = result.shortcuts;
      logPath = result.log_path;
      if (candidates.length === 1) {
        // Only one plausible shortcut — skip straight to confirming it
        // instead of making the user pick from a list of one.
        selectCandidate(candidates[0]);
        phase = "add";
      } else {
        phase = "review";
      }
    } catch (e) {
      error = e;
    } finally {
      busy = false;
    }
  }

  async function pickExeManually() {
    error = null;
    try {
      const selected = await open({
        filters: [{ name: m.gameForm_exeFilterName(), extensions: ["exe"] }],
      });
      if (typeof selected !== "string") return;
      chosenExePath = selected;
      chosenName = prettifyExeName(selected.split(/[/\\]/).pop() ?? "");
      phase = "add";
    } catch (e) {
      error = e;
    }
  }
</script>

<div class="install-dialog">
  {#if phase === "setup"}
    <p class="hint">
      <strong>{exeName}</strong>
      {m.installDialog_introRest()}
    </p>

    <form onsubmit={handleStart}>
      <label>
        {m.gameForm_prefixLabel()}
        <PrefixSelect bind:value={prefixPath} disabled={creatingPrefix || busy}>
          {#snippet first()}
            <option value={NEW_PREFIX}>{m.storeInstall_newPrefix()}</option>
          {/snippet}
          {#snippet beside()}
            <button
              type="button"
              class="icon-btn"
              title={m.installDialog_newPrefixTitle()}
              aria-label={m.installDialog_newPrefixTitle()}
              disabled={creatingPrefix || busy}
              onclick={createNewPrefix}
            >
              <Plus size="1.1rem" aria-hidden="true" />
            </button>
          {/snippet}
        </PrefixSelect>
      </label>

      <label>
        {m.gameForm_runnerLabel()}
        <RunnerSelect bind:value={runnerId} disabled={busy} />
      </label>

      <button type="submit" class="primary" disabled={busy || !runnerId}>
        {busy ? m.installDialog_runBusy() : m.installDialog_runStart()}
      </button>
    </form>

    {#if busy}
      <p class="hint">{m.installDialog_closeHint()}</p>
    {/if}
  {:else if phase === "review"}
    {#if candidates.length > 0}
      <p class="hint">{m.installDialog_candidatesHint()}</p>
      <div class="candidates">
        {#each candidates as candidate (candidate.exe_path)}
          <label class="candidate">
            <input type="radio" name="candidate" checked={chosenExePath === candidate.exe_path} onchange={() => selectCandidate(candidate)}>
            <span class="candidate-name">{candidate.name}</span>
            <span class="candidate-path">{candidate.exe_path}</span>
          </label>
        {/each}
      </div>
      <div class="row">
        <button type="button" class="primary" disabled={!chosenExePath} onclick={() => (phase = "add")}>
          {m.installDialog_continueButton()}
        </button>
        <button type="button" onclick={pickExeManually}>{m.installDialog_pickOtherFile()}</button>
      </div>
    {:else}
      <p class="hint">{m.installDialog_noCandidatesHint()}</p>
      <div class="row">
        <button type="button" class="primary" onclick={pickExeManually}>{m.installDialog_pickFile()}</button>
        {#if logPath}
          <button type="button" onclick={() => showLog(logPath)}>{m.installDialog_showSetupLog()}</button>
        {/if}
      </div>
    {/if}
  {:else if phase === "add"}
    <p class="hint">{m.installDialog_addToLibraryHint()}</p>
    <GameForm initialName={chosenName} initialExePath={chosenExePath} initialPrefixPath={prefixPath} initialRunnerId={runnerId} onSuccess={onClose} />
  {/if}

  {#if error}
    <p class="error">{backendError(error)}</p>
  {/if}
</div>

<style>
  .install-dialog {
    display: flex;
    flex-direction: column;
    gap: 1em;
  }

  .hint {
    color: var(--text-muted);
    font-size: 0.9em;
  }

  .hint strong {
    color: var(--text);
    word-break: break-all;
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 1em;
  }

  label {
    display: flex;
    flex-direction: column;
    gap: 0.3em;
    font-size: 0.9em;
  }

  .row {
    display: flex;
    gap: 0.5em;
  }

  .candidates {
    display: flex;
    flex-direction: column;
    gap: 0.5em;
  }

  .candidate {
    display: flex;
    flex-direction: row;
    align-items: center;
    gap: 0.6rem;
    padding: 0.6rem 0.8rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-item);
    background: var(--surface-raised);
    font-size: 0.9em;
    cursor: pointer;
  }

  .candidate-name {
    color: var(--text);
    font-weight: 600;
  }

  .candidate-path {
    color: var(--text-muted);
    font-size: 0.85em;
    word-break: break-all;
  }

  .error {
    color: var(--danger);
  }
</style>
