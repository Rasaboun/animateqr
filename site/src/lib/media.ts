// Turns what people drop (a picture, a GIF, a video) into what the library
// takes: encoded picture bytes, the GIF as is, or RGBA frames.
import type { Frame } from "./engine";

/** Frames of an animation, made on demand at a given rate and length. */
export type FrameSource = {
  /** Frames for these settings; `total` is how many will come. */
  frames: (fps: number, seconds: number) => { total: number; delayMs: number; iter: AsyncIterable<Frame> };
  /** Length in seconds, or null when the source decides (examples). */
  duration: number | null;
};

export type Media =
  | { kind: "image"; name: string; picture: Uint8Array; thumb: string }
  | { kind: "gif"; name: string; gif: Uint8Array; picture: Uint8Array; thumb: string }
  | { kind: "frames"; name: string; picture: Uint8Array; thumb: string; source: FrameSource };

/** Longest side, in pixels, of a picture handed to the library. */
const MAX_SIDE = 2048;
/** Longest side of video frames: animated codes don't need more. */
const FRAME_SIDE = 480;

export class MediaError extends Error {}

function canvas(w: number, h: number) {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  return c;
}

const fit = (w: number, h: number, max: number) => {
  const s = Math.min(1, max / Math.max(w, h));
  return [Math.max(1, Math.round(w * s)), Math.max(1, Math.round(h * s))] as const;
};

async function png(c: HTMLCanvasElement): Promise<Uint8Array> {
  const blob = await new Promise<Blob | null>((r) => c.toBlob(r, "image/png"));
  if (!blob) throw new MediaError("Couldn't read that picture.");
  return new Uint8Array(await blob.arrayBuffer());
}

/** A drawable (bitmap, video) as PNG bytes, at most `max` px on its longest side. */
export async function encodeDrawable(src: CanvasImageSource, w: number, h: number, max = MAX_SIDE) {
  const [cw, ch] = fit(w, h, max);
  const c = canvas(cw, ch);
  c.getContext("2d")!.drawImage(src, 0, 0, cw, ch);
  return { bytes: await png(c), dataUrl: c.toDataURL("image/jpeg", 0.8) };
}

/** Reads any file people drop. Throws MediaError with a sentence to show. */
export async function readMedia(file: File): Promise<Media> {
  if (file.type.startsWith("video/")) return readVideo(file);
  if (!file.type.startsWith("image/")) throw new MediaError("That file isn't a picture or video this browser can open.");
  if (file.type === "image/webp" || file.type === "image/png") {
    const moving = await readAnimatedImage(file);
    if (moving) return moving;
  }
  let bitmap: ImageBitmap;
  try {
    bitmap = await createImageBitmap(file);
  } catch {
    throw new MediaError("That file isn't a picture or video this browser can open.");
  }
  const first = await encodeDrawable(bitmap, bitmap.width, bitmap.height);
  bitmap.close();
  const thumb = URL.createObjectURL(file);
  if (file.type === "image/gif") {
    return { kind: "gif", name: file.name, gif: new Uint8Array(await file.arrayBuffer()), picture: first.bytes, thumb };
  }
  return { kind: "image", name: file.name, picture: first.bytes, thumb };
}

async function readVideo(file: File): Promise<Media> {
  const video = await openVideo(file);
  const duration = video.duration;
  const first = await encodeDrawable(video, video.videoWidth, video.videoHeight).finally(() => URL.revokeObjectURL(video.src));
  const source: FrameSource = {
    duration,
    frames: (fps, seconds) => {
      const length = Math.min(seconds, duration);
      const total = Math.max(1, Math.floor(length * fps));
      return { total, delayMs: Math.round(1000 / fps), iter: videoFrames(file, fps, total) };
    },
  };
  return { kind: "frames", name: file.name, picture: first.bytes, thumb: first.dataUrl, source };
}

/** Most frames an animated picture keeps: more only slows the GIF down. */
const MAX_FRAMES = 30;

/**
 * An animated WebP or PNG as frames, through the browser's ImageDecoder.
 * Null when the browser has no ImageDecoder (Safari) or the file has one
 * frame: it is then read as a still picture. Transparent pixels are laid on
 * white, the code's usual light colour.
 */
async function readAnimatedImage(file: File): Promise<Media | null> {
  if (typeof ImageDecoder === "undefined" || !(await ImageDecoder.isTypeSupported(file.type))) return null;
  const decoder = new ImageDecoder({ data: await file.arrayBuffer(), type: file.type });
  try {
    // the track list fills in only once `tracks.ready` resolves
    await decoder.tracks.ready;
    await decoder.completed;
    const count = decoder.tracks.selectedTrack?.frameCount ?? 0;
    if (count < 2) return null;
    const step = Math.ceil(count / MAX_FRAMES);
    const decoded: VideoFrame[] = [];
    for (let i = 0; i < count; i += step) decoded.push((await decoder.decode({ frameIndex: i })).image);
    const [w, h] = fit(decoded[0].displayWidth, decoded[0].displayHeight, FRAME_SIDE);
    const c = canvas(w, h);
    const g = c.getContext("2d", { willReadFrequently: true })!;
    const frames: Frame[] = decoded.map((f) => {
      g.fillStyle = "#fff";
      g.fillRect(0, 0, w, h);
      g.drawImage(f, 0, 0, w, h);
      return { rgba: g.getImageData(0, 0, w, h).data, width: w, height: h };
    });
    // the first frame again, for the still looks
    g.fillStyle = "#fff";
    g.fillRect(0, 0, w, h);
    g.drawImage(decoded[0], 0, 0, w, h);
    const picture = await png(c);
    const delayMs = Math.max(20, Math.round(((decoded[0].duration ?? 70_000) / 1000) * step));
    decoded.forEach((f) => f.close());
    // a copy per build: the worker takes each buffer it is sent, and the next build needs them again
    async function* iter(): AsyncIterable<Frame> {
      for (const f of frames) yield { ...f, rgba: f.rgba.slice() };
    }
    const source: FrameSource = { duration: null, frames: () => ({ total: frames.length, delayMs, iter: iter() }) };
    return { kind: "frames", name: file.name, picture, thumb: URL.createObjectURL(file), source };
  } catch {
    return null;
  } finally {
    decoder.close();
  }
}

async function openVideo(file: File): Promise<HTMLVideoElement> {
  const v = document.createElement("video");
  v.muted = true;
  v.playsInline = true;
  v.src = URL.createObjectURL(file);
  try {
    await videoFrame(v);
    if (v.currentTime > 0) await videoFrame(v, 0);
    return v;
  } catch (e) {
    URL.revokeObjectURL(v.src);
    throw e;
  }
}

/** Decode the first frame, or seek a paused video to a later frame. */
async function videoFrame(v: HTMLVideoElement, time?: number) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    await new Promise<void>((resolve, reject) => {
      timer = setTimeout(() => reject(new MediaError("Reading the video timed out. Try a shorter clip.")), 15000);
      const fail = () => reject(new MediaError("This browser can't play that video. Try an MP4."));
      v.onerror = fail;
      if (time === undefined) {
        // iPhone Safari can stop at metadata even with preload="auto".
        // Muted playback starts decoding. Pause as soon as we can draw.
        v.onloadeddata = () => resolve();
        v.play().then(resolve, fail);
      } else {
        v.onseeked = () => resolve();
        v.currentTime = time;
      }
    });
  } finally {
    clearTimeout(timer);
    v.onloadeddata = v.onseeked = v.onerror = null;
    if (time === undefined) v.pause();
  }
}

async function* videoFrames(file: File, fps: number, total: number): AsyncIterable<Frame> {
  const v = await openVideo(file);
  try {
    const [w, h] = fit(v.videoWidth, v.videoHeight, FRAME_SIDE);
    const ctx = canvas(w, h).getContext("2d", { willReadFrequently: true })!;
    for (let i = 0; i < total; i++) {
      if (i > 0) await videoFrame(v, i / fps);
      ctx.drawImage(v, 0, 0, w, h);
      yield { rgba: ctx.getImageData(0, 0, w, h).data, width: w, height: h };
    }
  } finally {
    URL.revokeObjectURL(v.src);
  }
}
