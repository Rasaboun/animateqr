import { beforeEach, describe, expect, it, jest } from '@jest/globals';

// The native module is replaced by recorders: these tests check what the
// TypeScript layer sends to it and what it refuses before calling it.
const mockNative = {
  generate: jest.fn(async (..._args: unknown[]) => 'file:///cache/out.png'),
  generateSvg: jest.fn(async (..._args: unknown[]) => '<svg/>'),
  generateGif: jest.fn(async (..._args: unknown[]) => 'file:///cache/out.gif'),
  check: jest.fn(async (..._args: unknown[]) => ({
    passed: true,
    decodedText: 'hello',
    lowContrast: false,
  })),
};
// a getter, because imports run before this file's constants exist
jest.mock('../NativeAnimateqrReactNative', () => ({
  __esModule: true,
  get default() {
    return mockNative;
  },
}));

import { check, generate, generateGif, generateSvg, type Options } from '../index';

const full: Options = {
  ecLevel: 'H',
  version: 3,
  modulePx: 5,
  quietZone: 9,
  dark: [32, 48, 64, 255],
  light: [255, 255, 255, 0],
  moduleShape: 'round',
  finderShape: 'rounded',
  art: {
    picture: 'file:///p.png',
    fit: 'cover',
    contrast: 1.8,
    brightness: 0.6,
    color: 'mono',
    dotRatio: 0.25,
    pictureCorners: 'rounded',
  },
  logo: { picture: '/logo.png', size: 0.2, corners: 'rounded' },
  limits: { maxFrames: 1 },
  repeat: 3,
};

async function rejection(p: Promise<unknown>): Promise<{ code?: string; message: string }> {
  try {
    await p;
  } catch (e) {
    return e as { code?: string; message: string };
  }
  throw new Error('expected the call to reject');
}

beforeEach(() => {
  for (const f of Object.values(mockNative)) f.mockClear();
});

describe('generate', () => {
  it('defaults to PNG, and JPEG to quality 90 as in npm and the CLI', async () => {
    await generate('hello');
    await generate('hello', {}, 'jpeg');
    await generate('hello', {}, { jpeg: 40 });
    expect(mockNative.generate.mock.calls).toEqual([
      ['hello', {}, 'png', 90],
      ['hello', {}, 'jpeg', 90],
      ['hello', {}, 'jpeg', 40],
    ]);
  });

  it('passes every option to native code unchanged', async () => {
    await expect(generate('hello', full)).resolves.toBe('file:///cache/out.png');
    expect(mockNative.generate.mock.calls[0]?.[1]).toEqual(full);
  });

  it('leaves range checks to the library, so its own message names the option', async () => {
    await generate('hello', { modulePx: 0 });
    expect(mockNative.generate.mock.calls[0]?.[1]).toEqual({ modulePx: 0 });
  });
});

describe('option checks', () => {
  const bad: [string, unknown, string][] = [
    ['an unknown key', { dotratio: 0.3 }, 'dotratio'],
    ['a number given as a string', { modulePx: '8' }, 'modulePx'],
    ['a colour without alpha', { dark: [0, 0, 0] }, 'dark'],
    ['an unknown EC level', { ecLevel: 'X' }, 'ecLevel'],
    ['an unknown shape', { moduleShape: 'circle' }, 'moduleShape'],
    ['a corner shape for modules', { moduleShape: 'rounded' }, 'moduleShape'],
    ['unknown picture corners', { art: { pictureCorners: 'round' } }, 'art.pictureCorners'],
    ['a logo without a picture', { logo: { size: 0.2 } }, 'logo.picture'],
    ['a logo that is not a file', { logo: { picture: 'logo.png' } }, 'logo.picture'],
    ['a logo size given as a string', { logo: { picture: '/l.png', size: '20%' } }, 'logo.size'],
    ['unknown logo corners', { logo: { picture: '/l.png', corners: 'round' } }, 'logo.corners'],
    ['an unknown art key', { art: { dot: 1 } }, 'art.dot'],
    ['a picture that is not a file', { art: { picture: 'https://x/y.png' } }, 'art.picture'],
  ];
  it.each(bad)('refuses %s with InvalidOption, naming it', async (_what, options, name) => {
    const e = await rejection(generate('hello', options as Options));
    expect(e.code).toBe('InvalidOption');
    expect(e.message).toContain(name);
    expect(mockNative.generate).not.toHaveBeenCalled();
  });

  it('refuses a GIF or image that is not a file', async () => {
    expect((await rejection(generateGif('hello', {}, 'content://x'))).code).toBe('InvalidOption');
    expect((await rejection(check('relative.png', 'hello'))).code).toBe('InvalidOption');
    expect(mockNative.generateGif).not.toHaveBeenCalled();
    expect(mockNative.check).not.toHaveBeenCalled();
  });

  it('accepts absolute paths and encoded file URIs as they are', async () => {
    await generateGif('hello', undefined, '/abs/path.gif');
    await check('file:///a%20b.png', 'hello');
    expect(mockNative.generateGif.mock.calls[0]).toEqual(['hello', {}, '/abs/path.gif']);
    expect(mockNative.check.mock.calls[0]).toEqual(['file:///a%20b.png', 'hello']);
  });
});

describe('the other calls', () => {
  it('generateSvg returns the markup and check the report', async () => {
    await expect(generateSvg('hello', { quietZone: 4 })).resolves.toBe('<svg/>');
    expect(mockNative.generateSvg.mock.calls[0]).toEqual(['hello', { quietZone: 4 }]);
    await expect(check('/x.png', 'hello')).resolves.toEqual({
      passed: true,
      decodedText: 'hello',
      lowContrast: false,
    });
  });

  it('passes a native rejection through with its code and message', async () => {
    mockNative.generate.mockImplementationOnce(async () => {
      throw Object.assign(new Error('the text does not fit'), { code: 'DataTooLong' });
    });
    const e = await rejection(generate('a'.repeat(3000)));
    expect(e).toMatchObject({ code: 'DataTooLong', message: 'the text does not fit' });
  });
});
