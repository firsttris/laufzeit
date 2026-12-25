<!-- A dialog's tabs: the arrow keys move between them, Tab goes on to the
open one's panel (`<id>-panel`, labelled by `<id>-<tab>`). -->
<script lang="ts" generics="T extends string">
  import * as m from "#lib/paraglide/messages.js";
  import { tabForKey } from "#lib/tabKeys.ts";

  interface Tab {
    id: T;
    label: string;
    /** How many of its settings differ from those for all games. */
    count: number;
  }

  let { id, label, tabs, active, onSelect }: { id: string; label: string; tabs: Tab[]; active: T; onSelect: (tab: T) => void } = $props();

  let list: HTMLElement;

  function handleKeydown(event: KeyboardEvent, index: number) {
    const next = tabForKey(event.key, index, tabs.length);
    if (next === null || event.ctrlKey || event.metaKey || event.altKey) return;
    event.preventDefault();
    onSelect(tabs[next]!.id);
    (list.children[next] as HTMLElement).focus();
  }
</script>

<div bind:this={list} class="tabs" role="tablist" aria-label={label}>
  {#each tabs as tab, index (tab.id)}
    <button
      type="button"
      role="tab"
      id="{id}-{tab.id}"
      aria-selected={active === tab.id}
      aria-controls={active === tab.id ? `${id}-panel` : undefined}
      tabindex={active === tab.id ? 0 : -1}
      class={{ active: active === tab.id }}
      onclick={() => onSelect(tab.id)}
      onkeydown={(event) => handleKeydown(event, index)}
    >
      {tab.label}
      {#if tab.count > 0}
        <span class="count" title={m.gameForm_tabCount({ count: tab.count })}>{tab.count}</span>
      {/if}
    </button>
  {/each}
</div>

<style>
  /* They stick to the top of the dialog's scrolling body, so switching never
     needs a scroll. The negative offsets cancel the body's padding. */
  .tabs {
    position: sticky;
    top: -1.2em;
    z-index: 2;
    margin-top: -1.2em;
    padding: 1.2em 0 0.7em;
    background: var(--surface);
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    border-bottom: 1px solid var(--border);
  }

  .tabs button {
    background: none;
    border-color: transparent;
    color: var(--text-muted);
    min-height: 2.1rem;
    padding: 0 0.8rem;
  }

  .tabs button:hover {
    background: var(--hover);
    color: var(--text-strong);
  }

  .tabs button.active {
    background: var(--active);
    color: var(--text-strong);
  }

  .count {
    min-width: 1.25rem;
    padding: 0 0.35rem;
    border-radius: 999px;
    background: var(--accent);
    color: var(--on-accent);
    font-size: 0.75rem;
    font-weight: 650;
    line-height: 1.25rem;
    text-align: center;
  }
</style>
