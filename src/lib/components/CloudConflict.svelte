<!-- The two ways out when a game's saves changed both here and at its store. -->
<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { cloudStates, syncCloudSaves } from "#lib/stores/cloudSaves.ts";
  import type { Game } from "#lib/types.ts";

  let { game, store }: { game: Game; store: string } = $props();

  const busy = $derived($cloudStates[game.id]?.busy ?? false);
</script>

<div class="keep">
  <button type="button" class="small" disabled={busy} onclick={() => syncCloudSaves(game.id, "local")}>{m.cloudSaves_keepLocal()}</button>
  <button type="button" class="small" disabled={busy} onclick={() => syncCloudSaves(game.id, "cloud")}>{m.cloudSaves_keepCloud({ store })}</button>
</div>

<style>
  .keep {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }
</style>
