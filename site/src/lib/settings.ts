// The studio's look settings and how they map to the library's options.
import type { GifScanReport, Options, PreviewScanReport, Rgba, ScanReport } from "animateqr";

export type ScanResult = ScanReport | PreviewScanReport | GifScanReport;

export type Shape = "square" | "round";
export type FinderShape = Shape | "rounded";

/**
 * The dot width a look starts with. Animated squares need 0.55: at 0.52 Apple
 * Vision missed some frames that passed both decoder checks. Round dots are
 * wider, to cover as much of the module as the square ones do.
 */
export const defaultDots = (shape: Shape, animated: boolean) =>
  shape === "round" ? (animated ? 0.62 : 0.45) : animated ? 0.55 : 0.4;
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

export type Look = "plain" | "logo" | "picture" | "animated";
export type Size = "S" | "M" | "L";
export type Format = "png" | "svg" | "jpeg";
export type Ec = "" | "L" | "M" | "Q" | "H";

export type Settings = {
  look: Look;
  dark: string;
  light: string;
  /** See-through background for plain codes; `light` is kept for when it's turned off. */
  clear: boolean;
  /** null: Medium for still codes, Small for animated ones. */
  size: Size | null;
  /** null keeps the look's default until the user moves the slider. */
  dotRatio: number | null;
  /** Side of the logo, as a share of the code's. */
  logoSize: number;
  /** Modules of a plain code, dots of the others. */
  moduleShape: Shape;
  finderShape: FinderShape;
  /** Corners of a blended picture, or of a logo. */
  pictureCorners: "square" | "rounded";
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
  clear: false,
  size: null,
  dotRatio: null,
  logoSize: 0.25,
  moduleShape: "square",
  finderShape: "square",
  pictureCorners: "square",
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
export const effectiveDots = (s: Settings) => s.dotRatio ?? defaultDots(s.moduleShape, s.look === "animated");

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

/** Looks that blend a picture in, so with dots and picture settings. */
export const isBlended = (s: Settings) => s.look === "picture" || s.look === "animated";

/**
 * Still codes can have a clear background (a picture shows through
 * the clear light modules); animated ones can't, as GIFs need opaque colours.
 */
export const isClear = (s: Settings) => s.clear && s.look !== "animated";

/** JPEG has no transparency, so a clear code is saved as PNG. */
export const downloadFormat = (s: Settings): Format => (isClear(s) && s.format === "jpeg" ? "png" : s.format);

/** BT.601 brightness of a #rrggbb colour, 0..255, as the library measures it. */
export function brightness(hex: string) {
  const [r, g, b] = rgba(hex);
  return (r * 299 + g * 587 + b * 114) / 1000;
}

/** A clear code drawn in a bright colour: a light code, for dark pictures. */
export const isLightCode = (s: Settings) => isClear(s) && brightness(s.dark) >= 128;

/**
 * The picture brightness that should help a clear picture code scan, or null.
 * Its clear modules draw nothing, so the picture must supply them and bigger
 * dots don't help: a white code needs a darker picture, a dark code a brighter
 * one. Null for other codes and once the brightness is at its end.
 */
export function shadeFix(s: Settings): number | null {
  if (!isClear(s) || s.look !== "picture") return null;
  const darker = isLightCode(s);
  if (darker ? s.brightness <= 0 : s.brightness >= 2) return null;
  const next = Math.round((s.brightness + (darker ? -0.2 : 0.2)) * 100) / 100;
  return Math.min(2, Math.max(0, next));
}

/** Library options for these settings. Without a picture the code is plain. */
export function toOptions(s: Settings, picture?: Uint8Array): Options {
  const o: Options = {
    modulePx: sizePx[effectiveSize(s)],
    quietZone: s.quietZone,
    moduleShape: s.moduleShape,
    finderShape: s.finderShape,
    dark: rgba(s.dark),
    // clear white under a dark code and clear black under a light one, so an
    // app that ignores transparency still shows a code that reads
    light: isClear(s) ? (isLightCode(s) ? [0, 0, 0, 0] : [255, 255, 255, 0]) : rgba(s.light),
  };
  if (s.ec) o.ecLevel = s.ec;
  if (s.look === "logo" && picture) {
    o.logo = { picture, size: s.logoSize, corners: s.pictureCorners };
  }
  if (isBlended(s) && picture) {
    o.art = {
      picture,
      fit: s.fit,
      contrast: s.contrast,
      brightness: s.brightness,
      // in black and white a white code would turn the picture into its negative
      color: s.mono && !isLightCode(s) ? "mono" : "color",
      dotRatio: effectiveDots(s),
      pictureCorners: s.pictureCorners,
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
