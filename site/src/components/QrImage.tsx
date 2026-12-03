// Shows a finished code. With `wave`, the code first appears pixel by pixel:
// each square (quiet zone too) is copied from the finished image onto a clear
// canvas at its own scattered moment, so nothing is painted underneath and the
// final pixels are exactly the library's.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useReducedMotion } from "motion/react";

type Props = {
  src: string;
  modulePx: number;
  wave: boolean;
  alt: string;
  className?: string;
};

const SPREAD = 0.7; // seconds from the first square to the last one starting
const EACH = 0.2; // seconds each square takes to pop in

/** A fixed scatter in 0..1 for a square, so the order is random but stable. */
const scatter = (x: number, y: number) => {
  const v = Math.sin(x * 12.9898 + y * 78.233) * 43758.5453;
  return v - Math.floor(v);
};

export function QrImage({ src, modulePx, wave, alt, className }: Props) {
  const reduce = useReducedMotion();
  const [waving, setWaving] = useState(wave && !reduce);
  const canvas = useRef<HTMLCanvasElement>(null);
  // a quiet swap: the last code stays underneath while the new one fades in
  const [under, setUnder] = useState<string | null>(null);
  const shown = useRef(src);
  useLayoutEffect(() => {
    if (shown.current !== src && !wave) setUnder(shown.current);
    shown.current = src;
  }, [src, wave]);

  useEffect(() => {
    if (!wave || reduce) {
      setWaving(false);
      return;
    }
    setWaving(true);
    let raf = 0;
    let stop = false;
    (async () => {
      const bmp = await createImageBitmap(await (await fetch(src)).blob());
      const c = canvas.current;
      if (stop || !c) return;
      const side = bmp.width;
      c.width = c.height = side;
      const g = c.getContext("2d")!;
      g.imageSmoothingEnabled = false;
      const n = Math.ceil(side / modulePx);
      const start = performance.now();
      const frame = (now: number) => {
        const t = (now - start) / 1000;
        g.clearRect(0, 0, side, side);
        let done = true;
        for (let y = 0; y < n; y++) {
          for (let x = 0; x < n; x++) {
            const p = Math.min(1, Math.max(0, (t - scatter(x, y) * SPREAD) / EACH));
            if (p < 1) done = false;
            if (p <= 0) continue;
            const e = 1 - (1 - p) ** 3;
            const s = modulePx * (0.3 + 0.7 * e);
            const off = (modulePx - s) / 2;
            const sx = x * modulePx;
            const sy = y * modulePx;
            g.globalAlpha = Math.min(1, e * 1.5);
            g.drawImage(bmp, sx, sy, modulePx, modulePx, sx + off, sy + off, s, s);
          }
        }
        if (done) setWaving(false);
        else raf = requestAnimationFrame(frame);
      };
      raf = requestAnimationFrame(frame);
    })();
    return () => {
      stop = true;
      cancelAnimationFrame(raf);
    };
  }, [src, wave, reduce, modulePx]);

  const rendering = modulePx <= 8 ? "pixelated" : "auto";
  return (
    <div className={`qr ${className ?? ""}`}>
      {under && !waving && <img className="qr-under" src={under} alt="" aria-hidden style={{ imageRendering: rendering }} />}
      <img
        key={src}
        className={under ? "qr-in" : undefined}
        src={src}
        alt={alt}
        style={{ imageRendering: rendering, visibility: waving ? "hidden" : "visible" }}
        onAnimationEnd={() => setUnder(null)}
      />
      {waving && <canvas ref={canvas} aria-hidden style={{ imageRendering: rendering }} />}
    </div>
  );
}
