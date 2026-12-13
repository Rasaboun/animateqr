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
  animated?: boolean;
};

export const previewPath = (e: Example) => `/examples/${e.id}.${e.animated ? "gif" : "png"}`;
export const previewModulePx = (e: Example) => e.animated ? 9 : 16;

export const examples: Example[] = [
  { id: "laughing", label: "Laughing face", dark: "#4a2a00" },
  { id: "frog", animated: true, label: "Frog", dark: "#1f4010" },
  { id: "cooking", animated: true, label: "Cooking", dark: "#3a2008" },
  { id: "cake", label: "Birthday cake", dark: "#5a1030" },
  { id: "heart-box", animated: true, label: "Heart box", dark: "#3a1170" },
];

export const EXAMPLE_TEXT = "https://animateqr.com";

/** An emoji from public/emoji as the file someone would have dropped. */
export async function emojiFile(id: string, label: string, ext = "webp"): Promise<File> {
  const response = await fetch(`/emoji/${id}.${ext}`);
  if (!response.ok) throw new Error("Could not load emoji");
  const blob = await response.blob();
  return new File([blob], `${label}.${ext}`, { type: `image/${ext}` });
}

// Fetch the editable source only on selection. GIF works without ImageDecoder.
export async function exampleMedia(e: Example): Promise<Media> {
  return readMedia(await emojiFile(e.id, e.label, e.animated ? "gif" : "webp"));
}
