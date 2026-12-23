<!-- What a game needs, as its store says: the least, and what it's meant for. -->
<script lang="ts">
  import * as m from "#lib/paraglide/messages.js";
  import type { Requirement } from "#lib/types.ts";

  let { minimum, recommended }: { minimum: Requirement[]; recommended: Requirement[] } = $props();
</script>

<section class="requirements">
  <h2>{m.details_requirements()}</h2>
  <div class="columns">
    {#each [
      { title: m.details_minimum(), list: minimum },
      { title: m.details_recommended(), list: recommended },
    ].filter(({ list }) => list.length > 0) as { title, list } (title)}
      <div>
        <h3>{title}</h3>
        <dl>
          {#each list as { name, value }, i (i)}
            {#if name}
              <dt>{name}</dt>
              <dd>{value}</dd>
            {:else}
              <dd class="wide">{value}</dd>
            {/if}
          {/each}
        </dl>
      </div>
    {/each}
  </div>
</section>

<style>
  h2 {
    margin-bottom: 0.8rem;
    font-size: 1.05rem;
  }

  h3 {
    margin-bottom: 0.6rem;
    font-size: 0.95rem;
    color: var(--text-strong);
  }

  .columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(18rem, 100%), 1fr));
    gap: 1.4rem 2rem;
  }

  dl {
    display: grid;
    grid-template-columns: fit-content(9rem) minmax(0, 1fr);
    gap: 0.4rem 1rem;
    margin: 0;
    font-size: 0.9rem;
  }

  dt {
    color: var(--text-muted);
  }

  dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .wide {
    grid-column: 1 / -1;
    color: var(--text-muted);
  }
</style>
