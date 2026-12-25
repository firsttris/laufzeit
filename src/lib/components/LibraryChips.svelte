<!--
  The library's collections as chips: all games, favorites, each of the
  user's categories, the games a test found to work, have issues or be
  broken, and the hidden games (those only once there are any). A new
  category is named right in the row; renaming and deleting happen in the
  dialog behind the gear.
-->
<script lang="ts">
  import CircleX from "@lucide/svelte/icons/circle-x";
  import CircleAlert from "@lucide/svelte/icons/circle-alert";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import EyeOff from "@lucide/svelte/icons/eye-off";
  import Star from "@lucide/svelte/icons/star";
  import Settings2 from "@lucide/svelte/icons/settings-2";
  import Plus from "@lucide/svelte/icons/plus";
  import * as m from "#lib/paraglide/messages.js";
  import type { Category, TestStatus } from "#lib/types.ts";
  import type { Collection } from "#lib/libraryView.ts";
  import { get } from "svelte/store";
  import { createCategory, libraryMeta } from "#lib/stores/libraryMeta.ts";
  import { TEST_STATUSES, testLabel } from "#lib/testStatus.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import CategoryManager from "./CategoryManager.svelte";

  let {
    collection = $bindable(),
    counts,
    categories,
  }: {
    collection: Collection;
    counts: Record<Collection, number>;
    categories: Category[];
  } = $props();

  const TEST_ICON: Record<TestStatus, typeof Star> = { works: CircleCheck, issues: CircleAlert, broken: CircleX };

  let adding = $state(false);
  let newName = $state("");
  let error = $state<unknown>(null);
  let managing = $state(false);

  async function add(event: SubmitEvent) {
    event.preventDefault();
    const name = newName.trim();
    if (!name) {
      adding = false;
      return;
    }
    try {
      await createCategory(name);
      const created = get(libraryMeta).categories.find((c) => c.name === name);
      newName = "";
      adding = false;
      error = null;
      if (created) collection = `category:${created.id}`;
    } catch (e) {
      error = e;
    }
  }

  function focus(node: HTMLInputElement) {
    node.focus();
  }
</script>

{#snippet chip(value: Collection, label: string, Icon?: typeof Star, iconClass = "")}
  <button type="button" class={["chip", { active: collection === value }]} aria-pressed={collection === value} onclick={() => (collection = value)}>
    {#if Icon}
      <span class="icon {iconClass}"><Icon size="0.95rem" aria-hidden="true" /></span>
    {/if}
    {label}
    <span class="count">{counts[value] ?? 0}</span>
  </button>
{/snippet}

<div class="chips" role="group" aria-label={m.gameList_chips_label()}>
  {@render chip("all", m.gameList_chips_all())}
  {@render chip("installed", m.gameList_chips_installed())}
  {@render chip("favorites", m.gameList_chips_favorites(), Star)}
  {#each categories as category (category.id)}
    {@render chip(`category:${category.id}`, category.name)}
  {/each}
  {#each TEST_STATUSES as status (status)}
    {#if (counts[`tested:${status}`] ?? 0) > 0 || collection === `tested:${status}`}
      {@render chip(`tested:${status}`, testLabel(status), TEST_ICON[status], `test ${status}`)}
    {/if}
  {/each}
  {#if (counts.hidden ?? 0) > 0 || collection === "hidden"}
    {@render chip("hidden", m.gameList_chips_hidden(), EyeOff)}
  {/if}

  {#if adding}
    <form class="new" onsubmit={add}>
      <input
        {@attach focus}
        bind:value={newName}
        placeholder={m.gameList_chips_newCategoryPlaceholder()}
        aria-label={m.gameList_chips_newCategoryPlaceholder()}
        onkeydown={(e) => {
          if (e.key === "Escape") {
            adding = false;
            newName = "";
            error = null;
          }
        }}
        onblur={() => {
          if (!newName.trim()) adding = false;
        }}
      >
      <button type="submit" class="primary">{m.categories_add()}</button>
    </form>
  {:else}
    <button type="button" class="chip add" onclick={() => (adding = true)}>
      <Plus size="0.95rem" aria-hidden="true" />
      {m.gameList_chips_newCategory()}
    </button>
  {/if}
  {#if categories.length > 0}
    <button type="button" class="chip manage" aria-label={m.gameList_chips_manage()} title={m.gameList_chips_manage()} onclick={() => (managing = true)}>
      <Settings2 size="1rem" aria-hidden="true" />
    </button>
  {/if}
</div>
{#if error}
  <p class="error">{backendError(error)}</p>
{/if}

<CategoryManager open={managing} {categories} onClose={() => (managing = false)} />

<style>
  .chip.add,
  .chip.manage {
    border-style: dashed;
    border-color: var(--border-strong);
    background: transparent;
  }

  .icon {
    display: inline-flex;
  }

  .icon.works {
    color: var(--success);
  }

  .icon.issues {
    color: var(--warning);
  }

  .icon.broken {
    color: var(--danger);
  }

  .chip.active .icon.test {
    color: inherit;
  }

  .new {
    display: flex;
    gap: 0.3em;
  }

  .new input {
    width: 13rem;
    min-height: 1.95rem;
    border-radius: 999px;
    font-size: 0.87rem;
  }

  .new button {
    min-height: 1.95rem;
    border-radius: 999px;
    font-size: 0.87rem;
  }

  .error {
    color: var(--danger);
    font-size: 0.85em;
    margin: -0.8em 0 1em;
  }

  .chips {
    margin-bottom: 1.6rem;
  }
</style>
