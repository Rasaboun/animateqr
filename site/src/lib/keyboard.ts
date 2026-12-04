import { useSyncExternalStore } from "react";

/**
 * Whether a software keyboard covers the page: something editable has focus and
 * the part of the page in view (unzoomed) is far shorter than with no field
 * focused (`full`). Phones shrink only the visual viewport for the keyboard, so
 * layout units (svh, dvh) never see it, and the layout viewport's own height
 * is no reference either: iOS shrinks it at times, and restores it later
 * without an event.
 */
export function keyboardCovers({ editable, visible, scale, full }: { editable: boolean; visible: number; scale: number; full: number }) {
  // a keyboard is 200 px tall or more; a toolbar or a find bar is far less
  return editable && full - visible * scale > 150;
}

// While a keyboard is up the page fits what is still in view (app.css, from
// `data-keyboard` and `--keyboard-room` on the root). The fit is set here, in
// the keyboard's own viewport report and ahead of Astryx's text fields, which
// hear the same report and scroll the page to reveal themselves: they then find
// themselves in view and leave the page where it is. Set one React render
// later, the fit lost that race and the reveal scrolled the fitted page away.
let up = false;
let full = 0;
const changed = new Set<() => void>();

function report() {
  const vv = window.visualViewport!;
  const root = document.documentElement;
  // fields that bring up a keyboard: not a colour, file or checkbox input
  const editable = !!document.activeElement?.matches("input:not([type=color], [type=file], [type=checkbox], [type=radio], [type=range]), textarea, [contenteditable]");
  // the height in view with no keyboard: taken whenever no field has focus, or the view grows
  if (!editable || vv.height * vv.scale > full) full = vv.height * vv.scale;
  const covers = keyboardCovers({ editable, visible: vv.height, scale: vv.scale, full });
  // in layout px: a pinch zoom shows less of the page, not a shorter one
  if (covers) root.style.setProperty("--keyboard-room", `${Math.round(vv.height * vv.scale)}px`);
  if (covers === up) return;
  up = covers;
  root.toggleAttribute("data-keyboard", covers);
  for (const f of changed) f();
}

// added when the module loads, before any field: a target's listeners run in the order they were added
if (typeof window !== "undefined" && window.visualViewport) {
  full = window.visualViewport.height * window.visualViewport.scale;
  window.visualViewport.addEventListener("resize", report);
}

/** Whether a software keyboard is up. */
export function useKeyboardUp() {
  return useSyncExternalStore(
    (f) => {
      changed.add(f);
      return () => changed.delete(f);
    },
    () => up,
  );
}
