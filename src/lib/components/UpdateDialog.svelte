<script lang="ts">
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import * as m from "#lib/paraglide/messages.js";
  import Modal from "#lib/components/Modal.svelte";
  import SettingToggle from "#lib/components/SettingToggle.svelte";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import { appVersion, openReleaseNotes } from "#lib/stores/system.ts";
  import { autoCheck, checkForUpdate, installUpdate, openUpdatePage, restartAfterUpdate, setAutoCheck, update, updateError } from "#lib/stores/updates.ts";

  let { open, onClose }: { open: boolean; onClose: () => void } = $props();

  const run = (action: () => Promise<void>) => () => action().catch((e) => ($updateError = e));
</script>

<Modal {open} title={m.updates_title()} {onClose}>
  <div class="body">
    <div class="state" aria-live="polite">
      {#if $update.kind === "available"}
        <strong>{m.updates_available({ version: $update.version })}</strong>
        {#if !$update.installable}
          <p>{m.updates_manual()}</p>
        {/if}
      {:else if $update.kind === "installing"}
        {const { version, percent } = $derived($update)}
        <strong>
          {percent === 100 ? m.updates_installing({ version }) : m.updates_downloading({ version, percent: percent ?? 0 })}
        </strong>
        <div class="progress" role="progressbar" aria-label={m.updates_title()} aria-valuenow={percent ?? undefined}>
          <div class="fill" style:width="{percent ?? 0}%"></div>
        </div>
      {:else if $update.kind === "ready"}
        <strong>{m.updates_ready({ version: $update.version })}</strong>
      {:else if $update.kind === "current"}
        <strong>{m.updates_upToDate()}</strong>
      {:else if $update.kind === "checking"}
        <strong>{m.updates_checking()}</strong>
      {/if}
      <p>
        {#if $update.kind === "installing" || $update.kind === "ready"}
          <!-- The new version's notes: the old one's would be mistaken for them. -->
          {const { version } = $derived($update)}
          <button type="button" class="link" onclick={run(() => openUpdatePage(version))}>{m.updates_notesOf({ version })}</button>
        {:else}
          {m.updates_installed({ version: $appVersion ?? "" })}
          <!-- An available update has its own button for what's new. -->
          {#if $update.kind !== "available"}
            <button type="button" class="link" onclick={run(openReleaseNotes)}>{m.updates_notes()}</button>
          {/if}
        {/if}
      </p>
      {#if $updateError}
        <p class="error" role="alert">{backendError($updateError)}</p>
      {/if}
    </div>

    <div class="actions">
      {#if $update.kind === "available"}
        {const { version, installable } = $derived($update)}
        <button type="button" class={{ primary: !installable }} onclick={run(() => openUpdatePage(version))}>
          <ExternalLink size="1.05em" aria-hidden="true" />
          {installable ? m.updates_newNotes() : m.updates_openPage()}
        </button>
        {#if installable}
          <button type="button" class="primary" onclick={run(installUpdate)}>{m.updates_install()}</button>
        {/if}
      {:else if $update.kind === "ready"}
        <button type="button" class="primary" onclick={run(restartAfterUpdate)}>{m.updates_restart()}</button>
      {:else if $update.kind !== "installing"}
        <button type="button" disabled={$update.kind === "checking"} onclick={run(checkForUpdate)}>{m.updates_check()}</button>
      {/if}
    </div>

    <SettingToggle label={m.updates_autoLabel()} description={m.updates_autoDescription()} checked={$autoCheck} onToggle={setAutoCheck} />
  </div>
</Modal>

<style>
  .body {
    display: flex;
    flex-direction: column;
    gap: 1.2rem;
  }

  .state {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
  }

  .state strong {
    color: var(--text-strong);
    font-size: 1.05rem;
    font-weight: 600;
  }

  p {
    color: var(--text-muted);
  }

  .link {
    display: inline;
    min-height: 0;
    padding: 0;
    border: none;
    background: transparent;
    color: var(--text-muted);
    font: inherit;
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .link:hover:not(:disabled) {
    background: transparent;
    color: var(--text-strong);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 0.6rem;
  }
</style>
