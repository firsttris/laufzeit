<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import { githubConfig, refreshGitHubConfig, saveGitHubConfig } from "#lib/stores/github.ts";
  import type { GitHubConfig } from "#lib/types.ts";
  import { guardUnsaved } from "#lib/unsaved.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";

  let { open = false }: { open?: boolean } = $props();

  const FALLBACK: GitHubConfig = { token: "" };

  let config = $state<GitHubConfig>({ ...FALLBACK });
  let initialized = $state(false);
  let saving = $state(false);
  let error = $state<unknown>(null);
  let saved = $state(false);

  onMount(() => {
    refreshGitHubConfig().catch((e) => (error = e));
  });

  $effect(() => {
    if (!initialized && $githubConfig) {
      config = { ...$githubConfig, token: $githubConfig.token ?? "" };
      initialized = true;
    }
  });

  guardUnsaved(() => initialized && (config.token?.trim() ?? "") !== ($githubConfig?.token ?? ""));

  async function handleSave() {
    saving = true;
    error = null;
    saved = false;
    try {
      await saveGitHubConfig({ token: config.token?.trim() || null });
      saved = true;
    } catch (e) {
      error = e;
    } finally {
      saving = false;
    }
  }
</script>

<details class="github-token" {open}>
  <summary>{m.githubSettings_summary()}</summary>
  <p class="hint">{m.githubSettings_hint()}</p>

  <div class="row">
    <input type="password" placeholder={m.githubSettings_tokenPlaceholder()} bind:value={config.token} oninput={() => (saved = false)}>
    <button type="button" disabled={saving} onclick={handleSave}>
      {saving ? m.githubSettings_saving() : m.common_save()}
    </button>
  </div>

  {#if error}
    <p class="error">{backendError(error)}</p>
  {:else if saved}
    <p class="saved-hint">{m.common_saved()}</p>
  {/if}
</details>

<style>
  .github-token {
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    padding: 0.95rem 1.15rem;
  }

  summary {
    cursor: pointer;
    color: var(--text-strong);
    font-weight: 550;
  }

  .hint {
    color: var(--text-muted);
    font-size: 0.87rem;
    max-width: 65ch;
    margin: 0.7rem 0;
  }

  .row {
    display: flex;
    gap: 0.5em;
  }

  .error {
    color: var(--danger);
    font-size: 0.85em;
    margin: 0.5em 0 0;
  }

  .saved-hint {
    color: var(--text-muted);
    font-size: 0.85em;
    margin: 0.5em 0 0;
  }
</style>
