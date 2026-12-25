<!-- Keeps an error while drawing what's inside from taking the whole window with it. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import ErrorNotice from "./ErrorNotice.svelte";

  let { children }: { children: Snippet } = $props();
</script>

<svelte:boundary>
  {@render children()}
  {#snippet failed(error)}
    <!-- What `handleError` in hooks.client.ts made of it. -->
    <ErrorNotice message={(error as App.Error).message} />
  {/snippet}
</svelte:boundary>
