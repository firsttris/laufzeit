<!-- Beside a failed start whose cause has a known way out: does it, and
starts the game again. -->
<script lang="ts">
  import { onMount } from "svelte";
  import * as m from "#lib/paraglide/messages.js";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import { launchFix } from "#lib/launchFix.ts";
  import { applyLaunchFix, launchFixes } from "#lib/stores/launchFixes.ts";
  import { refreshRunners, runners } from "#lib/stores/runners.ts";
  import type { Game } from "#lib/types.ts";

  let { game, error }: { game: Game; error: unknown } = $props();

  const attempted = $derived($launchFixes[game.id]);
  const fix = $derived(launchFix(error, game, $runners));

  onMount(() => {
    if ($runners.length === 0) refreshRunners().catch(() => {});
  });
</script>

{#if attempted?.busy}
  <span role="status">{attempted.busy === "packages" ? m.launchFix_installing() : m.gameCard_initializing()}</span>
{:else if fix}
  <button type="button" class="small" onclick={() => applyLaunchFix(game, fix, error)}>
    {fix.kind === "packages" ? m.launchFix_install() : m.launchFix_opengl()}
  </button>
{/if}
{#if attempted?.failed && attempted.error === error}
  <span role="alert">{m.launchFix_failed({ error: backendError(attempted.failed) })}</span>
{/if}
