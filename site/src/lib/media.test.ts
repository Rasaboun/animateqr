import { afterEach, expect, it, vi } from "vitest";
import { MediaError, readMedia } from "./media";

const clip = new File(["clip"], "phone.mov", { type: "video/quicktime" });

// iPhone Safari can leave a muted, inline video at metadata until play().
// Use the playback time as the pixel value so we can check which frame was drawn.
function phoneVideo(stall?: "load" | "seek") {
  class Video {
    videoWidth = 540;
    videoHeight = 960;
    duration = 0.3;
    muted = false;
    playsInline = false;
    paused = true;
    time = 0;
    onloadeddata?: () => void;
    onseeked?: () => void;

    async play() {
      if (!this.muted || !this.playsInline) throw new Error("Playback blocked");
      if (stall === "load") return new Promise<void>(() => {});
      this.paused = false;
      this.time = 0.04;
      this.onloadeddata?.();
    }
    pause() {
      this.paused = true;
    }
    get currentTime() {
      return this.time;
    }
    set currentTime(t: number) {
      if (t === this.time || (stall === "seek" && t > 0)) return;
      this.time = t;
      this.onseeked?.();
    }
  }
  function canvas() {
    let pixel = 0;
    return {
      getContext: () => ({
        drawImage(v: Video) {
          if (!v.paused) throw new Error("Video is still playing");
          pixel = Math.round(v.currentTime * 1000);
        },
        getImageData: () => ({ data: new Uint8ClampedArray([pixel]) }),
      }),
      toBlob: (done: BlobCallback) => done(new Blob([new Uint8Array([pixel])])),
      toDataURL: () => "data:image/jpeg,",
    };
  }
  vi.stubGlobal("document", { createElement: (tag: string) => (tag === "video" ? new Video() : canvas()) });
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

it("reads the first frame and samples a video that only decodes on playback", async () => {
  phoneVideo();
  const media = await readMedia(clip);
  if (media.kind !== "frames") throw new Error("Expected an animation");
  expect(media.picture[0]).toBe(0);
  const times = [];
  for await (const frame of media.source.frames(10, 1).iter) times.push(frame.rgba[0]);
  expect(times).toEqual([0, 100, 200]);
}, 1000);

it.each(["load", "seek"] as const)("reports a stalled video %s instead of waiting forever", async (stall) => {
  vi.useFakeTimers();
  phoneVideo(stall);
  const read = async () => {
    const media = await readMedia(clip);
    if (media.kind === "frames") {
      for await (const _frame of media.source.frames(10, 1).iter) { /* read to the end */ }
    }
  };
  const result = expect(read()).rejects.toBeInstanceOf(MediaError);
  await vi.runAllTimersAsync();
  await result;
}, 1000);
