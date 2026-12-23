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
  // Who wants no motion starts a clip on their own.
  const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  function whenNear(element: HTMLElement) {
    const observer = new IntersectionObserver(
      ([entry]) => {
        const inSight = entry!.isIntersecting;
        if (inSight) near = true;
        if (!(element instanceof HTMLVideoElement)) return;
        if (!inSight) element.pause();
        // It has its address only after `near` is applied.
        else if (!still) requestAnimationFrame(() => element.play().catch(() => {}));
      },
      { rootMargin: "300px" },
    );
    observer.observe(element);
    return () => observer.disconnect();
  }
</script>

{#if !failed}
  {@const [width, height] = media.size ?? [undefined, undefined]}
  {#if media.video && !clipFailed}
    <video
      {@attach whenNear}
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
    <img {@attach whenNear} {width} {height} src={near ? media.image : undefined} alt="" onerror={() => (failed = true)}>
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
</style>
