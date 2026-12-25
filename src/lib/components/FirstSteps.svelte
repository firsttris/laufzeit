<!-- The ways to the first game, for an empty library. -->
<script lang="ts">
  import { onMount } from "svelte";
  import Disc3 from "@lucide/svelte/icons/disc-3";
  import FolderInput from "@lucide/svelte/icons/folder-input";
  import Plus from "@lucide/svelte/icons/plus";
  import Store from "@lucide/svelte/icons/store";
  import * as m from "#lib/paraglide/messages.js";
  import { listImportableGames } from "#lib/stores/gameImport.ts";

  let { onAddNew, onRunSetup, onConnectStore, onImport }: { onAddNew: () => void; onRunSetup: () => void; onConnectStore: () => void; onImport: () => void } =
    $props();

  // How many games Heroic and Lutris have; only offered when there are some.
  let elsewhere = $state(0);

  onMount(() => {
    listImportableGames()
      .then((games) => (elsewhere = games.length))
      .catch(() => {});
  });

  const steps = $derived([
    ...(elsewhere > 0 ? [{ icon: FolderInput, title: m.import_title(), text: m.firstSteps_importText({ count: elsewhere }), action: onImport }] : []),
    { icon: Plus, title: m.firstSteps_addTitle(), text: m.firstSteps_addText(), action: onAddNew },
    { icon: Disc3, title: m.library_runSetup(), text: m.firstSteps_setupText(), action: onRunSetup },
    { icon: Store, title: m.firstSteps_storeTitle(), text: m.firstSteps_storeText(), action: onConnectStore },
  ]);
</script>

<div class={["steps", { pairs: steps.length === 4 }]}>
  {#each steps as step (step.title)}
    <button type="button" onclick={step.action}>
      <step.icon size="1.4rem" aria-hidden="true" />
      <strong>{step.title}</strong>
      <span>{step.text}</span>
    </button>
  {/each}
</div>

<style>
  .steps {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(13rem, 1fr));
    gap: 0.9rem;
    width: 100%;
    max-width: 52rem;
    margin-top: 1rem;
  }

  .pairs {
    grid-template-columns: repeat(auto-fit, minmax(max(13rem, 40%), 1fr));
    max-width: 40rem;
  }

  button {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    justify-content: flex-start;
    gap: 0.45rem;
    height: auto;
    padding: 1.1rem;
    text-align: left;
    white-space: normal;
  }

  strong {
    color: var(--text-strong);
  }

  span {
    color: var(--text-muted);
    font-size: 0.87rem;
    font-weight: 400;
  }
</style>
