<!-- Only for what no Boundary caught; its message comes from hooks.client.ts. -->
<script lang="ts">
  import { page } from "$app/state";
  import ErrorNotice from "#lib/components/ErrorNotice.svelte";
</script>

<main><ErrorNotice message={page.error?.message ?? ""} /></main>

<style>
  main {
    display: grid;
    min-height: 100vh;
    place-items: center;
  }
</style>
