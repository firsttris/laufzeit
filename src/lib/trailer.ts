// Plays Steam's trailers. They come as DASH: a manifest naming the video in
// several sizes and the sound, each cut into pieces of a few seconds. The
// window's Chromium plays the video, but has no licensed codec for the sound,
// so the backend decodes that (commands/trailer.rs) and an <audio> element
// plays along with the video.

export interface TrailerTrack {
  mimeType: string;
  height: number;
  init: string;
  segments: string[];
}

export interface TrailerManifest {
  duration: number;
  segmentDuration: number;
  video: TrailerTrack;
  audio: TrailerTrack | null;
}

function attributes(text: string): Record<string, string> {
  const pairs = text.matchAll(/([\w:]+)="([^"]*)"/g);
  return Object.fromEntries([...pairs].map(([, name, value]) => [name, value.replaceAll("&amp;", "&")]));
}

/** An ISO 8601 duration such as "PT1M21.0S", in seconds. */
function seconds(duration: string | undefined): number {
  const [, h, m, s] = duration?.match(/^PT(?:(\d+)H)?(?:(\d+)M)?(?:([\d.]+)S)?$/) ?? [];
  return Number(h ?? 0) * 3600 + Number(m ?? 0) * 60 + Number(s ?? 0);
}

/**
 * Reads as much of a DASH manifest as Steam uses: every track with numbered
 * pieces of the same length. The video is the largest one up to `maxHeight`.
 */
export function parseManifest(xml: string, url: string, maxHeight: number): TrailerManifest {
  let duration = 0;
  let segmentDuration = 0;
  let set: Record<string, string> = {};
  let track: Record<string, string> = {};
  const videos: TrailerTrack[] = [];
  const audios: TrailerTrack[] = [];
  for (const [, tag, text] of xml.matchAll(/<(MPD|AdaptationSet|Representation|SegmentTemplate)\b([^>]*)>/g)) {
    const attrs = attributes(text);
    if (tag === "MPD") duration = seconds(attrs.mediaPresentationDuration);
    else if (tag === "AdaptationSet") [set, track] = [attrs, {}];
    else if (tag === "Representation") track = attrs;
    else if (track.id && (set.contentType === "video" || set.contentType === "audio")) {
      const length = Number(attrs.duration) / Number(attrs.timescale ?? 1);
      if (!(length > 0) || !(duration > 0) || !attrs.initialization || !attrs.media) continue;
      segmentDuration = length;
      const address = (template: string, number = 0) =>
        new URL(
          template
            .replaceAll("$RepresentationID$", track.id)
            .replace(/\$Number(?:%0(\d+)d)?\$/g, (_, width) => String(number).padStart(Number(width ?? 1), "0")),
          url,
        ).href;
      const first = Number(attrs.startNumber ?? 1);
      const count = Math.ceil(duration / length - 0.001);
      (set.contentType === "video" ? videos : audios).push({
        mimeType: `${track.mimeType ?? set.mimeType}; codecs="${track.codecs ?? set.codecs}"`,
        height: Number(track.height ?? 0),
        init: address(attrs.initialization),
        segments: Array.from({ length: count }, (_, i) => address(attrs.media, first + i)),
      });
    }
  }
  videos.sort((a, b) => b.height - a.height);
  const video = videos.find((v) => v.height <= maxHeight) ?? videos.at(-1);
  if (!video) throw new Error("The trailer has no video this window can play");
  return { duration, segmentDuration, video, audio: audios[0] ?? null };
}

/** How far ahead of the playing position to load. */
const AHEAD_SECS = 24;

/** The pieces to load next at a position, given the ones there already. */
export function wantedSegment(position: number, segmentDuration: number, count: number, loaded: Set<number>): number | null {
  const first = Math.min(Math.floor(position / segmentDuration), count - 1);
  const last = Math.min(Math.floor((position + AHEAD_SECS) / segmentDuration), count - 1);
  for (let i = Math.max(first, 0); i <= last; i++) if (!loaded.has(i)) return i;
  return null;
}

/**
 * The loaded pieces the browser still has: it only keeps so much of a long
 * trailer, and drops what's far from the playing position to make room.
 */
export function stillBuffered(loaded: Set<number>, buffered: TimeRanges, segmentDuration: number, duration: number): Set<number> {
  const has = (time: number) => Array.from({ length: buffered.length }, (_, i) => i).some((i) => buffered.start(i) <= time && time < buffered.end(i));
  return new Set(
    [...loaded].filter((i) => {
      const start = i * segmentDuration;
      // By its middle: its ends may be a frame off.
      return has((start + Math.min(start + segmentDuration, duration)) / 2);
    }),
  );
}

async function load(url: string, signal: AbortSignal): Promise<ArrayBuffer> {
  const response = await fetch(url, { signal });
  if (!response.ok) throw new Error(`${response.status} ${url}`);
  return await response.arrayBuffer();
}

/** Loads a trailer into a <video>, piece by piece around where it plays, until `signal` aborts. */
export async function streamVideo(video: HTMLVideoElement, manifest: TrailerManifest, signal: AbortSignal, onError: (error: unknown) => void) {
  const { segments, init, mimeType } = manifest.video;
  const source = new MediaSource();
  const objectUrl = URL.createObjectURL(source);
  signal.addEventListener("abort", () => URL.revokeObjectURL(objectUrl), { once: true });
  video.src = objectUrl;
  await new Promise((resolve) => source.addEventListener("sourceopen", resolve, { once: true }));
  if (signal.aborted) return;
  source.duration = manifest.duration;
  const buffer = source.addSourceBuffer(mimeType);

  const settled = (change: () => void) =>
    new Promise<void>((resolve, reject) => {
      buffer.addEventListener("updateend", () => resolve(), { once: true });
      buffer.addEventListener("error", () => reject(new Error("The trailer can't be played")), { once: true });
      change();
    });

  const start = await load(init, signal);
  await settled(() => buffer.appendBuffer(start));

  let loaded = new Set<number>();
  let busy = false;
  const fill = async () => {
    loaded = stillBuffered(loaded, video.buffered, manifest.segmentDuration, manifest.duration);
    if (busy) return;
    busy = true;
    try {
      while (!signal.aborted) {
        const next = wantedSegment(video.currentTime, manifest.segmentDuration, segments.length, loaded);
        if (next === null) {
          // With the last piece there it can end, whatever was skipped before it.
          if (loaded.has(segments.length - 1) && source.readyState === "open") source.endOfStream();
          break;
        }
        const data = await load(segments[next], signal);
        await settled(() => buffer.appendBuffer(data));
        loaded.add(next);
      }
    } catch (e) {
      if (!signal.aborted) onError(e);
    } finally {
      busy = false;
    }
  };
  video.addEventListener("timeupdate", fill, { signal });
  video.addEventListener("seeking", fill, { signal });
  await fill();
}

/** How far the sound may be from the picture before it's put right. */
const IN_SYNC_SECS = 0.15;
/** How long the sound is left alone after it started or jumped. */
const SETTLE_SECS = 1;

/**
 * Keeps the sound with the picture. A jump silences the sound for a moment and
 * leaves it behind by as much as the sound card takes to start, more with
 * Bluetooth or a television. Jumping again at once would only repeat that, and
 * nothing would ever be heard. So it gets time to settle, the next jump goes
 * that much further ahead, and a sound that can't hold still may stray more.
 * Times are in seconds, `now` from any clock.
 */
export class SoundSync {
  #ahead = 0;
  #tolerance = IN_SYNC_SECS;
  #since = Number.NEGATIVE_INFINITY;
  #jumped = false;

  /**
   * Where the sound has to go before it starts to play or goes on, or null when
   * it's there: loaded after the picture, it doesn't begin at the beginning.
   */
  start(video: number, audio: number, now: number): number | null {
    if (Math.abs(video - audio) > this.#tolerance) return this.jump(video, now);
    this.#since = now;
    // How late it is after this says nothing about jumps
    this.#jumped = false;
    return null;
  }

  /** Where the sound has to go when the picture jumped to a position. */
  jump(video: number, now: number): number {
    this.#since = now;
    this.#jumped = true;
    return video + this.#ahead;
  }

  /** Where the sound has to go to be with the picture again, or null to leave it. */
  correct(video: number, audio: number, now: number): number | null {
    const behind = video - audio;
    if (now - this.#since < SETTLE_SECS || Math.abs(behind) <= this.#tolerance) return null;
    if (this.#jumped) {
      this.#ahead = Math.min(Math.max(this.#ahead + behind, 0), 1);
      this.#tolerance = Math.min(this.#tolerance + 0.05, 0.4);
    }
    return this.jump(video, now);
  }
}
