import { motion } from "motion/react";
import type { CSSProperties } from "react";
import { type Content, type ContentType, typeLabels } from "../lib/content";
import { TypeIcon } from "./Controls";

// Noto 3D emoji by Google (CC BY 4.0), adapted: resized to 256 px with a white
// die-cut edge baked in, in public/emoji. Tomato and bicycle move; the rest are stills.
export type Sticker = { id: string; label: string; x: number; y: number; size: number; tilt: number; phone?: string };

/** Where each sticker sits, as the centre in % of the page; kept to the edges so the code stays clear. */
export const stickers: Sticker[] = [
  { id: "waving-hand", label: "Waving hand", x: 7, y: 16, size: 6.5, tilt: -10, phone: "tl" },
  { id: "gem", label: "Gem", x: 16, y: 22, size: 5, tilt: -8 },
  { id: "tulip", label: "Tulip", x: 5, y: 42, size: 7, tilt: 8 },
  { id: "tomato", label: "Tomato", x: 13, y: 59, size: 5.5, tilt: -12 },
  { id: "pizza", label: "Pizza", x: 5, y: 74, size: 5.5, tilt: 14, phone: "bl" },
  { id: "bicycle", label: "Bicycle", x: 16, y: 87, size: 6, tilt: -8 },
  { id: "cactus", label: "Cactus", x: 5, y: 92, size: 5, tilt: -6 },
  { id: "rocket", label: "Rocket", x: 92, y: 15, size: 6.5, tilt: 12, phone: "tr" },
  { id: "crystal-ball", label: "Crystal ball", x: 84, y: 22, size: 5, tilt: -8 },
  { id: "gift", label: "Gift", x: 94, y: 42, size: 6.5, tilt: -6 },
  { id: "camera", label: "Camera", x: 86, y: 58, size: 5.5, tilt: 10 },
  { id: "doughnut", label: "Doughnut", x: 94, y: 74, size: 5, tilt: -12, phone: "br" },
  { id: "coffee", label: "Coffee", x: 74, y: 77, size: 5, tilt: 8 },
  { id: "rainbow", label: "Rainbow", x: 84, y: 87, size: 4.75, tilt: 18 },
];

/**
 * A label for each kind of thing a code can hold; picking one switches the composer to it.
 * Placed by its inner edge, `out` rem beyond the widest the code sheet gets (17rem
 * from the centre), so a label never slides under the code.
 */
export type Note = { type: ContentType; text: string; fill: Partial<Content>; side: "left" | "right"; out: number; y: number; tilt: number; paper: string; ink: string };

// example.com and a 555-01xx number: samples that belong to nobody
const wifi = { ssid: "Guest", password: "welcome-in", security: "WPA" as const, hidden: false };
const contact = { name: "Alex Martin", phone: "", email: "alex@example.com", org: "", url: "" };
export const notes: Note[] = [
  { type: "link", text: "example.com/menu", fill: { link: "https://example.com/menu" }, side: "left", out: 1, y: 11, tilt: -4, paper: "#8ecbff", ink: "#08243f" },
  { type: "wifi", text: "Guest Wi-Fi", fill: { wifi }, side: "right", out: 1.5, y: 11, tilt: 5, paper: "#9be3b9", ink: "#0d3320" },
  { type: "email", text: "hello@example.com", fill: { email: { to: "hello@example.com", subject: "", body: "" } }, side: "left", out: 1, y: 30, tilt: 6, paper: "#ffb3c7", ink: "#3d0f22" },
  { type: "phone", text: "+1 212 555 0142", fill: { phone: "+12125550142" }, side: "right", out: 1, y: 30, tilt: -6, paper: "#ffd84d", ink: "#3a2c00" },
  { type: "contact", text: "Alex Martin", fill: { contact }, side: "left", out: 1.5, y: 66, tilt: -5, paper: "#c8b6ff", ink: "#1f1147" },
  { type: "text", text: "Meet you at gate B", fill: { text: "Meet you at gate B" }, side: "right", out: 1, y: 66, tilt: 4, paper: "#ffb27a", ink: "#3a1a05" },
  { type: "location", text: "Eiffel Tower", fill: { location: "48.8584, 2.2945" }, side: "left", out: 2, y: 79, tilt: 4, paper: "#ff9c94", ink: "#400d0a" },
];

const land = (tilt: number, delay: number) => ({
  initial: { opacity: 0, scale: 0.4, rotate: tilt },
  // the one load moment: they land one after another, a little bouncy
  animate: { opacity: 1, scale: 1, rotate: tilt, transition: { type: "spring" as const, bounce: 0.45, duration: 0.6, delay } },
  whileHover: { scale: 1.08, rotate: tilt * -0.6 },
  whileTap: { scale: 0.94 },
});

/** Stickers around the edges of the page: an emoji becomes the code's picture (a moving one, an animated code), a label fills in what the code holds. */
export function Stickers({ onPick, onNote }: { onPick: (s: Sticker) => void; onNote: (n: Note) => void }) {
  return (
    <div className="stickers">
      <div role="group" aria-label="Stickers: pick one to make a code from it">
        {stickers.map((s, i) => (
          <motion.button
            key={s.id}
            type="button"
            className={`sticker ${s.phone ? `sticker-${s.phone}` : ""}`}
            style={{ left: `${s.x}%`, top: `${s.y}%`, ["--size" as string]: `${s.size}rem` }}
            {...land(s.tilt, 0.3 + i * 0.045)}
            onClick={() => onPick(s)}
            aria-label={`Make a code from the ${s.label.toLowerCase()} sticker`}
            title={s.label}
          >
            <img src={`/emoji/${s.id}.webp`} alt="" draggable={false} />
          </motion.button>
        ))}
      </div>
      <div role="group" aria-label="What a code can hold: pick one to start from it">
        {notes.map((n, i) => (
          <motion.button
            key={n.type}
            type="button"
            className="note-sticker"
            style={{ [n.side === "left" ? "right" : "left"]: `calc(50% + ${17 + n.out}rem)`, top: `${n.y}%`, "--paper": n.paper, "--ink": n.ink } as CSSProperties}
            {...land(n.tilt, 0.85 + i * 0.05)}
            onClick={() => onNote(n)}
            aria-label={`${typeLabels[n.type]}: start from ${n.text}`}
          >
            <TypeIcon type={n.type} />
            <span>{n.text}</span>
          </motion.button>
        ))}
      </div>
    </div>
  );
}
