// The studio's look settings and how they map to the library's options.
import type { Options, Rgba } from "animateqr";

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
  dotRatio: number;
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
  // 0.4 scans in every stress test at the site's three sizes (8, 16, 24 px)
  dotRatio: 0.4,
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
      dotRatio: s.dotRatio,
    };
  }
  if (s.look === "animated") o.repeat = s.loop === "forever" ? undefined : s.loop === "once" ? 0 : 2;
  return o;
}

/** Options for an animated code: the frames are the pictures, so art has none. */
export function animatedOptions(s: Settings): Options {
  // keep the animated default size (Small) when borrowing the Picture options
  const o = toOptions({ ...s, look: "picture", size: effectiveSize(s) }, new Uint8Array());
  delete o.art!.picture;
  o.repeat = s.loop === "forever" ? undefined : s.loop === "once" ? 0 : 2;
  return o;
}
