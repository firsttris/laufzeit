<!--
  Plays one of a game's trailers in place of its picture. The video has no
  sound of its own here (see lib/trailer.ts), so the browser's controls would
  have a dead volume button: these are ours, over both video and sound.
-->
<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import Maximize from "@lucide/svelte/icons/maximize";
  import Pause from "@lucide/svelte/icons/pause";
  import Play from "@lucide/svelte/icons/play";
  import Volume1 from "@lucide/svelte/icons/volume-1";
  import Volume2 from "@lucide/svelte/icons/volume-2";
  import VolumeX from "@lucide/svelte/icons/volume-x";
  import * as m from "#lib/paraglide/messages.js";
  import { isNumberIn, loadSetting, saveSetting } from "#lib/persisted.ts";
  import { parseManifest, SoundSync, streamVideo } from "#lib/trailer.ts";
  import type { Trailer } from "#lib/types.ts";

  const VOLUME_KEY = "laufzeit:trailer-volume";

  let { trailer }: { trailer: Trailer } = $props();

  let box: HTMLDivElement;
  let video: HTMLVideoElement;
  const audio = new Audio();
  const sync = new SoundSync();
  let paused = $state(true);
  let waiting = $state(true);
  let time = $state(0);
  let duration = $state(0);
  let muted = $state(false);
  // Trailers are mixed loud, so not all the way up at first.
  let volume = $state(loadSetting(VOLUME_KEY, 0.7, isNumberIn(0, 1)));
  let silent = $state(false);
  const quiet = $derived(muted || silent || volume === 0);
  let failed = $state(false);
  // It plays once it can, unless it was paused before that.
  let wanted = true;

  $effect(() => {
    const { manifest: url } = trailer;
    const stop = new AbortController();
    let soundUrl: string | null = null;
    const fail = () => {
      if (!stop.signal.aborted) failed = true;
    };

    async function start() {
      const response = await fetch(url, { signal: stop.signal });
      if (!response.ok) throw new Error(String(response.status));
      const manifest = parseManifest(await response.text(), url, window.innerWidth * window.devicePixelRatio > 1600 ? 1080 : 720);
      duration = manifest.duration;
      const sound = manifest.audio
        ? invoke<ArrayBuffer>("get_trailer_sound", { segments: [manifest.audio.init, ...manifest.audio.segments] }).catch(() => null)
        : null;
      streamVideo(video, manifest, stop.signal, fail).catch(fail);
      const wav = await sound;
      if (stop.signal.aborted) return;
      if (wav) {
        soundUrl = URL.createObjectURL(new Blob([wav], { type: "audio/wav" }));
        audio.src = soundUrl;
      } else silent = true;
      if (wanted) play();
    }
    start().catch(fail);

    return () => {
      stop.abort();
      audio.pause();
      if (soundUrl) URL.revokeObjectURL(soundUrl);
    };
  });

  $effect(() => {
    audio.muted = muted;
    audio.volume = volume;
  });

  const now = () => performance.now() / 1000;

  /** Keeps the sound where the video is: playing, held up or somewhere else. */
  function follow() {
    if (!audio.src || video.seeking) return;
    if (paused || waiting || video.ended) {
      audio.pause();
      return;
    }
    // Over before the picture: playing it now would begin again at the start
    if (audio.ended) return;
    const position = audio.paused ? sync.start(video.currentTime, audio.currentTime, now()) : sync.correct(video.currentTime, audio.currentTime, now());
    if (position !== null) audio.currentTime = position;
    if (audio.paused) audio.play().catch(() => {});
  }

  function sought() {
    if (!audio.src) return;
    audio.currentTime = sync.jump(video.currentTime, now());
    follow();
  }

  /** Pausing before the first picture is there ends this with an error that is none. */
  function play() {
    video.play().catch(() => {});
  }

  function toggle() {
    wanted = video.paused;
    if (wanted) play();
    else video.pause();
  }

  function setVolume(to: number) {
    volume = to;
    muted = false;
    saveSetting(VOLUME_KEY, to);
  }

  /** Off and on again; turned down to nothing, on is as loud as at first. */
  function toggleSound() {
    if (volume === 0) setVolume(0.7);
    else muted = !muted;
  }

  function fullscreen() {
    if (document.fullscreenElement) document.exitFullscreen();
    else box.requestFullscreen().catch(() => {});
  }

  const clock = (secs: number) => `${Math.floor(secs / 60)}:${String(Math.floor(secs % 60)).padStart(2, "0")}`;
</script>

<div class="player" bind:this={box}>
  <!-- svelte-ignore a11y_media_has_caption -->
  <!-- biome-ignore lint/a11y/useMediaCaption: Steam has no captions for its trailers -->
  <video
    bind:this={video}
    poster={trailer.thumb}
    aria-label={trailer.name}
    onclick={toggle}
    onplay={() => {
      paused = false;
      follow();
    }}
    onpause={() => {
      paused = true;
      follow();
    }}
    onwaiting={() => {
      waiting = true;
      follow();
    }}
    onplaying={() => {
      waiting = false;
      failed = false;
      follow();
    }}
    onseeked={sought}
    ontimeupdate={() => {
      time = video.currentTime;
      follow();
    }}
  ></video>

  {#if failed && waiting}
    <p class="message" role="alert">{m.trailer_failed()}</p>
  {:else if waiting && (!paused || time === 0)}
    <span class="message spin"><LoaderCircle size="2.4rem" aria-hidden="true" /></span>
  {/if}

  <div class="controls">
    <button type="button" class="icon-btn ghost-icon" aria-label={paused ? m.trailer_play() : m.trailer_pause()} onclick={toggle}>
      {#if paused}
        <Play size="1.15rem" fill="currentColor" aria-hidden="true" />
      {:else}
        <Pause size="1.15rem" fill="currentColor" aria-hidden="true" />
      {/if}
    </button>
    <input
      type="range"
      min="0"
      max={duration || 1}
      step="0.1"
      value={time}
      aria-label={m.trailer_position()}
      aria-valuetext="{clock(time)} / {clock(duration)}"
      oninput={(e) => {
        video.currentTime = e.currentTarget.valueAsNumber;
      }}
    >
    <span class="clock">{clock(time)} / {clock(duration)}</span>
    <div class="sound">
      <button
        type="button"
        class="icon-btn ghost-icon"
        disabled={silent}
        aria-pressed={quiet}
        aria-label={m.trailer_mute()}
        title={silent ? m.trailer_silent() : m.trailer_mute()}
        onclick={toggleSound}
      >
        {#if quiet}
          <VolumeX size="1.15rem" aria-hidden="true" />
        {:else if volume < 0.5}
          <Volume1 size="1.15rem" aria-hidden="true" />
        {:else}
          <Volume2 size="1.15rem" aria-hidden="true" />
        {/if}
      </button>
      {#if !silent}
        <input
          class="volume"
          type="range"
          min="0"
          max="1"
          step="0.05"
          value={muted ? 0 : volume}
          aria-label={m.trailer_volume()}
          aria-valuetext="{Math.round((muted ? 0 : volume) * 100)} %"
          oninput={(e) => setVolume(e.currentTarget.valueAsNumber)}
        >
      {/if}
    </div>
    <button type="button" class="icon-btn ghost-icon" aria-label={m.trailer_fullscreen()} title={m.trailer_fullscreen()} onclick={fullscreen}>
      <Maximize size="1.1rem" aria-hidden="true" />
    </button>
  </div>
</div>

<style>
  .player {
    position: relative;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    border-radius: var(--radius);
    background: #000;
  }

  .player:fullscreen {
    border-radius: 0;
  }

  video {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .message {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    margin: 0;
    color: #fff;
    text-shadow: 0 1px 8px #000;
    pointer-events: none;
  }

  .spin :global(svg) {
    animation: spin 0.9s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .controls {
    position: absolute;
    inset: auto 0 0;
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 2.2rem 0.8rem 0.6rem;
    background: linear-gradient(to top, rgba(0, 0, 0, 0.8), transparent);
    color: #fff;
  }

  .controls button {
    color: #fff;
  }

  .controls input {
    flex: 1;
    min-width: 0;
  }

  .sound {
    display: flex;
    align-items: center;
  }

  .controls .volume {
    flex: none;
    width: 5.5rem;
    margin-right: 0.4rem;
  }

  /* Out of the way until the speaker is pointed at or reached by keyboard. A touch screen has no
     pointing: there it always shows. */
  @media (hover: hover) {
    .controls .volume {
      width: 0;
      margin-right: 0;
      opacity: 0;
      transition:
        width 0.15s,
        margin 0.15s,
        opacity 0.15s;
    }

    .sound:is(:hover, :focus-within) .volume {
      width: 5.5rem;
      margin-right: 0.4rem;
      opacity: 1;
    }
  }

  .clock {
    font-size: 0.85rem;
    font-variant-numeric: tabular-nums;
  }
</style>
