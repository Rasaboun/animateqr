import { motion } from "motion/react";
import type { Example } from "../lib/examples";
import { spring } from "./Controls";
import { QrImage } from "./QrImage";

export type ExampleCode = { example: Example; url: string | null; modulePx: number };

/** The fan, left to right; the laughing face sits in the middle, largest. */
const fanOrder = ["cake", "frog", "laughing", "cooking", "heart-box"];
const fanPose = [
  { rotate: -14, y: 18 },
  { rotate: -7, y: 6 },
  { rotate: 0, y: 0 },
  { rotate: 7, y: 6 },
  { rotate: 14, y: 18 },
];

/** What an empty page shows: the fan of example codes, and what this makes. */
export function Intro({ examples, onExample }: { examples: ExampleCode[]; onExample: (e: Example) => void }) {
  const fan = fanOrder.map((id) => examples.find((x) => x.example.id === id)!).filter(Boolean);
  return (
    <div className="intro">
      <div className="fan" role="group" aria-label="Examples: pick one to start from it">
        {fan.map((code, i) => (
          <FanCard key={code.example.id} code={code} i={i} onPick={onExample} />
        ))}
      </div>
      {/* rises with the fan, one step after its last card */}
      <motion.h1 className="statement" initial={{ opacity: 0, y: 30 }} animate={{ opacity: 1, y: 0 }} transition={{ ...spring, delay: 0.05 * fanPose.length }}>
        Turn a picture, a GIF or a video into a QR code that scans.
      </motion.h1>
    </div>
  );
}

function FanCard({ code, i, onPick }: { code: ExampleCode; i: number; onPick: (e: Example) => void }) {
  const { example, url, modulePx } = code;
  const pose = fanPose[i];
  return (
    <div className={`fan-slot ${i === 2 ? "fan-slot-main" : ""}`} style={{ zIndex: i === 2 ? 3 : i === 1 || i === 3 ? 2 : 1 }}>
      <motion.button
        type="button"
        className="fan-card"
        data-ready={url ? "" : undefined}
        initial={{ opacity: 0, y: 30, rotate: pose.rotate }}
        animate={{ opacity: 1, y: pose.y, rotate: pose.rotate }}
        whileHover={{ y: pose.y - 12, rotate: pose.rotate * 0.6, scale: 1.03 }}
        whileTap={{ scale: 0.97 }}
        transition={{ ...spring, delay: 0.05 * i }}
        onClick={() => onPick(example)}
        aria-label={`Start from the ${example.label.toLowerCase()} example`}
      >
        {url && <QrImage src={url} modulePx={modulePx} wave alt="" />}
      </motion.button>
    </div>
  );
}

export function PhotoPlus() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden>
      <path
        d="M2.5 5A1.5 1.5 0 0 1 4 3.5h6A1.5 1.5 0 0 1 11.5 5v2.5M2.5 5v6A1.5 1.5 0 0 0 4 12.5h4.5M2.5 10l2.5-2.5L7.5 10M12.5 10v4M10.5 12h4"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
