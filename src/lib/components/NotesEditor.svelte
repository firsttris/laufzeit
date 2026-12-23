<!-- Writing a game's notes, with what they'll look like beside it. -->
<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { get } from "svelte/store";
  import Bold from "@lucide/svelte/icons/bold";
  import Code from "@lucide/svelte/icons/code";
  import Heading from "@lucide/svelte/icons/heading";
  import List from "@lucide/svelte/icons/list";
  import ListChecks from "@lucide/svelte/icons/list-checks";
  import * as m from "#lib/paraglide/messages.js";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import { formatNotes, type NotesFormat } from "#lib/notes.ts";
  import { inputOf } from "#lib/quickSettings.ts";
  import { games, updateGame } from "#lib/stores/games.ts";
  import type { Game } from "#lib/types.ts";
  import NotesText from "./NotesText.svelte";

  let {
    game,
    changed = $bindable(false),
    onCancel,
    onSaved,
  }: {
    game: Game;
    // Whether there's something to lose.
    changed?: boolean;
    onCancel: () => void;
    onSaved: () => void;
  } = $props();

  const saved = untrack(() => game.notes);
  let notes = $state(saved);
  let saving = $state(false);
  let error = $state<unknown>(null);
  let field: HTMLTextAreaElement;

  $effect(() => {
    changed = notes.trim() !== saved.trim();
  });

  onMount(async () => {
    // After the dialog took the focus for itself.
    await tick();
    field.focus();
  });

  const FORMATS = [
    { id: "heading", icon: Heading, label: m.notesEditor_heading },
    { id: "bold", icon: Bold, label: m.notesEditor_bold },
    { id: "list", icon: List, label: m.notesEditor_list },
    { id: "check", icon: ListChecks, label: m.notesEditor_check },
    { id: "code", icon: Code, label: m.notesEditor_code },
  ] as const;

  function format(id: NotesFormat) {
    const { from, to, text, select } = formatNotes(notes, field.selectionStart, field.selectionEnd, id);
    field.focus();
    field.setSelectionRange(from, to);
    // As if typed, so Ctrl+Z takes it back.
    document.execCommand("insertText", false, text);
    field.setSelectionRange(...select);
  }

  function handleKeydown(event: KeyboardEvent) {
    if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
    const key = event.key.toLowerCase();
    if (key !== "b" && key !== "s" && key !== "enter") return;
    event.preventDefault();
    if (key === "b") format("bold");
    else save();
  }

  async function save() {
    if (saving) return;
    saving = true;
    error = null;
    try {
      // The rest as it is by now, not as it was when this opened.
      const now = get(games).find(({ id }) => id === game.id) ?? game;
      await updateGame(game.id, { ...inputOf(now), notes: notes.trim() });
      onSaved();
    } catch (e) {
      error = e;
    } finally {
      saving = false;
    }
  }
</script>

<div class="tools" role="group" aria-label={m.notesEditor_format()}>
  {#each FORMATS as { id, icon: Icon, label } (id)}
    <button type="button" class="icon-btn ghost-icon" title={label()} aria-label={label()} onclick={() => format(id)}>
      <Icon size="1.05rem" aria-hidden="true" />
    </button>
  {/each}
</div>
<div class="sides">
  <textarea
    bind:this={field}
    aria-label={m.details_notes()}
    placeholder={m.gameForm_notesPlaceholder()}
    bind:value={notes}
    onkeydown={handleKeydown}
  ></textarea>
  <div class="preview" role="region" aria-label={m.notesEditor_preview()}>
    {#if notes.trim()}
      <NotesText {notes} />
    {:else}
      <p class="empty">{m.notesEditor_preview()}</p>
    {/if}
  </div>
</div>
<p class="hint">{m.notesEditor_hint()}</p>
{#if error}
  <p class="error" role="alert">{backendError(error)}</p>
{/if}
<div class="actions">
  <button type="button" class="ghost" onclick={onCancel}>{m.common_cancel()}</button>
  <button type="button" class="primary" disabled={saving} onclick={save}>{m.common_save()}</button>
</div>

<style>
  .tools {
    display: flex;
    gap: 0.2rem;
    margin-bottom: 0.5rem;
  }

  .sides {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 1rem;
    height: min(26rem, 52vh);
  }

  textarea {
    height: 100%;
    resize: none;
  }

  .preview {
    overflow-y: auto;
    padding: 0.6em 0.9em;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    font-size: 0.93rem;
  }

  .empty,
  .hint {
    color: var(--text-dim);
  }

  .hint {
    margin: 0.7rem 0 1rem;
    font-size: 0.83rem;
  }

  .error {
    margin-bottom: 1rem;
    color: var(--danger);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.6rem;
  }

  @media (max-width: 760px) {
    .sides {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: repeat(2, minmax(0, 1fr));
    }
  }
</style>
