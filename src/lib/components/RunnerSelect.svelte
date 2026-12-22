<!-- The runner picker, as every form that runs something in a prefix has it. -->
<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { runners, runnersLoaded } from "#lib/stores/runners.ts";

  let {
    value = $bindable(),
    disabled = false,
    invalid = false,
  }: {
    value: string;
    disabled?: boolean;
    invalid?: boolean;
  } = $props();

  // A runner that was deleted: the game still names it, and saving other
  // changes mustn't look like it has none.
  let missing = $derived(value !== "" && $runnersLoaded && !$runners.some((runner) => runner.id === value));
</script>

<select bind:value {disabled} aria-invalid={invalid || missing}>
  <option value="" disabled selected>{m.gameForm_runnerChoose()}</option>
  {#if missing}
    <option {value}>{m.runnerSelect_missing({ name: value })}</option>
  {/if}
  {#each $runners as runner (runner.id)}
    <option value={runner.id}>{runner.name} ({runner.kind})</option>
  {/each}
</select>
