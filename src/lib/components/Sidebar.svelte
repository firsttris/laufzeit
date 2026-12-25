<!-- The sidebar: the pages, the settings' pages while one of them is open,
the language and the version. -->
<script lang="ts">
  import CircleArrowUp from "@lucide/svelte/icons/circle-arrow-up";
  import Settings from "@lucide/svelte/icons/settings";
  import Tv from "@lucide/svelte/icons/tv";
  import * as m from "#lib/paraglide/messages.js";
  import { getLocale, setLocale, type Locale } from "#lib/i18n/index.svelte.ts";
  import { isSettingsView, PAGES, SETTINGS, type NavItem, type View } from "#lib/navigation.ts";
  import { storeInstallErrors, storeInstalls } from "#lib/stores/gameStores.ts";
  import { appVersion } from "#lib/stores/system.ts";
  import { update } from "#lib/stores/updates.ts";

  let {
    view,
    lastSettings,
    hidden,
    onShow,
    onBigPicture,
    onUpdates,
  }: {
    view: View;
    // Where "Settings" leads.
    lastSettings: View;
    hidden: boolean;
    onShow: (view: View) => void;
    onBigPicture: () => void;
    onUpdates: () => void;
  } = $props();

  const inSettings = $derived(isSettingsView(view));
  const downloadCount = $derived(new Set([...Object.keys($storeInstalls), ...Object.keys($storeInstallErrors)]).size);
</script>

{#snippet entry(item: NavItem)}
  <button
    type="button"
    class={["nav-item", { active: view === item.view }]}
    aria-current={view === item.view ? "page" : undefined}
    onclick={() => onShow(item.view)}
  >
    <item.icon size="1.15rem" aria-hidden="true" />
    {item.label()}
    {#if item.view === "downloads" && downloadCount > 0}
      <span class={["nav-badge", { failed: Object.keys($storeInstalls).length === 0 }]}>{downloadCount}</span>
    {/if}
  </button>
{/snippet}

<nav class="sidebar" {hidden}>
  <div class="brand"><img src="/favicon.png" alt="">Laufzeit</div>
  {#each PAGES as item (item.view)}
    {@render entry(item)}
  {/each}
  <button type="button" class="nav-item" aria-expanded={inSettings} onclick={() => !inSettings && onShow(lastSettings)}>
    <Settings size="1.15rem" aria-hidden="true" />
    {m.nav_settings()}
  </button>
  {#if inSettings}
    <div class="settings">
      {#each SETTINGS as group (group.items[0]?.view)}
        <div class="nav-group" title={group.title?.()}>{group.label()}</div>
        {#each group.items as item (item.view)}
          {@render entry(item)}
        {/each}
      {/each}
    </div>
  {/if}
  <div class="nav-spacer"></div>
  <button type="button" class="nav-item" title={m.nav_bigPictureTitle()} onclick={onBigPicture}>
    <Tv size="1.15rem" aria-hidden="true" />
    {m.nav_bigPicture()}
  </button>
  <div class="lang-switch segmented" role="group" aria-label={m.nav_languageSwitcher()}>
    {#each ["de", "en"] as const as lng (lng)}
      <button type="button" class={{ active: getLocale() === lng }} aria-pressed={getLocale() === lng} onclick={() => setLocale(lng as Locale)}>
        {lng.toUpperCase()}
      </button>
    {/each}
  </div>
  {#if $appVersion}
    {#if $update.kind === "available" || $update.kind === "ready"}
      <button type="button" class="update" onclick={onUpdates}>
        <CircleArrowUp size="1.1rem" aria-hidden="true" />
        {$update.kind === "ready" ? m.updates_restart() : m.nav_updateAvailable({ version: $update.version })}
      </button>
    {/if}
    <button type="button" class="version" title={m.updates_versionTitle()} onclick={onUpdates}>v{$appVersion}</button>
  {/if}
</nav>

<style>
  .sidebar {
    width: 236px;
    flex-shrink: 0;
    background: var(--sidebar);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    padding: 1.1rem 0.8rem 0.9rem;
    gap: 2px;
    overflow-y: auto;
  }

  .sidebar[hidden] {
    display: none;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    padding: 0.2rem 0.6rem 1.2rem;
    color: var(--text-strong);
    font-weight: 650;
    font-size: 1.2rem;
    letter-spacing: -0.02em;
  }

  .nav-item {
    justify-content: flex-start;
    gap: 0.8rem;
    min-height: 2.35rem;
    flex-shrink: 0;
    padding: 0 0.7rem;
    background: transparent;
    border-color: transparent;
    color: var(--text-muted);
  }

  .nav-item:hover {
    background: var(--hover);
    border-color: transparent;
    color: var(--text-strong);
  }

  .nav-group {
    margin-top: 0.5rem;
    padding: 0.3rem 0.7rem;
    font-size: 0.78rem;
    font-weight: 500;
    color: var(--text-dim);
  }

  .nav-badge {
    margin-left: auto;
    min-width: 1.35rem;
    padding: 0 0.4rem;
    border-radius: 999px;
    background: var(--brand);
    color: var(--on-brand);
    font-size: 0.75rem;
    font-weight: 650;
    line-height: 1.35rem;
    text-align: center;
  }

  .nav-badge.failed {
    background: var(--danger-fill);
    color: #fff;
  }

  .nav-item.active {
    background: var(--active);
    color: var(--text-strong);
  }

  .nav-spacer {
    flex: 1;
  }

  .lang-switch {
    align-self: stretch;
    margin: 0.8rem 0.2rem 0.3rem;
  }

  .update {
    justify-content: flex-start;
    gap: 0.6rem;
    margin: 0.4rem 0.2rem 0.5rem;
    padding: 0 0.7rem;
  }

  .update :global(svg) {
    color: var(--brand);
  }

  .version {
    align-self: flex-start;
    min-height: 0;
    margin: 0 0.6rem;
    padding: 0.1rem 0;
    background: transparent;
    border: none;
    color: var(--text-dim);
    font-size: 0.78rem;
    font-weight: 400;
  }

  .version:hover {
    background: transparent;
    text-decoration: underline;
  }

  .brand img {
    width: 2rem;
    height: 2rem;
  }

  .lang-switch button {
    flex: 1;
  }

  /* One level in, along a line from the entry's icon. */
  .settings {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-left: 1.25rem;
    padding-left: 0.4rem;
    border-left: 1px solid var(--border);
  }
</style>
