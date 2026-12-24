<!-- Beside a failed start whose cause has a known way out: does it, and
starts the game again. -->
<script lang="ts">
  import { onMount } from "svelte";
  import * as m from "#lib/paraglide/messages.js";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import { launchFix, withOpenGl } from "#lib/launchFix.ts";
  import { launchGame, updateGame } from "#lib/stores/games.ts";
  import { refreshRunners, runners } from "#lib/stores/runners.ts";
  import { installWinetricksVerbs } from "#lib/stores/winetricks.ts";
  import type { Game } from "#lib/types.ts";

  let { game, error }: { game: Game; error: unknown } = $props();

  let busy = $state(false);
  let failed = $state<unknown>(null);
  const fix = $derived(launchFix(error, game, $runners));

  onMount(() => {
    if ($runners.length === 0) refreshRunners().catch(() => {});
  });

  async function apply() {
    if (!fix) return;
    busy = true;
    failed = null;
    try {
      if (fix.kind === "packages") await installWinetricksVerbs(game.prefix_path, game.runner_id, fix.packages);
      else await updateGame(game.id, withOpenGl(game));
      await launchGame(game.id);
    } catch (e) {
      failed = e;
    } finally {
      busy = false;
    }
  }
</script>

{#if busy}
  <span role="status">{fix?.kind === "packages" ? m.launchFix_installing() : m.gameCard_initializing()}</span>
{:else if fix}
  <button type="button" class="small" onclick={apply}>{fix.kind === "packages" ? m.launchFix_install() : m.launchFix_opengl()}</button>
{/if}
{#if failed}
  <span role="alert">{m.launchFix_failed({ error: backendError(failed) })}</span>
{/if}
