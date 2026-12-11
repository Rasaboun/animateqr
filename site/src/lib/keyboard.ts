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
// hear the same report and scroll the page to reveal a field the keyboard would
// cover: they then find theirs in view and leave the page where it is. Set one
// React render later, the fit lost that race and the reveal scrolled the fitted
// page away. The report comes as the keyboard starts up: the bar and the code
// glide from where they were drawn, alongside it.
let up = false;
let full = 0;
// iOS reports the keyboard as it starts up, a beat (about 0.1 s) after the
// field took focus: from the focus on, a touch screen counts it as coming, so the
// bar's tools don't start to unfold under it (the page itself waits for the report)
let coming = false;
let comingTimer = 0;
const changed = new Set<() => void>();
const notify = () => changed.forEach((f) => f());

// fields that bring up a keyboard: not a colour, file or checkbox input
const editableFocused = () =>
  !!document.activeElement?.matches("input:not([type=color], [type=file], [type=checkbox], [type=radio], [type=range]), textarea, [contenteditable]");

// near the iOS keyboard's own rise, so the bar and the code travel with it
const GLIDE = { duration: 350, easing: "cubic-bezier(0.32, 0.72, 0, 1)" };
let glides: Animation[] = [];
let frame = 0;

function set(covers: boolean) {
  if (covers) coming = false;
  if (covers === up) return notify();
  up = covers;
  const root = document.documentElement;
  // the bar's toolbar as it is: held there under the keys while they are up (app.css)
  const hang = document.querySelector(".tools-fold")?.getBoundingClientRect().height ?? 0;
  // going down, a folded toolbar unfolds as the keys leave, the bar behind them: then only the code glides
  const movers = matchMedia("(prefers-reduced-motion: reduce)").matches
    ? []
    : [...document.querySelectorAll<HTMLElement>(covers || hang ? ".dock, .stage-in > *" : ".stage-in > *")];
  const was = movers.map((el) => el.getBoundingClientRect());
  if (covers) root.style.setProperty("--tools-hang", `${hang}px`);
  glides.forEach((g) => g.cancel());
  cancelAnimationFrame(frame);
  root.toggleAttribute("data-keyboard", covers);
  const now = movers.map((el) => el.getBoundingClientRect());
  notify();
  const glide = () => {
    glides = movers.flatMap((el, i) => {
      const a = was[i];
      const b = now[i];
      const scale = b.width ? a.width / b.width : 1;
      const x = a.left + a.width / 2 - (b.left + b.width / 2);
      // its top edge where it was drawn, the scale being about its centre
      const y = a.top - b.top - (b.height * (1 - scale)) / 2;
      if (Math.abs(x) < 1 && Math.abs(y) < 1 && Math.abs(scale - 1) < 0.01) return [];
      // `translate` and `scale`, not `transform`: Motion owns the transform
      return [el.animate([{ translate: `${x}px ${y}px`, scale: `${scale}` }, { translate: "0 0", scale: "1" }], GLIDE)];
    });
    root.toggleAttribute("data-gliding", glides.length > 0);
    // they start and end together; cancelled, they leave it to the next fit's glide, which may already have begun
    glides[0]?.finished.then(
      () => {
        glides = [];
        root.removeAttribute("data-gliding");
      },
      () => {},
    );
  };
  // going up, a frame later: drawn back where they were as the reveal measures, the field looked covered and
  // the page scrolled. Going down at once: focusout sets the fit from a frame already, and the next one is painted
  if (covers) frame = requestAnimationFrame(glide);
  else glide();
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
  // capturing, so it's coming before React hears the focus and renders the bar for it
  document.addEventListener(
    "focusin",
    () => {
      if (up || !touch.matches || !editableFocused()) return;
      coming = true;
      clearTimeout(comingTimer);
      // no report by then: a hardware keyboard, and none is coming
      comingTimer = window.setTimeout(() => ((coming = false), notify()), 1000);
      notify();
    },
    true,
  );
  // a frame on, once the focus's own handlers (React's, the field's) have run
  document.addEventListener("focusin", () =>
    requestAnimationFrame(() => {
      // a field taken again while the keyboard is still going down: the report sees it still on screen
      if (editableFocused()) report();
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
