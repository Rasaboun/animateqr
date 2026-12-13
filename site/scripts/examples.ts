// Run with Bun before Vite copies public/. Check the exact bytes we ship.
import { checkGif, checkPreview, generate, generateGif } from "animateqr";
import { examples, EXAMPLE_TEXT, previewPath, previewModulePx } from "../src/lib/examples";
import { animatedOptions, defaultSettings, toOptions } from "../src/lib/settings";

for (const example of examples) {
  const { id, animated, dark } = example;
  const source = await Bun.file(`public/emoji/${id}.${animated ? "gif" : "webp"}`).bytes();
  // At 0.40 the heart box fails the half-size check. Keep these ratios local to the cards.
  const settings = { ...defaultSettings, dark, look: "picture" as const, dotRatio: animated ? 0.45 : 0.35 };
  const opts = { version: 6, modulePx: previewModulePx(example) };
  const bytes = animated
    ? await generateGif(EXAMPLE_TEXT, { ...animatedOptions(settings), ...opts }, source)
    : await generate(EXAMPLE_TEXT, { ...toOptions(settings, source), ...opts }, "png");
  const report = animated ? await checkGif(bytes, EXAMPLE_TEXT) : await checkPreview(bytes, EXAMPLE_TEXT);
  if (!report.passed || ("checkedFrames" in report && Number(report.checkedFrames) < 2)) {
    throw new Error(`Invalid landing card ${id}: ${JSON.stringify(report)}`);
  }
  await Bun.write("public" + previewPath(example), bytes);
}
