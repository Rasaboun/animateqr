// Smoke test of the built npm package (run scripts/build-npm.sh first).
// Loads the entry that package.json's "node" export condition points to.
import { readFileSync } from "node:fs";

const pkg = new URL("../pkg/", import.meta.url);
const { exports } = JSON.parse(readFileSync(new URL("package.json", pkg)));
const aqr = (await import(new URL(exports["."].node.default, pkg))).default;

let failed = false;
const ok = (cond, what) => {
  console.log(`${cond ? "ok  " : "FAIL"} ${what}`);
  failed ||= !cond;
  if (!cond) process.exitCode = 1;
};
const rejects = async (promise, needle, what) => {
  try {
    await promise;
    ok(false, `${what} (resolved)`);
  } catch (e) {
    ok(typeof e === "string" && e.includes(needle), `${what}: ${e}`);
  }
};

const png = await aqr.generate("héllo https://x.io/?a=1&b=2", {}, "png");
ok(png instanceof Uint8Array && png[1] === 0x50, "generate png");
const r = await aqr.check(png, "héllo https://x.io/?a=1&b=2");
ok(r.passed === true && r.decodedText === "héllo https://x.io/?a=1&b=2", "check passes and round-trips text");

const art = { ecLevel: "H", dark: [20, 20, 60, 255], light: [250, 250, 240, 255], art: { picture: png, fit: "cover", color: "mono", dotRatio: 0.75 }, limits: { maxTotalPixels: 4e6 } };
const jpeg = await aqr.generate("art", art, "jpeg", 80);
ok(jpeg[0] === 0xff && jpeg[1] === 0xd8, "art jpeg");
ok((await aqr.check(jpeg, "art")).passed, "art jpeg scans");

const svg = await aqr.generateSvg("hello", {});
ok(svg.startsWith("<svg") || svg.startsWith("<?xml"), "generateSvg basic");
ok((await aqr.generateSvg("hello", art)).includes("data:image/png;base64,"), "generateSvg art embeds the picture");

// 1x1 white PNG: decodes, but holds no code
const blank = Uint8Array.from(atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGP4DwABAQEAsTj2FAAAAABJRU5ErkJggg=="), (c) => c.charCodeAt(0));
const none = await aqr.check(blank, "hello");
ok(none.passed === false && none.decodedText === null, "check on a blank image gives decodedText null");

ok((await aqr.generate("hello", { art: undefined, limits: null, modulePx: undefined }, "png")).length > 0, "undefined/null options mean defaults");

const b = await aqr.GifBuilder.create("hello", { repeat: 0 });
const frame = new Uint8ClampedArray(32 * 32 * 4).fill(200); // like ImageData.data
await Promise.all([b.pushFrame(frame, 32, 32, 40), b.pushFrame(frame, 32, 32, 40)]);
const gif = await b.finish();
ok(String.fromCharCode(...gif.slice(0, 6)) === "GIF89a", "GifBuilder");
await rejects(b.finish(), "finished", "finish twice rejects");
const again = await aqr.generateGif("hello", {}, gif);
ok(String.fromCharCode(...again.slice(0, 3)) === "GIF", "generateGif");
const compact = await aqr.generateGif("hello", { compactGif: true }, gif);
ok(compact.length < again.length, "compactGif reduces the file size");
const unchanged = await aqr.fitGif(compact, compact.length);
ok(Buffer.from(unchanged).equals(compact), "fitGif preserves a GIF within budget");
await rejects(aqr.fitGif(compact, 1), "file size", "fitGif rejects an impossible budget");
const animation = await aqr.checkGif(compact, "hello");
ok(animation.passed && animation.checkedFrames === 2 && !animation.failedAtHalfSize, "checkGif verifies both frames");
await rejects(aqr.checkGif(png, "hello"), "unreadable image", "checkGif rejects non-GIF input");

// Mid-grey then black. Tiny dots pass at full size but disappear on the
// second frame when the code is reduced. Increasing the dots fixes both.
async function twoFrames(dotRatio) {
  const writer = await aqr.GifBuilder.create("https://animateqr.com", {
    modulePx: 8, version: 6, compactGif: true, art: { dotRatio },
  });
  for (const v of [112, 0]) await writer.pushFrame(new Uint8Array([v, v, v, 255]), 1, 1, 100);
  return writer.finish();
}
const fragile = await twoFrames(0.2);
const black = await aqr.generate("https://animateqr.com", {
  modulePx: 8, version: 6, art: { picture: blank, dotRatio: 0.2, brightness: 0 },
}, "png");
const preview = await aqr.checkPreview(black, "https://animateqr.com");
ok(!preview.passed && preview.failedAtHalfSize, "preview detects small dots lost at half size");
ok((await aqr.check(fragile, "https://animateqr.com")).passed, "first frame alone passes");
const weak = await aqr.checkGif(fragile, "https://animateqr.com");
ok(!weak.passed && weak.checkedFrames === 2 && weak.failedAtHalfSize, "checkGif catches the weak second frame");
ok((await aqr.checkGif(await twoFrames(0.55), "https://animateqr.com")).passed, "larger dots pass at both sizes");

await rejects(aqr.generate("hello", { modulePx: 2 }, "png"), "module_px", "bad modulePx rejects");
await rejects(aqr.generate("hello", {}, "jpeg", 300), "quality", "jpegQuality 300 rejects");
await rejects(aqr.generate("hello", { ecLevel: "X" }, "png"), "ecLevel", "bad ecLevel rejects (names the field)");
await rejects(aqr.generate("", {}, "png"), "text", "empty text rejects");
await rejects(aqr.generate("hello", { art: { fit: "fill" } }, "png"), "art.fit", "bad art.fit rejects (names the path)");

// Wrong argument types must reject the Promise, not throw synchronously,
// hang, or escape as an uncaught exception.
process.on("uncaughtException", (e) => ok(false, `uncaught exception: ${e}`));
const settles = (p, ms = 3000) =>
  Promise.race([p.then(() => "resolved", () => "rejected"), new Promise((r) => setTimeout(() => r("hung"), ms))]);
const callRejects = async (fn, what) => {
  let outcome;
  try {
    outcome = await settles(fn());
  } catch {
    outcome = "threw";
  }
  ok(outcome === "rejected", `${what} rejects (${outcome})`);
};
await callRejects(() => aqr.check(null, "hello"), "check(null)");
await callRejects(() => aqr.generateGif("hello", {}, undefined), "generateGif(undefined)");
const b2 = await aqr.GifBuilder.create("hello", {});
await callRejects(() => b2.pushFrame(null, 1, 1, 10), "pushFrame(null)");
await callRejects(() => aqr.generate(42, {}, "png"), "generate(42)");
await callRejects(() => aqr.generate("hello", {}), "generate without format");

// The largest codes exceed the 4096 px picture limit; check must read them.
const big = await aqr.generate("hello", { version: 40, modulePx: 24 }, "png");
ok((await aqr.check(big, "hello")).passed, "check reads a 4440 px code");

process.exit(failed ? 1 : 0);
