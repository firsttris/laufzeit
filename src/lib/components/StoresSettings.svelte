<!--
  Connecting store accounts. A connected store's games show up in the
  library, where they're installed like any other download.
-->
<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import { onMount } from "svelte";
  import {
    storeAccounts,
    refreshStoreAccounts,
    openStoreLogin,
    loginStoreInApp,
    connectStore,
    disconnectStore,
    syncStoreLibrary,
    storeName,
  } from "#lib/stores/gameStores.ts";
  import { backendError } from "#lib/i18n/index.svelte.ts";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import type { StoreAccount, StoreKind } from "#lib/types.ts";

  let loading = $state(true);
  // Until the accounts are known, a card per store that's only as big as it
  // will be, so nothing jumps when they come.
  const placeholders: StoreAccount[] = (["epic", "gog", "amazon"] as const).map((store) => ({
    store,
    connected: false,
    account_name: null,
    game_count: 0,
    tool_name: store,
    tool_version: "",
    tool_source_url: "",
    tool_needs_python: false,
  }));
  let waiting = $derived(loading && $storeAccounts.length === 0);
  let loadError = $state<unknown>(null);
  // Per store: what it's busy with, its last error, the login in progress.
  const busy = $state<Partial<Record<StoreKind, "login" | "login-app" | "connect" | "sync" | "disconnect">>>({});
  const errors = $state<Partial<Record<StoreKind, unknown>>>({});
  const loggingIn = $state<Partial<Record<StoreKind, boolean>>>({});
  const codes = $state<Partial<Record<StoreKind, string>>>({});
  let confirmingDisconnect = $state<StoreAccount | null>(null);

  const logos: Record<StoreKind, string> = { epic: "EG", gog: "GOG", amazon: "AG" };
  // Each store's login ends somewhere else: Epic on a JSON page, GOG and
  // Amazon on an address that carries the code.
  const loginTexts: Record<StoreKind, { step: () => string; placeholder: () => string }> = {
    epic: { step: m.stores_loginStepCode, placeholder: m.stores_codePlaceholder },
    gog: { step: m.stores_loginStepCodeGog, placeholder: m.stores_codePlaceholderGog },
    amazon: { step: m.stores_loginStepCodeAmazon, placeholder: m.stores_codePlaceholderAmazon },
  };

  onMount(() => {
    refreshStoreAccounts()
      .catch((e) => (loadError = e))
      .finally(() => (loading = false));
  });

  async function run(store: StoreKind, action: "login" | "login-app" | "connect" | "sync" | "disconnect", work: () => Promise<void>) {
    busy[store] = action;
    errors[store] = undefined;
    try {
      await work();
    } catch (e) {
      errors[store] = e;
    } finally {
      busy[store] = undefined;
    }
  }

  // The window closes itself once it has the code; closing it by hand just
  // ends the login.
  function loginInApp(store: StoreKind) {
    run(store, "login-app", async () => {
      await loginStoreInApp(store);
    });
  }

  function startLogin(store: StoreKind) {
    loggingIn[store] = true;
    run(store, "login", () => openStoreLogin(store));
  }

  function submitCode(event: Event, store: StoreKind) {
    event.preventDefault();
    const code = codes[store]?.trim();
    if (!code) return;
    run(store, "connect", async () => {
      await connectStore(store, code);
      loggingIn[store] = false;
      codes[store] = "";
    });
  }
</script>

<header class="page-header">
  <div>
    <h1>{m.library_storesHeading()}</h1>
    <p class="subtitle">{m.stores_intro()} {m.stores_loginHint()}</p>
  </div>
</header>

{#if loadError}
  <p class="error">{backendError(loadError)}</p>
{/if}

<div class="stores" aria-busy={waiting}>
  {#each waiting ? placeholders : $storeAccounts as account (account.store)}
    {const store = $derived(account.store)}
    <section class={["store", { waiting }]} inert={waiting}>
      <div class="head">
        <div class="identity">
          <div class="logo" aria-hidden="true">{logos[store]}</div>
          <div>
            <div class="title-row">
              <h2>{storeName(store)}</h2>
              {#if account.connected}
                <span class="badge ok">{m.stores_connected()}</span>
              {:else}
                <span class="badge">{m.stores_notConnected()}</span>
              {/if}
            </div>
            <p class="desc">
              {#if account.connected}
                {m.stores_connectedAs({ name: account.account_name ?? "" })} ·
                {m.stores_gameCount({ count: account.game_count })}
              {:else}
                {m.stores_toolHint({ tool: account.tool_name })}
              {/if}
            </p>
          </div>
        </div>

        <div class="actions">
          {#if account.connected}
            <button type="button" disabled={busy[store] !== undefined} onclick={() => run(store, "sync", () => syncStoreLibrary(store))}>
              {busy[store] === "sync" ? m.stores_syncing() : m.stores_sync()}
            </button>
            <button type="button" disabled={busy[store] !== undefined} onclick={() => (confirmingDisconnect = account)}>
              {m.stores_disconnect()}
            </button>
          {:else if !loggingIn[store]}
            <button type="button" class="primary" disabled={busy[store] !== undefined} onclick={() => loginInApp(store)}>
              {busy[store] === "login-app" ? m.stores_loginWindowOpen() : busy[store] === "connect" ? m.stores_connecting() : m.stores_connect()}
            </button>
            <button type="button" disabled={busy[store] !== undefined} onclick={() => startLogin(store)}>
              {m.stores_connectInBrowser()}
            </button>
          {/if}
        </div>
      </div>

      {#if !account.connected && loggingIn[store]}
        <form class="login" onsubmit={(e) => submitCode(e, store)}>
          <ol>
            <li>
              {m.stores_loginStepOpen()}
              <button type="button" class="link" disabled={busy[store] === "login"} onclick={() => run(store, "login", () => openStoreLogin(store))}>
                {busy[store] === "login" ? m.stores_loginPreparing() : m.stores_loginOpenAgain()}
              </button>
            </li>
            <li>{loginTexts[store].step()}</li>
          </ol>
          <div class="code-row">
            <input
              type="text"
              autocomplete="off"
              spellcheck="false"
              placeholder={loginTexts[store].placeholder()}
              aria-label={m.stores_codeLabel()}
              bind:value={codes[store]}
            >
            <button type="submit" class="primary" disabled={!codes[store]?.trim() || busy[store] !== undefined}>
              {busy[store] === "connect" ? m.stores_connecting() : m.stores_signIn()}
            </button>
            <button type="button" class="ghost" onclick={() => (loggingIn[store] = false)}>
              {m.common_cancel()}
            </button>
          </div>
        </form>
      {/if}

      {#if errors[store]}
        <p class="error">{backendError(errors[store])}</p>
      {/if}

      <p class="tool">
        {account.tool_needs_python
          ? m.stores_toolLine({ tool: account.tool_name, version: account.tool_version })
          : m.stores_toolLineStandalone({ tool: account.tool_name, version: account.tool_version })}
      </p>
    </section>
  {/each}
</div>

<ConfirmDialog
  open={confirmingDisconnect !== null}
  title={m.stores_disconnectConfirmTitle()}
  message={confirmingDisconnect ? m.stores_disconnectConfirmMessage({ store: storeName(confirmingDisconnect.store) }) : ""}
  confirmLabel={m.stores_disconnect()}
  onConfirm={() => {
    const account = confirmingDisconnect;
    confirmingDisconnect = null;
    if (account) run(account.store, "disconnect", () => disconnectStore(account.store));
  }}
  onCancel={() => (confirmingDisconnect = null)}
/>

<style>
  .stores {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(30rem, 100%), 1fr));
    gap: 1rem;
    align-items: start;
  }

  .store {
    display: flex;
    flex-direction: column;
    gap: 1rem;
    padding: 1.2rem 1.25rem;
    border-radius: var(--radius);
    background: var(--surface);
    border: 1px solid var(--border);
  }

  .waiting {
    animation: wait 1.2s ease-in-out infinite alternate;
  }

  .waiting > * {
    visibility: hidden;
  }

  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1em;
    flex-wrap: wrap;
  }

  /* Takes the room the buttons leave and wraps its text in it, so the
     buttons stay on the right however long the description is. */
  .identity {
    flex: 1 1 20em;
    display: flex;
    gap: 0.9em;
    align-items: center;
    min-width: 0;
  }

  .logo {
    width: 2.9rem;
    height: 2.9rem;
    border-radius: 10px;
    background: var(--surface-raised);
    border: 1px solid var(--border-strong);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-strong);
    font-size: 0.85rem;
    font-weight: 650;
    flex-shrink: 0;
  }

  .title-row {
    display: flex;
    gap: 0.6em;
    align-items: center;
    flex-wrap: wrap;
  }

  h2 {
    font-size: 1.05rem;
  }

  .desc {
    margin-top: 0.15rem;
    color: var(--text-muted);
    font-size: 0.87rem;
  }

  .actions {
    display: flex;
    gap: 0.5em;
  }

  .login {
    display: flex;
    flex-direction: column;
    gap: 0.7em;
    font-size: 0.9em;
  }

  ol {
    margin: 0;
    padding-left: 1.3em;
    color: var(--text-muted);
    display: flex;
    flex-direction: column;
    gap: 0.35em;
  }

  .link {
    display: inline;
    min-height: 0;
    background: none;
    border: none;
    padding: 0 0.2em;
    color: var(--text-strong);
    text-decoration: underline;
  }

  .code-row {
    display: flex;
    gap: 0.5em;
  }

  .code-row input {
    flex: 1;
    font-family: var(--mono);
  }

  .code-row button {
    flex-shrink: 0;
  }

  .tool {
    font-size: 0.82rem;
    color: var(--text-dim);
  }

  .error {
    color: var(--danger);
    font-size: 0.9em;
  }
</style>
