<!--
  All Proton games to the newest version: by the version they have now, so
  that a few ticks are enough to leave some of many games alone.
-->
<script lang="ts">
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
  import { SvelteSet } from "svelte/reactivity";
  import * as m from "#lib/paraglide/messages.js";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import { latestPlan, type RunnerEntry } from "#lib/runnerView.ts";
  import { refreshGames } from "#lib/stores/games.ts";
  import { useLatestRunners } from "#lib/stores/runners.ts";
  import GameNames from "./GameNames.svelte";

  let { entries, onClose }: { entries: RunnerEntry[]; onClose: () => void } = $props();

  const keep = new SvelteSet<string>();
  let plan = $derived(latestPlan(entries, keep));
  // Only games that share a prefix can hold each other.
  let shared = $derived.by(() => {
    const prefixes = entries.flatMap((entry) => entry.games.map((game) => game.prefix_path));
    return new Set(prefixes).size < prefixes.length;
  });
  let busy = $state(false);
  let error = $state<unknown>(null);

  async function confirm(event: Event) {
    event.preventDefault();
    busy = true;
    error = null;
    try {
      await useLatestRunners([...keep]);
      await refreshGames();
      onClose();
    } catch (e) {
      error = e;
      busy = false;
    }
  }
</script>

<form onsubmit={confirm}>
  <p>{m.latestRunners_intro()}</p>
  <ul class="rows">
    {#each plan.groups as { runner, games } (runner.id)}
      <li>
        <label>
          <input type="checkbox" disabled={busy} bind:checked={() => !keep.has(runner.id), (on) => (on ? keep.delete(runner.id) : keep.add(runner.id))}>
          <span class="version">
            {runner.name}
            {#if runner.latest}
              <span class="badge">{m.latestRunners_newest()}</span>
            {/if}
          </span>
          <span class="count">{m.library_gameCount({ count: games.length })}</span>
        </label>
        <div class="games"><GameNames {games} /></div>
      </li>
    {/each}
  </ul>
  <p class="note">
    <TriangleAlert size="1rem" aria-hidden="true" />
    {m.latestRunners_warning()}
  </p>
  {#if shared}
    <p class="held" aria-live="polite">{plan.held > 0 ? m.latestRunners_fixedPrefix({ count: plan.held }) : ""}</p>
  {/if}
  {#if error}
    <p class="error">{backendError(error)}</p>
  {/if}
  <div class="actions">
    <button type="button" class="ghost" onclick={onClose}>{m.common_cancel()}</button>
    <button type="submit" class="primary" disabled={busy || plan.changing === 0}>{m.latestRunners_confirm({ count: plan.changing })}</button>
  </div>
</form>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  p {
    margin: 0;
    color: var(--text-muted);
    line-height: 1.5;
  }

  .rows {
    overflow-y: auto;
    max-height: 40vh;
  }

  .rows li {
    display: block;
    height: auto;
    padding: 0.7rem 0.9rem;
  }

  label {
    display: flex;
    flex-direction: row;
    align-items: center;
    gap: 0.7rem;
    color: var(--text);
    cursor: pointer;
  }

  .version {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 0.6rem;
    min-width: 0;
    font-weight: 500;
  }

  .count,
  .games {
    color: var(--text-muted);
    font-size: 0.87rem;
  }

  .games {
    margin: 0.25rem 0 0 1.85rem;
  }

  .note {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0.6rem;
    font-size: 0.87rem;
  }

  /* Its lines are there from the start: a tick mustn't move the buttons. */
  .held {
    min-height: 3em;
    font-size: 0.87rem;
  }

  .error {
    color: var(--danger);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.6em;
  }
</style>
