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
// iOS reports the keyboard only once it has finished rising, a beat after the
// field took focus: till then a touch screen counts it as coming, so the bar's
// tools don't unfold and fold straight back (the page itself waits for the report)
let coming = false;
let comingTimer = 0;
const changed = new Set<() => void>();
const notify = () => changed.forEach((f) => f());

// fields that bring up a keyboard: not a colour, file or checkbox input
const editableFocused = () =>
  !!document.activeElement?.matches("input:not([type=color], [type=file], [type=checkbox], [type=radio], [type=range]), textarea, [contenteditable]");

function set(covers: boolean) {
  if (covers) coming = false;
  if (covers === up) return notify();
  up = covers;
  document.documentElement.toggleAttribute("data-keyboard", covers);
  notify();
}

function report() {
  const vv = window.visualViewport!;
  const editable = editableFocused();
  // the height in view with no keyboard: taken whenever no field has focus, or the view grows
  if (!editable || vv.height * vv.scale > full) full = vv.height * vv.scale;
  const covers = keyboardCovers({ editable, visible: vv.height, scale: vv.scale, full });
  // in layout px: a pinch zoom shows less of the page, not a shorter one
  if (covers) document.documentElement.style.setProperty("--keyboard-room", `${Math.round(vv.height * vv.scale)}px`);
  set(covers);
}

// added when the module loads, before any field: a target's listeners run in the order they were added
if (typeof window !== "undefined" && window.visualViewport) {
  full = window.visualViewport.height * window.visualViewport.scale;
  window.visualViewport.addEventListener("resize", report);
  const touch = window.matchMedia("(pointer: coarse)");
  // focus moving between two fields passes through the body: decide once it has landed
  document.addEventListener("focusin", () =>
    requestAnimationFrame(() => {
      if (!editableFocused()) return;
      // a field taken again while the keyboard is still going down: the report sees it still on screen
      report();
      if (up || !touch.matches) return;
      coming = true;
      clearTimeout(comingTimer);
      // no report by then: a hardware keyboard, and none is coming
      comingTimer = window.setTimeout(() => ((coming = false), notify()), 1000);
      notify();
    }),
  );
  // focus left every field: the keyboard is on its way down, so the page needn't wait for its last
  // report to fill the room (and `full` keeps its value: the view is still the short one here)
  document.addEventListener("focusout", () =>
    requestAnimationFrame(() => {
      if (editableFocused()) return;
      coming = false;
      set(false);
    }),
  );
}

/** Whether a software keyboard is up, or on a touch screen about to come up. */
export function useKeyboardUp() {
  return useSyncExternalStore(
    (f) => {
      changed.add(f);
      return () => changed.delete(f);
    },
    () => up || coming,
  );
}
