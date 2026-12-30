import { expect, it } from "vitest";
import { animatedOptions, defaultSettings, downloadFormat, fileSize, isLightCode, scanStatus, shadeFix, toOptions } from "./settings";

it("uses the same safer dots for the preview and GIF while preserving the still default", () => {
  const animated = { ...defaultSettings, look: "animated" as const };
  const picture = new Uint8Array();
  expect(toOptions({ ...defaultSettings, look: "picture" }, picture).art?.dotRatio).toBe(0.4);
  expect(toOptions(animated, picture).art?.dotRatio).toBe(0.55);
  expect(animatedOptions(animated).art?.dotRatio).toBe(0.55);
});

it("starts round dots wider, so they cover as much as square ones", () => {
  const round = { ...defaultSettings, look: "picture" as const, moduleShape: "round" as const };
  const picture = new Uint8Array();
  expect(toOptions(round, picture).art?.dotRatio).toBe(0.45);
  expect(animatedOptions({ ...round, look: "animated" }).art?.dotRatio).toBe(0.62);
  expect(toOptions({ ...round, dotRatio: 0.3 }, picture).art?.dotRatio).toBe(0.3);
});

it("passes both shapes to every look", () => {
  const shapes = { moduleShape: "round" as const, finderShape: "round" as const };
  expect(toOptions({ ...defaultSettings, ...shapes })).toMatchObject(shapes);
  expect(animatedOptions({ ...defaultSettings, ...shapes })).toMatchObject(shapes);
  expect(toOptions(defaultSettings)).toMatchObject({ moduleShape: "square", finderShape: "square" });
});

it("rounds the picture's corners in picture and animated codes", () => {
  const rounded = { ...defaultSettings, look: "picture" as const, pictureCorners: "rounded" as const };
  const picture = new Uint8Array();
  expect(toOptions(rounded, picture).art?.pictureCorners).toBe("rounded");
  expect(animatedOptions({ ...rounded, look: "animated" }).art?.pictureCorners).toBe("rounded");
  expect(toOptions({ ...defaultSettings, look: "picture" }, picture).art?.pictureCorners).toBe("square");
});

it("requests a compact GIF without overriding the selected dot size", () => {
  const options = animatedOptions({ ...defaultSettings, look: "animated", dotRatio: 0.28 });
  expect(options.compactGif).toBe(true);
  expect(options.art?.dotRatio).toBe(0.28);
});

const unreadable = { passed: false, decodedText: null, lowContrast: false };

it("identifies which decoder check failed and which frame", () => {
  const gif = { ...unreadable, checkedFrames: 7, failedAtHalfSize: false };
  expect(scanStatus(gif).label).toMatch(/decode frame 7/i);
  expect(scanStatus({ ...gif, failedAtHalfSize: true }).label).toMatch(/frame 7.*half size/i);
  expect(scanStatus({ ...unreadable, failedAtHalfSize: true }).label).toMatch(/decode.*half size/i);
  expect(scanStatus(unreadable).label).toMatch(/decode/i);
  expect(scanStatus({ ...unreadable, lowContrast: true }).label).toMatch(/contrast/i);
});

it("reports a pass for readable frames even when dots are small", () => {
  const pass = { passed: true, decodedText: "hello", lowContrast: false };
  const gif = { ...pass, checkedFrames: 10, failedAtHalfSize: false };
  expect(scanStatus(gif).warning).toBe(false);
  expect(scanStatus(gif).label).toBe("Decoded all 10 frames");
  expect(scanStatus(pass).warning).toBe(false);
});

it("keeps the displayed size on the correct side of the 10 MB cutoff", () => {
  expect(fileSize(8_310_921)).toBe("8.3 MB");
  expect(fileSize(9_999_999)).toBe("Under 10 MB");
  expect(fileSize(10_000_000)).toBe("10.0 MB");
  expect(fileSize(14_712_725)).toBe("14.7 MB");
});

it("makes the background see-through for plain and picture codes", () => {
  const clear = { ...defaultSettings, clear: true };
  expect(toOptions(clear).light).toEqual([255, 255, 255, 0]);
  expect(toOptions({ ...clear, look: "picture" }, new Uint8Array()).light).toEqual([255, 255, 255, 0]);
  // GIFs keep the light colour
  expect(animatedOptions({ ...clear, look: "animated" }).light).toEqual([255, 255, 255, 255]);
  expect(toOptions({ ...defaultSettings, light: "#fbf6ea" }).light).toEqual([251, 246, 234, 255]);
});

it("saves a clear code as PNG when JPEG is chosen", () => {
  const jpeg = { ...defaultSettings, format: "jpeg" as const };
  expect(downloadFormat({ ...jpeg, clear: true })).toBe("png");
  expect(downloadFormat(jpeg)).toBe("jpeg");
  expect(downloadFormat({ ...jpeg, clear: true, look: "picture" })).toBe("png");
  expect(downloadFormat({ ...jpeg, clear: true, look: "animated" })).toBe("jpeg");
});

it("draws a bright colour on clear as a light code for dark pictures", () => {
  const white = { ...defaultSettings, clear: true, dark: "#ffffff" };
  expect(isLightCode(white)).toBe(true);
  expect(toOptions(white).light).toEqual([0, 0, 0, 0]);
  expect(isLightCode({ ...white, dark: "#14213d" })).toBe(false);
  expect(isLightCode({ ...white, clear: false })).toBe(false);
});

it("keeps a white picture code in colour", () => {
  const white = { ...defaultSettings, look: "picture" as const, clear: true, dark: "#ffffff", mono: true };
  expect(toOptions(white, new Uint8Array()).art?.color).toBe("color");
  expect(toOptions({ ...white, dark: "#000000" }, new Uint8Array()).art?.color).toBe("mono");
});

it("fixes a clear picture code through the picture's brightness", () => {
  const picture = { ...defaultSettings, look: "picture" as const, clear: true };
  // a dark code needs a brighter picture, a white one a darker picture
  expect(shadeFix(picture)).toBe(1.2);
  expect(shadeFix({ ...picture, dark: "#ffffff" })).toBe(0.8);
  expect(shadeFix({ ...picture, dark: "#ffffff", brightness: 0.1 })).toBe(0);
  expect(shadeFix({ ...picture, dark: "#ffffff", brightness: 0 })).toBe(null);
  expect(shadeFix({ ...picture, brightness: 2 })).toBe(null);
  // solid and plain codes keep their usual fixes
  expect(shadeFix({ ...picture, clear: false })).toBe(null);
  expect(shadeFix({ ...picture, look: "plain" })).toBe(null);
});

it("puts the picture in the middle as a logo, unblended", () => {
  const logo = { ...defaultSettings, look: "logo" as const, pictureCorners: "rounded" as const };
  const picture = new Uint8Array([1]);
  const o = toOptions(logo, picture);
  expect(o.logo).toEqual({ picture, size: 0.25, corners: "rounded" });
  expect(o.art).toBeUndefined();
  // the library picks level H and a version with room for it
  expect(o.ecLevel).toBeUndefined();
  expect(toOptions({ ...logo, clear: true }, picture).light).toEqual([255, 255, 255, 0]);
  // no picture yet: a plain code; the other looks have no logo
  expect(toOptions(logo).logo).toBeUndefined();
  expect(toOptions({ ...logo, look: "picture" }, picture).logo).toBeUndefined();
});
