<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import type { Game } from "#lib/types.ts";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import Modal from "./Modal.svelte";
  import NotesEditor from "./NotesEditor.svelte";
  import NotesText from "./NotesText.svelte";

  let {
    game,
    startEditing = false,
    onClose,
  }: {
    // The game whose notes are shown; null while the dialog is closed.
    game: Game | null;
    // Opens for writing rather than reading.
    startEditing?: boolean;
    onClose: () => void;
  } = $props();

  // Anew each time it opens.
  let editing = $derived(game !== null && startEditing);
  let changed = $state(false);
  let discarding = $state(false);

  function finish() {
    changed = false;
    discarding = false;
    editing = false;
    onClose();
  }

  function close() {
    if (editing && changed) discarding = true;
    else finish();
  }
</script>

<Modal open={game !== null} title={game ? m.notesDialog_title({ name: game.name }) : ""} wide onClose={close}>
  {#if game && editing}
    <NotesEditor {game} bind:changed onCancel={close} onSaved={finish} />
  {:else if game}
    <div class="read">
      <NotesText notes={game.notes} />
    </div>
    <div class="actions">
      <button type="button" class="ghost" onclick={close}>{m.common_close()}</button>
      <button type="button" class="primary" onclick={() => (editing = true)}>
        {m.notesDialog_edit()}
      </button>
    </div>
  {/if}
</Modal>

<ConfirmDialog
  open={discarding}
  title={m.unsaved_title()}
  message={m.unsaved_message()}
  confirmLabel={m.unsaved_discard()}
  onConfirm={finish}
  onCancel={() => (discarding = false)}
/>

<style>
  .read {
    max-height: 60vh;
    overflow-y: auto;
    margin-bottom: 1.2em;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.6em;
  }
</style>
