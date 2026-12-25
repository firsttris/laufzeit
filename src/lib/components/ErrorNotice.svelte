<!-- In place of a page or a dialog's content that couldn't be drawn: what
went wrong, to report it, and a way to go on. -->
<script lang="ts">
  import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
  import * as m from "#lib/paraglide/messages.js";

  let { message }: { message: string } = $props();
</script>

<div class="empty-state" role="alert">
  <span class="empty-icon"><TriangleAlert size="1.5rem" aria-hidden="true" /></span>
  <h3>{m.renderError_title()}</h3>
  <p>{m.renderError_hint()}</p>
  <code>{message}</code>
  <button type="button" class="primary" onclick={() => location.reload()}>{m.renderError_reload()}</button>
</div>

<style>
  code {
    max-width: 60ch;
    margin-bottom: 1.2rem;
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
