// The four benchmark scenarios of docs/design.md (Performance targets), through the public npm API.
// Node: `node crates/animateqr-wasm/bench/bench.mjs` (after scripts/build-npm.sh).
// Browser: bench/index.html imports `run` from this file.
// Unlike the native criterion benches, every scenario goes through the JS API,
// so the art ones include decoding the input picture and encoding the PNG.

export const TEXT = "https://example.com/animateqr";

// Deterministic photo-like RGBA: gradients plus LCG noise; `t` shifts it.
function picture(w, h, t = 0) {
  const px = new Uint8ClampedArray(w * h * 4);
  let seed = (0x12345678 + t) >>> 0;
  for (let y = 0, i = 0; y < h; y++) {
    for (let x = 0; x < w; x++, i += 4) {
      seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
      const n = (seed >>> 24) / 8 - 16;
      px[i] = 40 + (160 * x) / w + n;
      px[i + 1] = 60 + (120 * y) / h + n;
      px[i + 2] = 200 - (150 * ((x + y + 8 * t) % w)) / w + n;
      px[i + 3] = 255;
    }
  }
  return new Uint8Array(px.buffer);
}

const concat = (parts) => {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let o = 0;
  for (const p of parts) out.set(p, (o += p.length) - p.length);
  return out;
};
const u32be = (v) => new Uint8Array([v >>> 24, (v >>> 16) & 255, (v >>> 8) & 255, v & 255]);

function crc32(bytes) {
  let crc = ~0;
  for (const b of bytes) {
    crc ^= b;
    for (let k = 0; k < 8; k++) crc = (crc >>> 1) ^ (0xedb88320 & -(crc & 1));
  }
  return ~crc >>> 0;
}

// PNG with stored (uncompressed) deflate blocks, so decoding costs little.
export function encodePng(w, h, rgba) {
  const row = w * 4 + 1;
  const raw = new Uint8Array(h * row);
  for (let y = 0; y < h; y++) raw.set(rgba.subarray(y * w * 4, (y + 1) * w * 4), y * row + 1);
  const parts = [new Uint8Array([0x78, 0x01])];
  for (let i = 0; i < raw.length; i += 65535) {
    const n = Math.min(65535, raw.length - i);
    parts.push(new Uint8Array([i + n === raw.length ? 1 : 0, n & 255, n >> 8, ~n & 255, (~n >> 8) & 255]));
    parts.push(raw.subarray(i, i + n));
  }
  let a = 1, b = 0;
  for (const v of raw) {
    a = (a + v) % 65521;
    b = (b + a) % 65521;
  }
  parts.push(u32be(((b << 16) | a) >>> 0));
  const chunk = (type, data) => {
    const td = concat([new TextEncoder().encode(type), data]);
    return concat([u32be(data.length), td, u32be(crc32(td))]);
  };
  const ihdr = concat([u32be(w), u32be(h), new Uint8Array([8, 6, 0, 0, 0])]);
  return concat([
    new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr), chunk("IDAT", concat(parts)), chunk("IEND", new Uint8Array()),
  ]);
}

// Animated GIF, 3-3-2 palette, uncompressed LZW (9-bit codes, a clear code
// every 250 pixels so the code width never grows).
export function encodeGif(w, h, frames, delayCs = 4) {
  const le16 = (v) => [v & 255, v >> 8];
  const palette = [];
  for (let i = 0; i < 256; i++) palette.push((((i >> 5) & 7) * 255) / 7, (((i >> 2) & 7) * 255) / 7, ((i & 3) * 255) / 3);
  const parts = [new TextEncoder().encode("GIF89a"), new Uint8Array([...le16(w), ...le16(h), 0xf7, 0, 0, ...palette])];
  for (const rgba of frames) {
    const codes = [];
    for (let p = 0; p < w * h; p++) {
      if (p % 250 === 0) codes.push(256);
      const i = p * 4;
      codes.push((rgba[i] & 0xe0) | ((rgba[i + 1] >> 5) << 2) | (rgba[i + 2] >> 6));
    }
    codes.push(257);
    const data = new Uint8Array(Math.ceil((codes.length * 9) / 8));
    codes.forEach((c, k) => {
      const bit = k * 9;
      data[bit >> 3] |= (c << (bit & 7)) & 255;
      data[(bit >> 3) + 1] |= (c << (bit & 7)) >> 8;
    });
    const blocks = [];
    for (let i = 0; i < data.length; i += 255) {
      const n = Math.min(255, data.length - i);
      blocks.push(new Uint8Array([n]), data.subarray(i, i + n));
    }
    parts.push(
      new Uint8Array([0x21, 0xf9, 4, 0, ...le16(delayCs), 0, 0, 0x2c, 0, 0, 0, 0, ...le16(w), ...le16(h), 0, 8]),
      ...blocks, new Uint8Array([0]),
    );
  }
  parts.push(new Uint8Array([0x3b]));
  return concat(parts);
}

const now = () => globalThis.performance.now();

async function time(runs, f) {
  await f(); // warm-up
  const ms = [];
  for (let i = 0; i < runs; i++) {
    const t = now();
    await f();
    ms.push(now() - t);
  }
  ms.sort((x, y) => x - y);
  return ms[ms.length >> 1];
}

// Runs every scenario and reports `name  median ms` lines through `log`
// (awaited, so a page can repaint between scenarios).
export async function run(aqr, log) {
  const basic = await aqr.generate(TEXT, {}, "png");
  // default style: 8 px modules, 4-module quiet zone
  const area = (basic[16] << 24 | basic[17] << 16 | basic[18] << 8 | basic[19]) - 2 * 4 * 8;
  const big = encodePng(1200, 1200, picture(1200, 1200));
  const fitted = encodePng(area, area, picture(area, area, 1));
  const gif = encodeGif(480, 480, (function* () {
    for (let t = 0; t < 100; t++) yield picture(480, 480, t);
  })());
  const video = [0, 1, 2, 3].map((t) => picture(1280, 720, t));
  await log(`text ${JSON.stringify(TEXT)}, default options, code area ${area}x${area} px, input GIF ${gif.length} bytes`);

  const scenarios = [
    ["art_1200", 20, () => aqr.generate(TEXT, { art: { picture: big } }, "png")],
    ["art_redraw", 50, () => aqr.generate(TEXT, { art: { picture: fitted } }, "png")],
    ["gif_100x480", 3, () => aqr.generateGif(TEXT, {}, gif)],
    ["push_300x720p", 2, async () => {
      const b = await aqr.GifBuilder.create(TEXT, {});
      for (let i = 0; i < 300; i++) await b.pushFrame(video[i % 4], 1280, 720, 33);
      await b.finish();
    }],
    ["basic_png (reference: no picture)", 50, () => aqr.generate(TEXT, {}, "png")],
  ];
  for (const [name, runs, f] of scenarios) {
    await log(`${name.padEnd(34)} ${(await time(runs, f)).toFixed(1).padStart(9)} ms  (median of ${runs})`);
  }
}

// run only when Node executes this file (not when index.html imports it)
if (globalThis.process?.argv?.[1] && import.meta.url === (await import("node:url")).pathToFileURL(process.argv[1]).href) {
  const aqr = (await import(new URL("../pkg/node/animateqr_wasm.js", import.meta.url))).default;
  console.log(`node ${process.version}, ${process.platform} ${process.arch}`);
  await run(aqr, console.log);
}
