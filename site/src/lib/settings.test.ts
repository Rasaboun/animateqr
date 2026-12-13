import { expect, it } from "vitest";
import { animatedOptions, defaultSettings, fileSize, scanStatus, toOptions } from "./settings";

it("uses the same safer dots for the preview and GIF while preserving the still default", () => {
  const animated = { ...defaultSettings, look: "animated" as const };
  const picture = new Uint8Array();
  expect(toOptions({ ...defaultSettings, look: "picture" }, picture).art?.dotRatio).toBe(0.4);
  expect(toOptions(animated, picture).art?.dotRatio).toBe(0.55);
  expect(animatedOptions(animated).art?.dotRatio).toBe(0.55);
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
