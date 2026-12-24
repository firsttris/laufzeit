<!-- The runner picker, as every form that runs something in a prefix has it. -->
<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { isLatestValue, isUndecidedValue, latestValue, runnerIdOf } from "#lib/runnerChoice.ts";
  import FirstRunner from "#lib/components/FirstRunner.svelte";
  import { runners, runnersLoaded } from "#lib/stores/runners.ts";

  let {
    value = $bindable(),
    withLatest = false,
    disabled = false,
    invalid = false,
  }: {
    /** A runner's id; for a game (`withLatest`) see `runnerChoice.ts`. */
    value: string;
    withLatest?: boolean;
    disabled?: boolean;
    invalid?: boolean;
  } = $props();

  // For runners named by their version alone.
  const KIND_NAMES = { proton: "Proton", wine: "Wine" };

  let current = $derived($runners.find((runner) => runner.id === runnerIdOf(value)));
  // A runner that was deleted: the game still names it, and saving other
  // changes mustn't look like it has none.
  let missing = $derived(value !== "" && $runnersLoaded && !current);
  // The option for the newest is one per family, also while the game is
  // still on an older one (its prefix is in use).
  let shown = $derived.by(() => {
    if (!isLatestValue(value) || !current) return value;
    const { family } = current;
    const newest = $runners.find((runner) => runner.latest && runner.family === family);
    return newest ? latestValue(newest.id) : value;
  });
</script>

{#snippet versions()}
  {#each $runners as runner (runner.id)}
    <option value={runner.id}>{runner.name} ({runner.kind})</option>
  {/each}
{/snippet}

<select bind:value={() => shown, (picked) => (value = picked)} {disabled} aria-invalid={invalid || missing}>
  <option value="" disabled selected>{m.gameForm_runnerChoose()}</option>
  {#if missing}
    <option {value}>{m.runnerSelect_missing({ name: runnerIdOf(value) })}</option>
  {/if}
  {#if isUndecidedValue(value) && !missing}
    <option {value}>{m.runnerSelect_undecided({ name: runnerIdOf(value) })}</option>
  {/if}
  {#if withLatest}
    <optgroup label={m.runnerSelect_latestGroup()}>
      {#each $runners.filter((r) => r.latest) as runner (runner.id)}
        <option value={latestValue(runner.id)}>{m.runnerSelect_latest({ family: runner.family || KIND_NAMES[runner.kind], name: runner.name })}</option>
      {/each}
    </optgroup>
    <optgroup label={m.runnerSelect_fixedGroup()}>{@render versions()}</optgroup>
  {:else}
    {@render versions()}
  {/if}
</select>
{#if $runnersLoaded && $runners.length === 0}
  <FirstRunner />
{/if}
