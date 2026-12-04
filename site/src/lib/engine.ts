// Main-thread side of the workers: one for still codes (never interrupted),
// one for animated codes, which Cancel stops by terminating it, since a
// running WebAssembly call can't be interrupted any other way, and a
// short-lived one per example GIF.
import type { Options, ScanReport } from "animateqr";
import type { Reply, Request } from "./worker";

type Pending = {
  resolve: (r: Reply) => void;
  reject: (e: Error) => void;
  onProgress?: (done: number, total: number) => void;
};
type Payload = Request extends infer R ? (R extends Request ? Omit<R, "id"> : never) : never;

export class Cancelled extends Error {
  constructor() {
    super("cancelled");
  }
}

class Lane {
  private worker!: Worker;
  private seq = 0;
  private pending = new Map<number, Pending>();

  constructor() {
    this.spawn();
  }

  private spawn() {
    this.worker = new Worker(new URL("./worker.ts", import.meta.url), {
      type: "module",
    });
    this.worker.onmessage = (e: MessageEvent<Reply>) => {
      const r = e.data;
      const p = this.pending.get(r.id);
      if (!p) return;
      if ("progress" in r) {
        p.onProgress?.(r.progress.done, r.progress.total);
        p.resolve(r);
      } else if ("error" in r) p.reject(new Error(r.error));
      else p.resolve(r);
      this.pending.delete(r.id);
    };
  }

  call(msg: Payload, transfer: Transferable[] = [], onProgress?: Pending["onProgress"]): Promise<Reply> {
    const id = ++this.seq;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject, onProgress });
      this.worker.postMessage({ ...msg, id }, transfer);
    });
  }

  /** Stops whatever is running and starts a fresh worker. */
  restart() {
    this.close();
    this.spawn();
  }

  /** Stops whatever is running, for good. */
  close() {
    this.worker.terminate();
    for (const p of this.pending.values()) p.reject(new Cancelled());
    this.pending.clear();
  }
}

export type Still = { bytes: Uint8Array; report: ScanReport };

const still = new Lane();
const motion = new Lane();

export async function makeStill(text: string, options: Options, format: "png" | "jpeg" = "png", quality = 92): Promise<Still> {
  const r = await still.call({ kind: format, text, options, quality });
  if (!("bytes" in r)) throw new Error("unexpected reply");
  return r;
}

export async function makeSvg(text: string, options: Options): Promise<string> {
  const r = await still.call({ kind: "svg", text, options });
  if (!("svg" in r)) throw new Error("unexpected reply");
  return r.svg;
}

export async function checkImage(image: Uint8Array, text: string): Promise<ScanReport> {
  const r = await still.call({ kind: "check", text, image });
  if (!("report" in r)) throw new Error("unexpected reply");
  return r.report;
}

export async function gifFromGif(text: string, options: Options, gif: Uint8Array): Promise<Still> {
  const r = await motion.call({
    kind: "gifFromGif",
    text,
    options,
    gif: gif.slice(),
  });
  if (!("bytes" in r)) throw new Error("unexpected reply");
  return r;
}

export type Frame = { rgba: Uint8ClampedArray; width: number; height: number };

/** Builds a GIF from frames as they come, reporting progress after each frame. */
const framesToGif = (lane: Lane) =>
  async function (
    text: string,
    options: Options,
    frames: AsyncIterable<Frame>,
    total: number,
    delayMs: number,
    onProgress: (done: number, total: number) => void,
  ): Promise<Still> {
    await lane.call({ kind: "framesStart", text, options, total });
    let done = 0;
    for await (const f of frames) {
      done++;
      await lane.call({ kind: "frame", rgba: f.rgba, width: f.width, height: f.height, delayMs, done, total }, [f.rgba.buffer], onProgress);
    }
    const r = await lane.call({ kind: "framesFinish", text });
    if (!("bytes" in r)) throw new Error("unexpected reply");
    return r;
  };
export const gifFromFrames = framesToGif(motion);

/**
 * An example's GIF, on a worker of its own that closes when it is done: the
 * examples build side by side, a code someone is making never waits behind
 * them, and their frames never mix.
 */
export async function exampleGifFromFrames(...args: Parameters<typeof gifFromFrames>): Promise<Still> {
  const lane = new Lane();
  try {
    return await framesToGif(lane)(...args);
  } finally {
    lane.close();
  }
}

/** Stops the animated code being made, if any. */
export const cancelMotion = () => motion.restart();

/**
 * Runs jobs one at a time and reports only the newest result: while a job
 * runs, later jobs replace each other in a one-slot queue, and a result is
 * dropped if a newer job is already waiting. Fast typing never piles up work.
 */
export class Latest<T> {
  private running = false;
  private queued: (() => Promise<T>) | null = null;
  constructor(
    private onResult: (r: T) => void,
    private onError: (e: unknown) => void,
  ) {}

  push(job: () => Promise<T>) {
    if (this.running) this.queued = job;
    else void this.run(job);
  }

  private async run(job: () => Promise<T>) {
    this.running = true;
    try {
      const r = await job();
      if (!this.queued) this.onResult(r);
    } catch (e) {
      if (!this.queued) this.onError(e);
    } finally {
      this.running = false;
      const next = this.queued;
      this.queued = null;
      if (next) void this.run(next);
    }
  }
}

/** The library's error, in words a person can act on. */
export function friendly(e: unknown): string {
  const m = e instanceof Error ? e.message : String(e);
  if (/too long for a QR code/.test(m)) return "That's too much for one code. Shorten it, or link to a page instead.";
  if (/20% brighter/.test(m)) return "These colours are too close to scan. Try a darker dark colour.";
  if (/unreadable image/.test(m)) return "That file isn't a picture this page can read.";
  if (/input too large/.test(m) && /frame/.test(m)) return "This animation is too long. Try a shorter one (under 1000 frames).";
  if (/input too large/.test(m)) return "This picture is too large. Try a smaller one.";
  if (/text must not be empty/.test(m)) return "Type something to put in the code.";
  console.error(e);
  return "Something went wrong making this code.";
}

const fits = new Map<string, Promise<boolean>>();
/**
 * Picture and animated codes use at least `version` (more, finer squares show
 * more of the picture). Returns the version to ask for, or undefined when the
 * text needs a bigger code and the library should pick.
 */
export async function artVersion(text: string, ecLevel: Options["ecLevel"], version = 6): Promise<number | undefined> {
  const key = `${version}|${ecLevel ?? ""}|${text}`;
  if (!fits.has(key)) {
    fits.set(
      key,
      makeStill(text, { version, ecLevel, modulePx: 4 }).then(
        () => true,
        () => false,
      ),
    );
  }
  return (await fits.get(key)!) ? version : undefined;
}
