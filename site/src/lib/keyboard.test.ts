import { describe, expect, it } from "vitest";
import { keyboardCovers } from "./keyboard";

// measured on an iPhone 17 simulator: 714 px in view, 411 px with the keyboard up
const phone = { editable: true, visible: 411, scale: 1, full: 714 };

describe("keyboardCovers", () => {
  it("sees the keyboard up while a field has focus", () => expect(keyboardCovers(phone)).toBe(true));
  it("ignores a short view when nothing editable has focus", () => expect(keyboardCovers({ ...phone, editable: false })).toBe(false));
  it("ignores the keyboard hidden with the field still focused", () => expect(keyboardCovers({ ...phone, visible: 714 })).toBe(false));
  it("ignores a toolbar's worth of difference", () => expect(keyboardCovers({ ...phone, visible: 650 })).toBe(false));
  it("ignores pinch zoom: the view is short only because it is magnified", () =>
    expect(keyboardCovers({ ...phone, visible: 714 / 2, scale: 2 })).toBe(false));
});
