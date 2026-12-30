// The on-device self-test both example apps run: every option through the
// TypeScript checks and native code, compared with tests/cross_platform_hashes.txt
// (the same inputs as the Swift and Kotlin tests), plus the scan check, error
// codes and the file handling only a device exercises.
//
// It imports only types from the package, so each app passes in its own copy
// of the library and the file helpers it has.
import type * as Lib from '../src/index';
import { GIF_BASE64, HASHES, PICTURE_PNG_BASE64 } from './fixtures';

export interface Host {
  /** Writes a file in the cache directory; resolves to its file:// URI, percent-encoded. */
  writeBase64(name: string, base64: string): Promise<string>;
  /** Lowercase hex SHA-256 of a file. */
  sha256File(uri: string): Promise<string>;
}

export type SelfTestResult = { passed: string[]; failed: { name: string; detail: string }[] };

type Coded = { code?: string; message?: string };

export async function runSelfTest(lib: typeof Lib, host: Host): Promise<SelfTestResult> {
  const result: SelfTestResult = { passed: [], failed: [] };
  const run = async (name: string, test: () => Promise<void>) => {
    try {
      await test();
      result.passed.push(name);
    } catch (e) {
      const { code, message } = e as Coded;
      result.failed.push({ name, detail: `${code ? `${code}: ` : ''}${message ?? String(e)}` });
    }
  };
  const fail = (message: string): never => {
    throw new Error(message);
  };
  const expectHash = async (name: string, uri: string | undefined) => {
    if (!uri) fail('no output to hash');
    const hash = await host.sha256File(uri!);
    if (hash !== HASHES[name]) fail(`sha256 ${hash}, shared hash ${HASHES[name]}`);
  };
  const expectCode = async (call: Promise<unknown>, code: string, inMessage?: string) => {
    let error: Coded | undefined;
    try {
      await call;
    } catch (e) {
      error = e as Coded;
    }
    if (!error) return fail(`resolved, expected ${code}`);
    if (error.code !== code) fail(`${error.code}: ${error.message}, expected ${code}`);
    if (inMessage && !error.message?.includes(inMessage)) fail(`"${error.message}" lacks "${inMessage}"`);
  };
  // our SVG is ASCII (paths, and pictures as base64), so btoa can carry it
  const svgFile = async (name: string, svg: string) => host.writeBase64(`${name}.svg`, btoa(svg));

  const picture = await host.writeBase64('picture.png', PICTURE_PNG_BASE64);
  const gif = await host.writeBase64('input.gif', GIF_BASE64);
  await run('picture_input', () => expectHash('picture_input', picture));
  await run('gif_builder', () => expectHash('gif_builder', gif));

  const png = (options: Lib.Options) => lib.generate('hello', options, 'png');
  const art = (a: NonNullable<Lib.Options['art']>): Lib.Options => ({ art: { picture, ...a } });
  const cases: [string, () => Promise<string>][] = [
    ['png_default', () => png({})],
    ['jpeg_default', () => lib.generate('hello', {}, 'jpeg')],
    ['jpeg_quality_40', () => lib.generate('hello', {}, { jpeg: 40 })],
    ['svg_default', async () => svgFile('svg_default', await lib.generateSvg('hello', {}))],
    ['ec_level_l', () => png({ ecLevel: 'L' })],
    ['ec_level_q', () => png({ ecLevel: 'Q' })],
    ['ec_level_h', () => png({ ecLevel: 'H' })],
    ['version_3', () => png({ version: 3 })],
    ['module_px_5', () => png({ modulePx: 5 })],
    ['quiet_zone_9', () => png({ quietZone: 9 })],
    ['quiet_zone_0', () => png({ quietZone: 0 })],
    ['dark', () => png({ dark: [32, 48, 64, 255] })],
    ['light', () => png({ light: [255, 255, 255, 0] })],
    ['module_shape', () => png({ moduleShape: 'round' })],
    ['finder_shape', () => png({ finderShape: 'round' })],
    ['art_png', () => png(art({}))],
    ['art_fit_cover', () => png(art({ fit: 'cover' }))],
    ['art_contrast', () => png(art({ contrast: 1.8 }))],
    ['art_brightness', () => png(art({ brightness: 0.6 }))],
    ['art_color_mono', () => png(art({ color: 'mono' }))],
    ['art_dot_ratio', () => png(art({ dotRatio: 0.25 }))],
    ['art_module_shape', () => png({ ...art({}), moduleShape: 'round' })],
    ['art_finder_shape_rounded', () => png({ ...art({}), version: 3, finderShape: 'rounded' })],
    ['art_picture_corners', () => png(art({ fit: 'cover', pictureCorners: 'rounded' }))],
    ['art_jpeg', () => lib.generate('hello', art({}), { jpeg: 75 })],
    ['art_svg', async () => svgFile('art_svg', await lib.generateSvg('hello', art({})))],
    ['logo_png', () => png({ logo: { picture, size: 0.3, corners: 'rounded' } })],
    ['logo_svg', async () => svgFile('logo_svg', await lib.generateSvg('hello', { logo: { picture } }))],
    ['gif_from_gif', () => lib.generateGif('hello', {}, gif)],
    ['gif_from_gif_mono', () => lib.generateGif('hello', { art: { color: 'mono' } }, gif)],
  ];
  const outputs: Record<string, string> = {};
  for (const [name, make] of cases) {
    await run(name, async () => {
      outputs[name] = await make();
      await expectHash(name, outputs[name]);
    });
  }

  const passes = async (uri: string | undefined, text: string) => {
    const report = await lib.check(uri ?? fail('no output to check'), text);
    if (!report.passed) fail(`check failed: ${JSON.stringify(report)}`);
  };
  await run('check_art', () => passes(outputs.art_png, 'hello'));
  await run('check_gif', () => passes(outputs.gif_from_gif, 'hello'));
  await run('check_low_contrast', async () => {
    const report = await lib.check(await png({ dark: [0x3b, 0x82, 0xf6, 255] }), 'hello');
    if (report.passed || !report.lowContrast) fail(`expected a low-contrast failure: ${JSON.stringify(report)}`);
  });
  await run('unicode', async () => passes(await lib.generate('é 🎉 漢字'), 'é 🎉 漢字'));

  await run('module_px_0', () => expectCode(png({ modulePx: 0 }), 'InvalidOption', 'module_px'));
  await run('too_long', () => expectCode(lib.generate('a'.repeat(3000)), 'DataTooLong'));
  await run('jpeg_quality_0', () => expectCode(lib.generate('hello', {}, { jpeg: 0 }), 'InvalidOption'));
  await run('max_frames', () =>
    expectCode(lib.generateGif('hello', { limits: { maxFrames: 1 } }, gif), 'LimitExceeded')
  );
  await run('logo_for_gif', () =>
    expectCode(lib.generateGif('hello', { logo: { picture } }, gif), 'InvalidOption', 'logo')
  );
  await run('missing_picture', () =>
    expectCode(png({ art: { picture: 'file:///nonexistent/x.png' } }), 'UnreadableImage')
  );

  await run('uri_with_space', async () => {
    const spaced = await host.writeBase64('picture copy.png', PICTURE_PNG_BASE64);
    if (!spaced.includes('%20')) fail(`the host did not percent-encode the space: ${spaced}`);
    await expectHash('art_png', await png({ art: { picture: spaced } }));
  });
  await run('concurrent', async () => {
    const uris = await Promise.all([png({}), png({}), png({})]);
    if (new Set(uris).size !== 3) fail(`calls shared an output file: ${uris.join(', ')}`);
    for (const uri of uris) await expectHash('png_default', uri);
  });

  return result;
}
