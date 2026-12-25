<!--
  A picture or a silent clip in a game's description. It's loaded once it's
  scrolled near, and a clip plays only while it's in sight.
-->
<script lang="ts">
  import type { Media } from "#lib/types.ts";

  let { media }: { media: Media } = $props();

  let near = $state(false);
  let clipFailed = $state(false);
  let failed = $state(false);
  // Steam's column is about this wide: what fills it there fills the text's width here.
  let wide = $derived((media.size?.[0] ?? 0) >= 560);
  // Who wants no motion starts a clip on their own.
  const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  function whenNear(element: HTMLElement) {
    // The page scrolls inside the window: `rootMargin` wouldn't reach past its edge.
    const loader = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting)) return;
        near = true;
        loader.disconnect();
      },
      { scrollMargin: "300px" },
    );
    loader.observe(element);
    return () => loader.disconnect();
  }

  function whileInSight(clip: HTMLVideoElement) {
    const observer = new IntersectionObserver((entries) => {
      // On a busy page it came and went by now: only the last one counts.
      if (!entries.at(-1)!.isIntersecting) clip.pause();
      // It has its address only after `near` is applied.
      else if (!still) requestAnimationFrame(() => clip.play().catch(() => {}));
    });
    observer.observe(clip);
    return () => observer.disconnect();
  }
</script>

{#if !failed}
  {const [width, height] = $derived(media.size ?? [undefined, undefined])}
  {#if media.video && !clipFailed}
    <video
      class={{ wide }}
      {@attach whenNear}
      {@attach whileInSight}
      {width}
      {height}
      style:aspect-ratio={width && height ? `${width} / ${height}` : undefined}
      src={near ? media.video : undefined}
      poster={near ? (media.image ?? undefined) : undefined}
      preload={still ? "none" : "auto"}
      controls={still}
      muted
      loop
      playsinline
      disablepictureinpicture
      aria-hidden={still ? undefined : "true"}
      tabindex={still ? undefined : -1}
      onerror={() => (clipFailed = true)}
    ></video>
  {:else if media.image}
    <img class={{ wide }} {@attach whenNear} {width} {height} src={near ? media.image : undefined} alt="" onerror={() => (failed = true)}>
  {/if}
{/if}

<style>
  img,
  video {
    display: block;
    max-width: 100%;
    height: auto;
    margin: 0.4rem 0 1rem;
    border-radius: var(--radius-control);
  }

  .wide {
    width: 100%;
  }
</style>
