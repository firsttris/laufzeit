<!-- On a game's page: its runner and the switches used most, saved at once. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { get } from "svelte/store";
  import * as m from "#lib/paraglide/messages.js";
  import RunnerSelect from "#lib/components/RunnerSelect.svelte";
  import { inputOf, isOn, withToggle, type GlobalSettings, type QuickToggle } from "#lib/quickSettings.ts";
  import { runnerFields, runnerValue } from "#lib/runnerChoice.ts";
  import { attempt } from "#lib/stores/actionError.ts";
  import { games, updateGame } from "#lib/stores/games.ts";
  import { graphicsConfig, refreshGraphicsConfig } from "#lib/stores/graphics.ts";
  import { mangoHudConfig, refreshMangoHudConfig } from "#lib/stores/mangohud.ts";
  import { performanceConfig, refreshPerformanceConfig } from "#lib/stores/performance.ts";
  import { refreshRunners } from "#lib/stores/runners.ts";
  import type { Game, GameInput } from "#lib/types.ts";

  let { game, onMore }: { game: Game; onMore: () => void } = $props();

  onMount(() => attempt(() => Promise.all([refreshRunners(), refreshPerformanceConfig(), refreshGraphicsConfig(), refreshMangoHudConfig()])));

  let all = $derived<GlobalSettings | null>(
    $performanceConfig && $graphicsConfig && $mangoHudConfig ? { performance: $performanceConfig, graphics: $graphicsConfig, overlay: $mangoHudConfig } : null,
  );

  // One after the other, each from the game as the one before left it: every
  // save is of the whole game, so two at once would undo each other. The
  // controls stay enabled meanwhile, or they'd lose the focus.
  let last: Promise<void> = Promise.resolve();
  // What the controls show; new after a failed save too, so they go back.
  let failures = $state(0);
  let shown = $derived({ game, failures });
  function save(change: (game: Game) => GameInput) {
    // From the library, not `game`: this page may be closed by then.
    const { id } = game;
    last = last.then(() =>
      attempt(async () => {
        try {
          const now = get(games).find((other) => other.id === id);
          if (now) await updateGame(id, change(now));
        } catch (e) {
          failures++;
          throw e;
        }
      }),
    );
  }

  const TOGGLES: { id: QuickToggle; label: () => string }[] = [
    { id: "mangohud", label: m.quick_fps },
    { id: "gamemode", label: m.quick_gamemode },
    { id: "gamescope", label: m.quick_gamescope },
  ];
</script>

<section class="card-box">
  <h2>{m.quick_title()}</h2>
  <label class="runner">
    <span>{m.details_runner()}</span>
    <RunnerSelect withLatest bind:value={() => runnerValue(shown.game), (value) => save((now) => ({ ...inputOf(now), ...runnerFields(value, now) }))} />
  </label>
  {#if all}
    {#each TOGGLES as { id, label } (id)}
      <label class="toggle">
        <span>{label()}</span>
        <input type="checkbox" class="as-switch" bind:checked={() => isOn(shown.game, id, all), (on) => save((now) => withToggle(now, id, on, all))}>
      </label>
    {/each}
  {/if}
  <p class="hint">{m.quick_hint()}</p>
  <button type="button" class="small" onclick={onMore}>{m.quick_more()}</button>
</section>

<style>
  h2 {
    margin: 0 0 0.9rem;
    font-size: 1.02rem;
    font-weight: 600;
  }

  .runner {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    margin-bottom: 0.6rem;
    color: var(--text-muted);
    font-size: 0.87rem;
  }

  .toggle {
    display: flex;
    flex-direction: row;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    min-height: 2.3rem;
    color: var(--text);
    cursor: pointer;
  }

  .hint {
    margin: 0.4rem 0 0.8rem;
    color: var(--text-dim);
    font-size: 0.83rem;
  }
</style>
