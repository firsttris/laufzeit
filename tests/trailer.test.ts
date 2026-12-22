import { describe, expect, test } from "vitest";
import { parseManifest, stillBuffered, wantedSegment } from "#lib/trailer.ts";

const template = `<SegmentTemplate timescale="1000000" duration="3000000" initialization="d/init-stream$RepresentationID$.m4s" media="d/chunk-stream$RepresentationID$-$Number%05d$.m4s" startNumber="1">
</SegmentTemplate>`;
const video = (id: number, height: number) =>
  `<Representation id="${id}" mimeType="video/mp4" codecs="av01.0.08M.08" width="1" height="${height}">${template}</Representation>`;
// The shape of Steam's own manifests.
const manifest = (duration: string, audio = true) => `<?xml version='1.0' encoding='utf-8'?>
<MPD type="static" mediaPresentationDuration="${duration}" maxSegmentDuration="PT3.0S">
  <Period id="0" start="PT0.0S">
    <AdaptationSet id="0" contentType="video">${video(0, 1080)}${video(1, 720)}${video(2, 480)}</AdaptationSet>
    ${audio ? `<AdaptationSet id="1" contentType="audio"><Representation id="4" mimeType="audio/mp4" codecs="mp4a.40.2">${template}</Representation></AdaptationSet>` : ""}
    <AdaptationSet id="2" mimeType="image/avif" contentType="image">
      <SegmentTemplate media="$RepresentationID$/thumbnails-$Number%05d$.avif" duration="90" startNumber="1" />
      <Representation id="dash_thumbnails"></Representation>
    </AdaptationSet>
  </Period>
</MPD>`;
const URL_ = "https://video.akamai.steamstatic.com/t/1/dash_av1.mpd?t=1";

describe("a trailer's manifest", () => {
  test("names the video that fits and the sound, piece by piece", () => {
    const m = parseManifest(manifest("PT1M21.0S"), URL_, 720);
    expect(m.duration).toBe(81);
    expect(m.segmentDuration).toBe(3);
    expect(m.video.height).toBe(720);
    expect(m.video.mimeType).toBe('video/mp4; codecs="av01.0.08M.08"');
    expect(m.video.init).toBe("https://video.akamai.steamstatic.com/t/1/d/init-stream1.m4s");
    expect(m.video.segments).toHaveLength(27);
    expect(m.audio?.segments.at(-1)).toBe("https://video.akamai.steamstatic.com/t/1/d/chunk-stream4-00027.m4s");
  });

  test("counts a last piece that isn't full, takes the smallest when all are too large", () => {
    const m = parseManifest(manifest("PT1H0M1.5S", false), URL_, 100);
    expect(m.video.segments).toHaveLength(1201);
    expect(m.video.height).toBe(480);
    expect(m.audio).toBeNull();
  });

  test("without a video is an error", () => {
    expect(() => parseManifest("<html></html>", URL_, 720)).toThrow();
  });
});

test("loads from where the video is, a stretch ahead, and nothing twice", () => {
  expect(wantedSegment(0, 3, 27, new Set())).toBe(0);
  expect(wantedSegment(4, 3, 27, new Set([0, 1]))).toBe(2);
  expect(wantedSegment(0, 3, 27, new Set([0, 1, 2, 3, 4, 5, 6, 7, 8]))).toBeNull();
  expect(wantedSegment(60, 3, 27, new Set([0, 1]))).toBe(20);
  expect(wantedSegment(81, 3, 27, new Set([26]))).toBeNull();
});

test("forgets the pieces the browser dropped to make room", () => {
  const ranges = (...list: [number, number][]) => ({ length: list.length, start: (i: number) => list[i][0], end: (i: number) => list[i][1] });
  const loaded = new Set([0, 1, 2, 9]);
  // 28 seconds in pieces of 3: the last one is only a second long.
  expect([...stillBuffered(loaded, ranges([3.02, 9], [27, 27.98]), 3, 28)]).toEqual([1, 2, 9]);
  expect([...stillBuffered(loaded, ranges([0, 28]), 3, 28)]).toEqual([0, 1, 2, 9]);
  expect([...stillBuffered(loaded, ranges(), 3, 28)]).toEqual([]);
});
