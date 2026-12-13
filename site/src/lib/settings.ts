// The studio's look settings and how they map to the library's options.
import type { GifScanReport, Options, PreviewScanReport, Rgba, ScanReport } from "animateqr";

export type ScanResult = ScanReport | PreviewScanReport | GifScanReport;

// At 0.52 Apple Vision missed some frames that passed both decoder checks.
export const animatedDots = 0.55;
export const gifBudget = 10_000_000;

export function fileSize(bytes: number) {
  if (bytes < 1_000_000) return `${Math.ceil(bytes / 1000)} kB`;
  // Avoid rounding a successful fit back up to the displayed limit.
  if (bytes < gifBudget && bytes >= gifBudget - 50_000) return "Under 10 MB";
  return `${(bytes / 1_000_000).toFixed(1)} MB`;
}

export function scanStatus(report: ScanResult) {
  const n = "checkedFrames" in report ? report.checkedFrames : null;
  if (report.passed) {
    const label = n === null ? "Decoded" : n === 1 ? "Decoded 1 frame" : `Decoded all ${n} frames`;
    return { warning: false, label };
  }
  if (report.lowContrast) return { warning: true, label: n ? `Low contrast in frame ${n}` : "Low contrast" };
  const frame = n ? ` frame ${n}` : "";
  const size = "failedAtHalfSize" in report && report.failedAtHalfSize ? " at half size" : "";
  return { warning: true, label: `Can't decode${frame}${size}` };
}

export type Look = "plain" | "picture" | "animated";
export type Size = "S" | "M" | "L";
export type Format = "png" | "svg" | "jpeg";
export type Ec = "" | "L" | "M" | "Q" | "H";

export type Settings = {
  look: Look;
  dark: string;
  light: string;
  /** null: Medium for still codes, Small for animated ones. */
  size: Size | null;
  /** null keeps the look's default until the user moves the slider. */
  dotRatio: number | null;
  contrast: number;
  brightness: number;
  mono: boolean;
  ec: Ec;
  quietZone: number;
  fit: "cover" | "contain";
  loop: "forever" | "once" | "thrice";
  fps: number;
  seconds: number;
  format: Format;
};

export const defaultSettings: Settings = {
  look: "plain",
  dark: "#000000",
  light: "#ffffff",
  size: null,
  dotRatio: null,
  contrast: 1,
  brightness: 1,
  mono: false,
  ec: "",
  quietZone: 4,
  fit: "cover",
  loop: "forever",
  fps: 10,
  seconds: 10,
  format: "png",
};

export const sizePx: Record<Size, number> = { S: 8, M: 16, L: 24 };
export const sizeLabel: Record<Size, string> = { S: "Small", M: "Medium", L: "Large" };
export const effectiveSize = (s: Settings): Size => s.size ?? (s.look === "animated" ? "S" : "M");
export const effectiveDots = (s: Settings) => s.dotRatio ?? (s.look === "animated" ? animatedDots : 0.4);

/** Light colour always clearly brighter than the dark one: the library refuses the rest. */
export const presets = [
  { name: "Classic", dark: "#000000", light: "#ffffff" },
  { name: "Navy", dark: "#14213d", light: "#fbf6ea" },
  { name: "Forest", dark: "#1b4332", light: "#e8f6ee" },
  { name: "Plum", dark: "#4a1942", light: "#fdecef" },
  { name: "Charcoal", dark: "#2b2b2b", light: "#efe6d8" },
];

export function rgba(hex: string): Rgba {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255, 255];
}

/** Library options for these settings. Without a picture the code is plain. */
export function toOptions(s: Settings, picture?: Uint8Array): Options {
  const o: Options = {
    modulePx: sizePx[effectiveSize(s)],
    quietZone: s.quietZone,
    dark: rgba(s.dark),
    light: rgba(s.light),
  };
  if (s.ec) o.ecLevel = s.ec;
  if (s.look !== "plain" && picture) {
    o.art = {
      picture,
      fit: s.fit,
      contrast: s.contrast,
      brightness: s.brightness,
      color: s.mono ? "mono" : "color",
      dotRatio: effectiveDots(s),
    };
  }
  if (s.look === "animated") o.repeat = s.loop === "forever" ? undefined : s.loop === "once" ? 0 : 2;
  return o;
}

/** Options for an animated code: the frames are the pictures, so art has none. */
export function animatedOptions(s: Settings): Options {
  const o = toOptions({ ...s, look: "animated" }, new Uint8Array());
  delete o.art!.picture;
  o.compactGif = true;
  return o;
}
