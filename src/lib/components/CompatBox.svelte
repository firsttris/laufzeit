<!--
  How well a game runs, on its page: its ProtonDB medal, the fixes there are
  for it, and what testing it found.
-->
<script lang="ts">
  import CircleAlert from "@lucide/svelte/icons/circle-alert";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import CircleX from "@lucide/svelte/icons/circle-x";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import ShieldCheck from "@lucide/svelte/icons/shield-check";
  import ShieldX from "@lucide/svelte/icons/shield-x";
  import Medal from "@lucide/svelte/icons/medal";
  import Wrench from "@lucide/svelte/icons/wrench";
  import * as m from "#lib/paraglide/messages.js";
  import { TEST_STATUSES, testLabel, testedOn } from "#lib/testStatus.ts";
  import type { GameTest } from "#lib/stores/libraryMeta.ts";
  import type { AntiCheatStatus, Compatibility, TestStatus } from "#lib/types.ts";
  import { tierName } from "./CompatBadges.svelte";

  let {
    compat,
    test,
    onTest,
  }: {
    compat?: Compatibility;
    test: GameTest | null;
    // Notes how it ran, or `null` to take that away; only for a game that's installed.
    onTest?: (status: TestStatus | null) => void;
  } = $props();

  const TEST_ICON: Record<TestStatus, typeof CircleCheck> = { works: CircleCheck, issues: CircleAlert, broken: CircleX };

  // What ProtonDB means by its medals.
  const MEANING: Record<string, () => string> = {
    platinum: m.compat_means_platinum,
    gold: m.compat_means_gold,
    silver: m.compat_means_silver,
    bronze: m.compat_means_bronze,
    borked: m.compat_means_borked,
  };

  const ANTICHEAT: Record<AntiCheatStatus, () => string> = {
    supported: m.compat_anticheat_supported,
    running: m.compat_anticheat_running,
    planned: m.compat_anticheat_planned,
    broken: m.compat_anticheat_broken,
    denied: m.compat_anticheat_denied,
  };

  const anticheat = $derived(compat?.anticheat ?? null);
  const anticheatRuns = $derived(anticheat?.status === "supported" || anticheat?.status === "running");

  let tier = $derived(compat?.protondb_tier ?? null);
</script>

<section class="card-box">
  <h2>{m.details_compatibility()}</h2>
  {#if compat?.steam_app_id}
    <a class="medal {tier ?? ""}" href="https://www.protondb.com/app/{compat.steam_app_id}" target="_blank" rel="noreferrer" title={m.details_protondbLink()}>
      <span class="icon"><Medal size="1.7rem" aria-hidden="true" /></span>
      <span class="text">
        <span class="top">
          <strong>{tier ? tierName(tier) : m.compat_unrated()}</strong>
          <span class="from">ProtonDB<ExternalLink size="0.8rem" aria-hidden="true" /></span>
        </span>
        <span>{(tier && MEANING[tier]?.()) || m.compat_unratedHint()}</span>
      </span>
    </a>
  {/if}
  {#if compat?.umu_id}
    <p class="fixes" title={m.details_umuFix({ id: compat.umu_id })}>
      <Wrench size="1rem" aria-hidden="true" />
      <span>{m.compat_fixes()}</span>
      <code>{compat.umu_id}</code>
    </p>
  {:else if !compat?.steam_app_id}
    <p class="muted">{m.details_noUmuFix()}</p>
  {/if}

  {#if anticheat}
    <a class={["anticheat", { runs: anticheatRuns }]} href={anticheat.url} target="_blank" rel="noreferrer" title={m.compat_anticheatLink()}>
      {#if anticheatRuns}
        <ShieldCheck size="1rem" aria-hidden="true" />
      {:else}
        <ShieldX size="1rem" aria-hidden="true" />
      {/if}
      <span>
        <strong>{anticheat.names.join(", ") || m.compat_anticheat()}</strong>
        {ANTICHEAT[anticheat.status]()}
      </span>
    </a>
  {/if}

  {#if onTest}
    <h3>{m.details_test()}</h3>
    <div class="chips" role="group" aria-label={m.details_test()}>
      {#each TEST_STATUSES as status (status)}
        {const chosen = $derived(test?.result.status === status)}
        {const Icon = $derived(TEST_ICON[status])}
        <button
          type="button"
          class={["chip", { active: chosen }]}
          aria-pressed={chosen}
          title={chosen ? m.details_testClear() : undefined}
          onclick={() => onTest(chosen ? null : status)}
        >
          <span class="test {status}"><Icon size="0.95rem" aria-hidden="true" /></span>
          {testLabel(status)}
        </button>
      {/each}
    </div>
    {#if test}
      <p class="muted">{testedOn(test.result.tested_at)}</p>
      {#if test.result.note}
        <p class="note">{test.result.note}</p>
      {/if}
      {#if !test.current}
        <p class="muted">{m.details_testOutdated({ runner: test.result.runner_id })}</p>
      {/if}
    {:else}
      <p class="muted">{m.details_untested()}</p>
    {/if}
  {/if}
</section>

<style>
  section {
    padding: 1.1rem 1.2rem;
  }

  h2 {
    margin-bottom: 0.8rem;
    font-size: 1.05rem;
  }

  h3 {
    margin: 1.1rem 0 0.6rem;
    font-size: 0.95rem;
    color: var(--text-strong);
  }

  /* ProtonDB's own colors, as on the badges (CompatBadges.svelte). */
  .medal {
    --tint: 147, 147, 158;
    --ink: var(--text-muted);
    display: flex;
    align-items: center;
    gap: 0.9rem;
    padding: 0.8rem 0.9rem;
    border: 1px solid rgba(var(--tint), 0.4);
    border-radius: var(--radius-control);
    background: linear-gradient(110deg, rgba(var(--tint), 0.28), rgba(var(--tint), 0.06));
    text-decoration: none;
    color: var(--text);
  }

  .medal:hover {
    border-color: rgba(var(--tint), 0.8);
  }

  .platinum {
    --tint: 180, 199, 220;
    --ink: #e5e4e2;
  }

  .gold {
    --tint: 207, 181, 59;
    --ink: #f5d36b;
  }

  .silver {
    --tint: 166, 166, 166;
    --ink: #cfd3d8;
  }

  .bronze {
    --tint: 205, 127, 50;
    --ink: #e3a76f;
  }

  .borked {
    --tint: 244, 121, 111;
    --ink: var(--danger);
  }

  .icon {
    flex-shrink: 0;
    display: inline-flex;
    color: var(--ink);
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    font-size: 0.87rem;
  }

  .text strong {
    font-size: 1.15rem;
    line-height: 1.25;
    color: var(--ink);
  }

  .top {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.6rem;
  }

  .from {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    font-size: 0.8rem;
    color: var(--text-muted);
  }

  .fixes {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    margin-top: 0.8rem;
    font-size: 0.9rem;
  }

  .fixes :global(svg) {
    flex-shrink: 0;
    color: var(--success);
  }

  .anticheat {
    display: flex;
    gap: 0.6rem;
    margin-top: 0.8rem;
    font-size: 0.9rem;
    color: var(--text);
    text-decoration: none;
  }

  .anticheat:hover {
    text-decoration: underline;
  }

  .anticheat strong {
    display: block;
    color: var(--text-strong);
  }

  .anticheat :global(svg) {
    flex-shrink: 0;
    margin-top: 0.2em;
    color: var(--danger);
  }

  .anticheat.runs :global(svg) {
    color: var(--success);
  }

  code {
    margin-left: auto;
    white-space: nowrap;
    font-family: var(--mono);
    font-size: 0.8rem;
    color: var(--text-dim);
  }

  .muted {
    margin-top: 0.4rem;
    color: var(--text-muted);
    font-size: 0.88rem;
  }

  .note {
    margin-top: 0.4rem;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
    font-size: 0.93rem;
  }

  .test {
    display: inline-flex;
  }

  .chip:not(.active) .works {
    color: var(--success);
  }

  .chip:not(.active) .issues {
    color: var(--warning);
  }

  .chip:not(.active) .broken {
    color: var(--danger);
  }
</style>
