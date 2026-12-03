// The fan's examples: Noto 3D emoji (Google, CC BY 4.0) in public/emoji, read
// like any dropped picture: the moving ones make animated codes, the stills
// picture codes.
import { type Media, readMedia } from "./media";

export type Example = {
  /** The file in public/emoji. */
  id: string;
  label: string;
  /** The code's dark colour, a deep tone of the emoji's own colour. */
  dark: string;
};

/** In build order: the middle of the fan first, then out from it. */
export const examples: Example[] = [
  { id: "laughing", label: "Laughing face", dark: "#4a2a00" },
  { id: "frog", label: "Frog", dark: "#1f4010" },
  { id: "cooking", label: "Cooking", dark: "#3a2008" },
  { id: "cake", label: "Birthday cake", dark: "#5a1030" },
  { id: "heart-box", label: "Heart box", dark: "#3a1170" },
];

export const EXAMPLE_TEXT = "https://animateqr.com";

/** An emoji from public/emoji as the file someone would have dropped. */
export async function emojiFile(id: string, label: string): Promise<File> {
  const blob = await (await fetch(`/emoji/${id}.webp`)).blob();
  return new File([blob], `${label}.webp`, { type: "image/webp" });
}

const read = new Map<string, Promise<Media>>();
/** The example's emoji as media the studio can start from; decoded once. */
export function exampleMedia(e: Example): Promise<Media> {
  if (!read.has(e.id)) read.set(e.id, emojiFile(e.id, e.label).then(readMedia));
  return read.get(e.id)!;
}
