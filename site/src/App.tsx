import { type CSSProperties, type ClipboardEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, MotionConfig, motion } from "motion/react";
import { Button } from "@astryxdesign/core/Button";
import { useToast } from "@astryxdesign/core/Toast";
import { type Content, emptyContent, encode, looksLikeLink, slug } from "./lib/content";
import {
  Cancelled,
  Latest,
  artVersion,
  type Still,
  cancelMotion,
  checkImage,
  friendly,
  fitAnimation,
  gifFromFrames,
  gifFromGif,
  makeStill,
  makeSvg,
} from "./lib/engine";
import { EXAMPLE_TEXT, type Example, emojiFile, exampleMedia, examples, previewPath, previewModulePx } from "./lib/examples";
import { type Media, MediaError, readMedia } from "./lib/media";
import { type Settings, animatedOptions, defaultDots, defaultSettings, downloadFormat, effectiveDots, gifBudget, isLightCode, scanStatus, shadeFix, toOptions } from "./lib/settings";
import { spring } from "./components/Controls";
import { type ExampleCode, Intro } from "./components/Landing";
import { About, GitHubLink, TopBar } from "./components/Sections";
import { type Note, type Sticker, Stickers } from "./components/Stickers";
import { Dock, Download, type Fix, type GifState, type Shown, Stage, canShareFiles } from "./components/Studio";

const exampleCodes: ExampleCode[] = examples.map((example) => ({
  example, url: previewPath(example), modulePx: previewModulePx(example),
}));

type Say = { text: string; action?: { label: string; run: () => void } };
const idleGif: GifState = { phase: "idle", done: 0, total: 0 };

/** Brings the studio into view and puts the cursor in its first field. */
/** Puts the cursor in the composer; `select` so typing replaces an example's link. */
function focusComposer(select = false) {
  requestAnimationFrame(() => {
    const el = document.querySelector<HTMLInputElement | HTMLTextAreaElement>(".composer input, .composer textarea");
    el?.focus();
    if (select) el?.select();
  });
}

/** Pixel width of a PNG (IHDR) or GIF (logical screen) file. */
function sideOf(bytes: Uint8Array): number {
  if (bytes[0] === 0x47) return bytes[6] | (bytes[7] << 8);
  return new DataView(bytes.buffer, bytes.byteOffset).getUint32(16);
}

const blobUrl = (bytes: Uint8Array, type: string) => URL.createObjectURL(new Blob([bytes as BlobPart], { type }));
/** Revoked a little later, so an image still on screen never loses its source. */
const retire = (url?: string) => url && setTimeout(() => URL.revokeObjectURL(url), 2000);

export default function App() {
  const [content, setContent] = useState<Content>(emptyContent);
  const [settings, setSettings] = useState<Settings>(defaultSettings);
  const [media, setMedia] = useState<Media | null>(null);
  const [still, setStill] = useState<Shown | null>(null);
  const [anim, setAnim] = useState<Shown | null>(null);
  const [fitted, setFitted] = useState<Shown | null>(null);
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [gif, setGif] = useState<GifState>(idleGif);
  const [dragging, setDragging] = useState(false);
  const [about, setAbout] = useState(false);
  // bumped to make the GIF again after Cancel
  const [gifRun, setGifRun] = useState(0);
  // the picture's average colour: the page takes a soft tint of it
  const [ambient, setAmbient] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    if (media) averageColour(media.thumb).then((c) => live && setAmbient(c), () => live && setAmbient(null));
    else setAmbient(null);
    return () => {
      live = false;
    };
  }, [media]);
  const [busy, setBusy] = useState(false);
  const fileInput = useRef<HTMLInputElement>(null);
  /** Bumped when the next code should arrive with the wave. */
  const waveToken = useRef(0);
  const shownToken = useRef(-1);
  const building = useRef(false);

  const text = useMemo(() => encode(content), [content]);
  const set = useCallback((patch: Partial<Settings>) => setSettings((s) => ({ ...s, ...patch })), []);
  const showToast = useToast();
  const say = useCallback(
    ({ text, action }: Say) => {
      const dismiss: () => void = showToast({
        body: text,
        uniqueID: "say",
        autoHideDuration: action ? 5000 : 2500,
        endContent: action && (
          <Button
            label={action.label}
            variant="ghost"
            size="sm"
            onClick={() => {
              action.run();
              dismiss();
            }}
          />
        ),
      });
    },
    [showToast],
  );

  // ---------- still codes: every change, newest wins ----------
  const lane = useMemo(
    () =>
      new Latest<{ r: Still; token: number; modulePx: number }>(
        ({ r, token, modulePx }) => {
          setChecking(false);
          setError(null);
          const url = blobUrl(r.bytes, "image/png");
          const wave = token !== shownToken.current;
          shownToken.current = token;
          setStill((prev) => {
            retire(prev?.url);
            return { url, bytes: r.bytes, report: r.report, modulePx, side: sideOf(r.bytes), kind: "still", wave };
          });
        },
        (e) => {
          setChecking(false);
          setError(friendly(e));
        },
      ),
    [],
  );

  const picture = settings.look === "plain" ? undefined : media?.picture;
  const stillOptions = useMemo(
    () => toOptions(settings, picture),
    // format, loop, fps and length don't change the still code
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [settings.look, settings.dark, settings.light, settings.clear, settings.size, settings.dotRatio, settings.moduleShape, settings.finderShape, settings.pictureCorners, settings.logoSize, settings.contrast, settings.brightness, settings.mono, settings.ec, settings.quietZone, settings.fit, picture],
  );

  // the first code after an empty field rises with the wave
  const hadText = useRef(false);
  useEffect(() => {
    if (text === null) {
      hadText.current = false;
      return;
    }
    if (!hadText.current) {
      hadText.current = true;
      waveToken.current++;
    }
    const token = waveToken.current;
    setChecking(true);
    lane.push(async () => ({
      r: await makeStill(text, stillOptions.art ? { ...stillOptions, version: await artVersion(text, stillOptions.ecLevel) } : stillOptions),
      token,
      modulePx: stillOptions.modulePx!,
    }));
  }, [text, stillOptions, lane]);

  // ---------- animated codes: once the inputs settle ----------
  const animatedMedia = settings.look === "animated" && media && media.kind !== "image" ? media : null;
  // settings only: the picture is tracked through animatedMedia (stringifying
  // its bytes cost ~300 ms per render with a photo)
  const gifKey = JSON.stringify({ ...settings, format: undefined });
  useEffect(() => {
    setAnim((prev) => (retire(prev?.url), null));
    setFitted((prev) => (retire(prev?.url), null));
    if (text === null || !animatedMedia) {
      setGif(idleGif);
      return;
    }
    setGif({ phase: "waiting", done: 0, total: 0 });
    let live = true;
    const timer = setTimeout(async () => {
      building.current = true;
      try {
        const base = animatedOptions(settings);
        const opts = { ...base, version: await artVersion(text, base.ecLevel) };
        let r: Still;
        if (animatedMedia.kind === "gif") {
          setGif({ phase: "building", done: 0, total: 0 });
          r = await gifFromGif(text, opts, animatedMedia.gif);
        } else {
          const f = animatedMedia.source.frames(settings.fps, settings.seconds);
          setGif({ phase: "building", done: 0, total: f.total });
          r = await gifFromFrames(text, opts, f.iter, f.total, f.delayMs, (done, total) => live && setGif({ phase: "building", done, total }));
        }
        if (!live) return;
        setAnim({
          url: blobUrl(r.bytes, "image/gif"),
          bytes: r.bytes,
          report: r.report,
          modulePx: opts.modulePx!,
          side: sideOf(r.bytes),
          kind: "gif",
          wave: false,
        });
        setGif({ phase: "ready", done: 0, total: 0 });
      } catch (e) {
        if (!live || e instanceof Cancelled) return;
        setGif({ phase: "error", done: 0, total: 0 });
        setError(e instanceof MediaError ? e.message : friendly(e));
      } finally {
        building.current = false;
      }
    }, 600);
    return () => {
      live = false;
      clearTimeout(timer);
      if (building.current) cancelMotion();
    };
    // settings are captured through gifKey
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [text, animatedMedia, gifKey, gifRun]);

  const cancelGif = () => {
    cancelMotion();
    building.current = false;
    if (gif.phase === "fitting") {
      setGif({ ...idleGif, phase: "ready" });
      return;
    }
    setGif({ phase: "idle", done: 0, total: 0 });
    say({ text: "Stopped, showing the first frame" });
  };

  const toggleFit = async () => {
    if (!anim || !text || gif.phase !== "ready") return;
    if (fitted) {
      retire(fitted.url);
      setFitted(null);
      return;
    }
    building.current = true;
    setGif({ ...idleGif, phase: "fitting" });
    try {
      const { bytes, report } = await fitAnimation(text, anim.bytes, gifBudget - 1);
      setFitted({ ...anim, bytes, report, url: blobUrl(bytes, "image/gif") });
    } catch (e) {
      if (e instanceof Cancelled) return;
      say({ text: "Couldn't fit this GIF under 10 MB. Try a smaller size." });
    } finally {
      building.current = false;
    }
    setGif({ ...idleGif, phase: "ready" });
  };

  const shown = animatedMedia && anim ? (fitted ?? anim) : still;

  // ---------- examples and starting over ----------
  const startFromExample = async (e: Example) => {
    let m: Media;
    try {
      m = await exampleMedia(e);
    } catch {
      say({ text: "Couldn’t load that example. Try again." });
      return;
    }
    setMedia(m);
    setSettings({ ...defaultSettings, look: m.kind === "image" ? "picture" : "animated", dark: e.dark, light: "#ffffff" });
    // the example's own link, selected: the code shows at once, typing replaces it
    setContent({ ...emptyContent, link: EXAMPLE_TEXT });
    focusComposer(true);
  };

  // a sticker becomes the code's picture (a moving one, an animated code); on an empty page it
  // brings the example link along, selected, like the examples do
  const pickSticker = async (s: Sticker) => {
    const file = await emojiFile(s.id, s.label);
    const fresh = content.type === "link" && !content.link;
    if (fresh) setContent({ ...emptyContent, link: EXAMPLE_TEXT });
    await takeFile(file);
    if (fresh) focusComposer(true);
  };
  // a label switches to its type, bringing its sample only if that type is
  // still empty, so nothing typed is lost; selected so typing replaces it
  const pickNote = (n: Note) => {
    setContent((c) => {
      const next = { ...c, type: n.type };
      return encode(next) === null ? { ...next, ...n.fill } : next;
    });
    focusComposer(true);
  };
  const started = text !== null || media !== null;
  const startOver = () => {
    const snapshot = { content, settings, media };
    setContent(emptyContent);
    setSettings(defaultSettings);
    setMedia(null);
    setStill((p) => (retire(p?.url), null));
    setError(null);
    say({
      text: "Started over",
      action: {
        label: "Undo",
        run: () => {
          setContent(snapshot.content);
          setSettings(snapshot.settings);
          setMedia(snapshot.media);
        },
      },
    });
  };

  // ---------- files ----------
  const takeFile = useCallback(
    async (file: File) => {
      try {
        const m = await readMedia(file);
        setMedia(m);
        // a logo stays one when its picture is replaced
        setSettings((s) => (s.look === "logo" ? s : { ...s, look: m.kind === "image" ? "picture" : "animated" }));
        waveToken.current++;
        focusComposer();
      } catch (e) {
        say({ text: e instanceof MediaError ? e.message : friendly(e) });
      }
    },
    [say],
  );

  useEffect(() => {
    let depth = 0;
    const has = (e: DragEvent) => !!e.dataTransfer?.types.includes("Files");
    const enter = (e: DragEvent) => has(e) && (depth++, setDragging(true));
    const leave = (e: DragEvent) => has(e) && --depth <= 0 && ((depth = 0), setDragging(false));
    const over = (e: DragEvent) => has(e) && e.preventDefault();
    const drop = (e: DragEvent) => {
      if (!has(e)) return;
      e.preventDefault();
      depth = 0;
      setDragging(false);
      const f = e.dataTransfer!.files[0];
      if (f) void takeFile(f);
    };
    window.addEventListener("dragenter", enter);
    window.addEventListener("dragleave", leave);
    window.addEventListener("dragover", over);
    window.addEventListener("drop", drop);
    return () => {
      window.removeEventListener("dragenter", enter);
      window.removeEventListener("dragleave", leave);
      window.removeEventListener("dragover", over);
      window.removeEventListener("drop", drop);
    };
  }, [takeFile]);

  const onPaste = (e: ClipboardEvent<HTMLElement>) => {
    const pasted = e.clipboardData.getData("text");
    if (!pasted.trim() || looksLikeLink(pasted)) return;
    e.preventDefault();
    setContent((c) => ({ ...c, type: "text", text: pasted }));
    say({ text: "Switched to Text", action: { label: "Undo", run: () => setContent((c) => ({ ...c, type: "link", link: pasted })) } });
  };

  // ---------- fixes, download, copy ----------
  const onFix = (fix: Fix) => {
    if (fix === "contrast") set({ dark: defaultSettings.dark, light: defaultSettings.light });
    if (fix === "dots") {
      const ratio = effectiveDots(settings);
      const step = Math.min(1, Math.round((ratio + 0.1) * 100) / 100);
      const safe = defaultDots(settings.moduleShape, true);
      set({ dotRatio: animatedMedia && ratio < safe ? safe : step });
    }
    if (fix === "logo") set({ logoSize: Math.max(0.1, Math.round((settings.logoSize - 0.05) * 100) / 100) });
    if (fix === "ec") set({ ec: settings.ec === "" || settings.ec === "L" ? "M" : settings.ec === "M" ? "Q" : "H" });
    // a white code needs a darker colour on a solid background
    if (fix === "solid") set({ clear: false, ...(isLightCode(settings) ? { dark: defaultSettings.dark } : {}) });
    if (fix === "shade") {
      const brightness = shadeFix(settings);
      if (brightness !== null) set({ brightness });
    }
  };

  const save = async (file: File) => {
    if (canShareFiles && navigator.canShare?.({ files: [file] })) {
      await navigator.share({ files: [file] }).catch(() => {});
      return;
    }
    const a = document.createElement("a");
    a.href = URL.createObjectURL(file);
    a.download = file.name;
    a.click();
    retire(a.href);
  };

  const download = async () => {
    if (!shown || text === null) return;
    const name = `qr-${slug(content)}`;
    setBusy(true);
    try {
      if (shown.kind === "gif") return await save(new File([shown.bytes as BlobPart], `${name}.gif`, { type: "image/gif" }));
      const format = downloadFormat(settings);
      if (format === "png") return await save(new File([shown.bytes as BlobPart], `${name}.png`, { type: "image/png" }));
      if (format === "jpeg") {
        const r = await makeStill(text, stillOptions, "jpeg", 92);
        if (!r.report.passed) say({ text: "Saved, but this JPEG might not scan" });
        return await save(new File([r.bytes as BlobPart], `${name}.jpg`, { type: "image/jpeg" }));
      }
      const svg = await makeSvg(text, stillOptions);
      const report = await checkImage(await rasterise(svg), text);
      if (!report.passed) say({ text: "Saved, but this SVG might not scan" });
      await save(new File([svg], `${name}.svg`, { type: "image/svg+xml" }));
    } catch (e) {
      say({ text: friendly(e) });
    } finally {
      setBusy(false);
    }
  };

  const copy = async (): Promise<boolean> => {
    if (!shown) return false;
    try {
      await navigator.clipboard.write([new ClipboardItem({ "image/png": new Blob([shown.bytes as BlobPart], { type: "image/png" }) })]);
      return true;
    } catch {
      say({ text: "This browser can't copy images, use Download" });
      return false;
    }
  };

  const making = gif.phase === "building" || gif.phase === "waiting";
  const status = () => {
    if (text === null) return "";
    if (error) return error;
    if (gif.phase === "fitting") return "Reducing GIF size and checking frames.";
    if (!checking && shown && !shown.report.passed) return scanStatus(shown.report).label;
    if (making) return gif.total > 0 && gif.done === gif.total ? "Checking frames." : "Making the animated code.";
    if (checking) return "Checking";
    return shown ? scanStatus(shown.report).label : "";
  };

  const studio = {
    content,
    setContent,
    text,
    settings,
    set,
    media,
    onPick: () => fileInput.current?.click(),
    onRemoveMedia: () => (setMedia(null), set({ look: "plain" })),
    onPaste,
    shown,
    checking,
    error,
    gif,
    onCancelGif: cancelGif,
    originalSize: fitted ? anim?.bytes.length : undefined,
    onToggleFit: () => void toggleFit(),
    onDownload: () => void download(),
    onCopy: copy,
    onFix,
    dragging,
    busy,
  };
  return (
    <MotionConfig reducedMotion="user" transition={spring}>
      <div
        className="app"
        style={
          {
            "--ambient": ambient ?? settings.dark,
            // a picture tints the page; a plain code only when its colour has a hue
            "--ambient-mix": ambient ? "26%" : hasHue(settings.dark) ? "6%" : "0%",
            // the code's dark colour leads the interface, when white reads on it
            ...(readsWhiteOn(settings.dark) ? { "--code-ink": settings.dark } : {}),
          } as CSSProperties
        }
      >
        <Stickers onPick={(s) => void pickSticker(s)} onNote={pickNote} />
        <TopBar>
          {started && <Button label="Start over" variant="ghost" size="sm" onClick={startOver} />}
          <Button label="About" variant="ghost" size="sm" onClick={() => setAbout(true)} />
          <GitHubLink />
          {started && <Download {...studio} onCopied={() => say({ text: "Copied" })} onRebuild={() => setGifRun((n) => n + 1)} />}
        </TopBar>
        {/* the page is the tool: the examples until there is a code, then the code */}
        <main className="stage">
          {/* entrances run on first load too: the page arrives the way it returns after Start over */}
          <AnimatePresence mode="wait">
            {started ? (
              <motion.div key="code" className="stage-in" initial={{ opacity: 0, scale: 0.96 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.96 }}>
                <Stage {...studio} />
              </motion.div>
            ) : (
              <motion.div key="intro" className="stage-in" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0, scale: 0.96 }}>
                <Intro examples={exampleCodes} onExample={(e) => void startFromExample(e)} />
              </motion.div>
            )}
          </AnimatePresence>
        </main>
        <Dock {...studio} />
      </div>
      <About isOpen={about} onOpenChange={setAbout} />
      <input
        ref={fileInput}
        type="file"
        accept="image/*,video/*"
        hidden
        onChange={(e) => {
          const f = e.target.files?.[0];
          e.target.value = "";
          if (f) void takeFile(f);
        }}
      />
      <div className="sr-only" aria-live="polite">
        {status()}
      </div>
    </MotionConfig>
  );
}

/** A picture's colour, from a 16 × 16 copy of it: an average weighted by how
 * vivid each pixel is, so the yellow of a record wins over its black. */
async function averageColour(src: string): Promise<string> {
  const img = new Image();
  img.src = src;
  await img.decode();
  const c = document.createElement("canvas");
  c.width = c.height = 16;
  const g = c.getContext("2d")!;
  g.drawImage(img, 0, 0, 16, 16);
  const d = g.getImageData(0, 0, 16, 16).data;
  const sum = [0, 0, 0];
  let total = 0;
  for (let i = 0; i < d.length; i += 4) {
    const chroma = Math.max(d[i], d[i + 1], d[i + 2]) - Math.min(d[i], d[i + 1], d[i + 2]);
    const w = (chroma * chroma + 1) * (d[i + 3] / 255);
    for (let k = 0; k < 3; k++) sum[k] += d[i + k] * w;
    total += w;
  }
  return total ? `rgb(${sum.map((v) => Math.round(v / total)).join(" ")})` : "rgb(255 255 255)";
}

/** True when a #rrggbb colour is more than a grey: black and charcoal don't tint the page. */
function hasHue(hex: string): boolean {
  const m = /^#([0-9a-f]{6})$/i.exec(hex);
  if (!m) return false;
  const c = [0, 2, 4].map((i) => parseInt(m[1].slice(i, i + 2), 16));
  return Math.max(...c) - Math.min(...c) > 24;
}

/** True when white text has at least 4.5:1 contrast on this #rrggbb colour. */
export function readsWhiteOn(hex: string): boolean {
  const m = /^#([0-9a-f]{6})$/i.exec(hex);
  if (!m) return false;
  const lin = [0, 2, 4].map((i) => {
    const c = parseInt(m[1].slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  const lum = 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
  return 1.05 / (lum + 0.05) >= 4.5;
}

/** Draws an SVG at its own size and returns it as PNG bytes, for the scan check. */
async function rasterise(svg: string): Promise<Uint8Array> {
  const url = URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
  try {
    const img = new Image();
    img.src = url;
    await img.decode();
    const c = document.createElement("canvas");
    c.width = img.naturalWidth;
    c.height = img.naturalHeight;
    c.getContext("2d")!.drawImage(img, 0, 0);
    const blob = await new Promise<Blob | null>((r) => c.toBlob(r, "image/png"));
    return new Uint8Array(await blob!.arrayBuffer());
  } finally {
    URL.revokeObjectURL(url);
  }
}
