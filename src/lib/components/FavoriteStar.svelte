<!--
  Marks a game as a favorite and shows that it is one. On a card it floats
  on the cover, shown on hover or focus unless the game is a favorite.
-->
<script lang="ts">
  import Star from "@lucide/svelte/icons/star";
  import * as m from "#lib/paraglide/messages.js";

  let { favorite, onToggle, onImage = false }: { favorite: boolean; onToggle: () => void; onImage?: boolean } = $props();
</script>

<button
  type="button"
  class="star"
  class:on={favorite}
  class:on-image={onImage}
  aria-pressed={favorite}
  aria-label={favorite ? m.favorite_remove() : m.favorite_add()}
  title={favorite ? m.favorite_remove() : m.favorite_add()}
  onclick={(e) => {
    e.stopPropagation();
    onToggle();
  }}
>
  <Star size="1.1rem" fill={favorite ? "currentColor" : "none"} aria-hidden="true" />
</button>

<style>
  .star {
    width: 2.1rem;
    min-height: 2.1rem;
    padding: 0;
    background: transparent;
    border-color: transparent;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .star.on {
    color: var(--favorite);
  }

  .star:hover:not(:disabled) {
    color: var(--favorite);
    border-color: transparent;
  }

  .star.on-image {
    background: rgba(12, 12, 15, 0.72);
    color: #fff;
  }

  .star.on-image.on {
    color: var(--favorite);
  }
</style>
