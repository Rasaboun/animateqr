// Runs every animateqr call off the main thread, so the page never freezes.
// Each still or GIF result is scan-checked here before the reply, so a code
// and its report always arrive together.
import init, { GifBuilder, check, checkGif, checkPreview, fitGif, generate, generateGif, generateSvg } from "animateqr";
import type { Options, ScanReport } from "animateqr";
import type { ScanResult } from "./settings";

export type Request =
  | { id: number; kind: "png" | "jpeg"; text: string; options: Options; quality?: number }
  | { id: number; kind: "svg"; text: string; options: Options }
  | { id: number; kind: "check"; text: string; image: Uint8Array }
  | { id: number; kind: "gifFromGif"; text: string; options: Options; gif: Uint8Array }
  | { id: number; kind: "fitGif"; text: string; gif: Uint8Array; maxBytes: number }
  | { id: number; kind: "framesStart"; text: string; options: Options; total: number }
  | { id: number; kind: "frame"; rgba: Uint8ClampedArray; width: number; height: number; delayMs: number; done: number; total: number }
  | { id: number; kind: "framesFinish"; text: string };

export type Reply =
  | { id: number; bytes: Uint8Array; report: ScanResult }
  | { id: number; svg: string }
  | { id: number; report: ScanReport }
  | { id: number; progress: { done: number; total: number } }
  | { id: number; ok: true }
  | { id: number; error: string };

const scope = self as unknown as {
  onmessage: (e: MessageEvent<Request>) => void;
  postMessage: (m: Reply, transfer?: Transferable[]) => void;
};
const ready = init();
let builder: GifBuilder | null = null;

async function handle(m: Request): Promise<Reply> {
  switch (m.kind) {
    case "png":
    case "jpeg": {
      const bytes = await generate(m.text, m.options, m.kind, m.quality);
      const report = m.options.art ? await checkPreview(bytes, m.text) : await check(bytes, m.text);
      return { id: m.id, bytes, report };
    }
    case "svg":
      return { id: m.id, svg: await generateSvg(m.text, m.options) };
    case "check":
      return { id: m.id, report: await check(m.image, m.text) };
    case "gifFromGif": {
      const bytes = await generateGif(m.text, m.options, m.gif);
      return { id: m.id, bytes, report: await checkGif(bytes, m.text) };
    }
    case "fitGif": {
      const bytes = await fitGif(m.gif, m.maxBytes);
      return { id: m.id, bytes, report: await checkGif(bytes, m.text) };
    }
    case "framesStart":
      builder?.free();
      builder = await GifBuilder.create(m.text, m.options);
      return { id: m.id, ok: true };
    case "frame":
      if (!builder) throw "no animation in progress";
      await builder.pushFrame(m.rgba, m.width, m.height, m.delayMs);
      return { id: m.id, progress: { done: m.done, total: m.total } };
    case "framesFinish": {
      if (!builder) throw "no animation in progress";
      const bytes = await builder.finish();
      builder.free();
      builder = null;
      return { id: m.id, bytes, report: await checkGif(bytes, m.text) };
    }
  }
}

scope.onmessage = async (e) => {
  await ready;
  try {
    const reply = await handle(e.data);
    scope.postMessage(reply, "bytes" in reply ? [reply.bytes.buffer] : []);
  } catch (err) {
    scope.postMessage({ id: e.data.id, error: String(err) });
  }
};
