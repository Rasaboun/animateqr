import Native from './NativeAnimateqrReactNative';
import { checkUri, toFormat, toWire } from './wire';

/** A colour as [red, green, blue, alpha], each 0 to 255. */
export type Rgba = [number, number, number, number];

/** Options for every call; each one left out uses the library default. */
export type Options = {
  ecLevel?: 'L' | 'M' | 'Q' | 'H';
  /** QR version 1 to 40; left out, the smallest that fits. */
  version?: number;
  /** Pixels per module, 4 to 32 (art codes need at least 8). */
  modulePx?: number;
  /** Margin in modules, 0 to 16 (default 4). With less than 4, put the code on a plain light
   * background. */
  quietZone?: number;
  dark?: Rgba;
  light?: Rgba;
  /** Shape of the modules, or of an art code's dots (default 'square'). A round dot covers less
   * than a square one of the same width, so give it a larger dotRatio: 0.62 covers what a square
   * dot does at 0.55. */
  moduleShape?: 'square' | 'round';
  /** Shape of the three finder patterns in the corners (default 'square'): 'round' has a disc in
   * the middle, 'rounded' a square with round corners. 'rounded' also shapes an art code's small
   * alignment patterns. */
  finderShape?: 'square' | 'round' | 'rounded';
  art?: {
    /** The picture to blend in, as a file:// URI or an absolute path. */
    picture?: string;
    fit?: 'contain' | 'cover';
    /** 0 to 4; 1 leaves the picture alone. */
    contrast?: number;
    /** 0 to 4; 1 leaves the picture alone. */
    brightness?: number;
    color?: 'color' | 'mono';
    /** Dot width as a share of the module, 0.2 to 1.0 (default 0.55). Smaller shows more of
     * the picture; larger scans when small or blurred. */
    dotRatio?: number;
    /** Shape of the picture's corners (default 'square'). */
    pictureCorners?: 'square' | 'rounded';
  };
  /** A logo in the middle, whole and unblended. The code then has ecLevel 'H' unless you set
   * another. Not for GIFs, nor with art.picture. */
  logo?: {
    /** The logo, as a file:// URI or an absolute path. */
    picture: string;
    /** Side of the square it is fitted into, as a share of the code's: 0.1 to 0.3 (default 0.25). */
    size?: number;
    /** Shape of its corners (default 'square'). */
    corners?: 'square' | 'rounded';
  };
  /** Size limits for untrusted pictures and GIFs. */
  limits?: { maxWidth?: number; maxHeight?: number; maxFrames?: number; maxTotalPixels?: number };
  /** How many times a GIF repeats; left out, it loops forever. */
  repeat?: number;
};

/** PNG, or JPEG at quality 90 or the quality given (1 to 100). */
export type Format = 'png' | 'jpeg' | { jpeg: number };

export type ScanReport = { passed: boolean; decodedText: string | null; lowContrast: boolean };

/** The `code` of every error a call rejects with; its `message` is the library's. */
export type ErrorCode =
  | 'InvalidOption'
  | 'DataTooLong'
  | 'LimitExceeded'
  | 'UnreadableImage'
  | 'EncodeFailed';

/**
 * Draws a code as PNG or JPEG, with a picture blended in when `options.art.picture` is set, or a
 * logo in the middle when `options.logo` is.
 * Resolves to the file:// URI of a new file in the app's cache directory.
 */
export async function generate(text: string, options?: Options, format: Format = 'png'): Promise<string> {
  const [name, quality] = toFormat(format);
  return Native.generate(text, toWire(options), name, quality);
}

/** Draws a code as SVG markup. */
export async function generateSvg(text: string, options?: Options): Promise<string> {
  return Native.generateSvg(text, toWire(options));
}

/**
 * Blends every frame of a GIF (a file:// URI or an absolute path) into the code.
 * Resolves to the file:// URI of the new animated GIF in the app's cache directory.
 */
export async function generateGif(text: string, options: Options | undefined, gif: string): Promise<string> {
  return Native.generateGif(text, toWire(options), checkUri('gif', gif));
}

/** Decodes a finished image (a file:// URI or an absolute path) and reports whether it reads back as `expectedText`. */
export async function check(image: string, expectedText: string): Promise<ScanReport> {
  return (await Native.check(checkUri('image', image), expectedText)) as ScanReport;
}
