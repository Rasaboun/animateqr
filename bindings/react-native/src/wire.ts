import type { Format, Options } from './index';

// Checks what native code would otherwise have to guess at: types, names, enum
// values and file URIs. Value ranges (modulePx 4 to 32, …) are the library's to
// check, so its messages stay the same on every platform. Whole numbers must
// fit the unsigned type native code converts them to, because a value that
// does not fit would crash the app there instead of failing the call.

type AnimateqrError = Error & { code: 'InvalidOption' };
type Check = (value: unknown, name: string) => unknown;
type Schema = Record<string, Check>;

export function invalid(message: string): AnimateqrError {
  return Object.assign(new Error(message), { code: 'InvalidOption' as const });
}

const whole =
  (max: number): Check =>
  (v, name) => {
    if (typeof v !== 'number' || !Number.isInteger(v) || v < 0 || v > max) {
      throw invalid(`${name} must be a whole number from 0 to ${max}`);
    }
    return v;
  };

const real: Check = (v, name) => {
  if (typeof v !== 'number' || !Number.isFinite(v)) throw invalid(`${name} must be a number`);
  return v;
};

const oneOf =
  (...values: string[]): Check =>
  (v, name) => {
    if (typeof v !== 'string' || !values.includes(v)) {
      throw invalid(`${name} must be one of ${values.map((x) => `"${x}"`).join(', ')}`);
    }
    return v;
  };

const rgba: Check = (v, name) => {
  if (!Array.isArray(v) || v.length !== 4 || !v.every((c) => Number.isInteger(c) && c >= 0 && c <= 255)) {
    throw invalid(`${name} must be [r, g, b, a], each a whole number from 0 to 255`);
  }
  return [...v];
};

export const checkUri = (name: string, v: unknown): string => {
  if (typeof v !== 'string' || !(v.startsWith('file://') || v.startsWith('/'))) {
    throw invalid(`${name} must be a file:// URI or an absolute path`);
  }
  return v;
};

function checkObject(value: unknown, schema: Schema, name: string): Record<string, unknown> {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    throw invalid(`${name} must be an object`);
  }
  const prefix = name === 'options' ? '' : `${name}.`;
  const out: Record<string, unknown> = {};
  for (const [key, v] of Object.entries(value)) {
    if (v === undefined) continue;
    const check = schema[key];
    if (!check) throw invalid(`unknown option "${prefix}${key}"`);
    out[key] = check(v, `${prefix}${key}`);
  }
  return out;
}

const nested =
  (schema: Schema): Check =>
  (v, name) =>
    checkObject(v, schema, name);

const logo = nested({
  picture: (v, name) => checkUri(name, v),
  size: real,
  corners: oneOf('square', 'rounded'),
});

const options: Schema = {
  ecLevel: oneOf('L', 'M', 'Q', 'H'),
  version: whole(255),
  modulePx: whole(2 ** 32 - 1),
  quietZone: whole(2 ** 32 - 1),
  dark: rgba,
  light: rgba,
  moduleShape: oneOf('square', 'round'),
  finderShape: oneOf('square', 'round', 'rounded'),
  art: nested({
    picture: (v, name) => checkUri(name, v),
    fit: oneOf('contain', 'cover'),
    contrast: real,
    brightness: real,
    color: oneOf('color', 'mono'),
    dotRatio: real,
    pictureCorners: oneOf('square', 'rounded'),
  }),
  logo: (v, name) => {
    const checked = logo(v, name) as Record<string, unknown>;
    if (!('picture' in checked)) throw invalid(`${name}.picture is missing`);
    return checked;
  },
  limits: nested({
    maxWidth: whole(2 ** 32 - 1),
    maxHeight: whole(2 ** 32 - 1),
    maxFrames: whole(2 ** 32 - 1),
    maxTotalPixels: whole(Number.MAX_SAFE_INTEGER),
  }),
  repeat: whole(2 ** 16 - 1),
};

/** A checked copy of the options, without undefined values. */
export function toWire(value: Options | undefined): Options {
  return value === undefined ? {} : (checkObject(value, options, 'options') as Options);
}

/** The format as native code takes it: a name and a JPEG quality. */
export function toFormat(format: Format): [string, number] {
  if (format === 'png') return ['png', 90];
  if (format === 'jpeg') return ['jpeg', 90];
  if (typeof format === 'object' && format !== null && Object.keys(format).join() === 'jpeg') {
    return ['jpeg', whole(255)(format.jpeg, 'format.jpeg') as number];
  }
  throw invalid('format must be "png", "jpeg" or { jpeg: quality }');
}
