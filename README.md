# animateqr

QR codes that **scan**, **look good**, and **come out the same on every platform**.

- **Basic codes:** clean QR codes as PNG, JPEG or SVG.
- **Art codes:** a picture blended into the code. The picture shows through every data
  module around a small dot of true QR colour, while the finder, timing and alignment
  patterns stay solid so cameras can still lock on.
- **Video codes:** an animated GIF, or any stream of video frames, blended into the code
  frame by frame and written as an animated GIF.
- **A built-in scan check:** `check()` decodes a finished image and tells you whether it
  reads back as the text you encoded.

One Rust core, shipped as:

| Platform | Package |
|---|---|
| Rust | `animateqr` on crates.io |
| Browsers, workers, Node | `animateqr` on npm (WebAssembly, Promise-based) |
| iOS, Android, anything with a C ABI | static/dynamic library + `animateqr.h` (`libanimateqr.a` in the XCFramework, `libanimateqr_ffi.so` on Android) |
| Command line | `animateqr-cli` (`cargo install animateqr-cli`) |

## Quick start

### Rust

```rust
use animateqr::{check, png, ArtOptions, Code, EncodeOptions, Limits, Picture, Renderer, Style};

let code = Code::encode("https://example.com", &EncodeOptions::default())?;
let picture = Picture::decode(&std::fs::read("photo.jpg")?, &Limits::default())?;
let image = Renderer::cpu().render_art(&code, &Style::default(), &picture, &ArtOptions::default())?;
assert!(check(&image, code.text()).passed);
std::fs::write("qr.png", png(&image)?)?;
```

Animated codes take frames one at a time, so memory stays flat however long the video is:

```rust
let mut gif = Renderer::cpu().gif_writer(&code, &style, &ArtOptions::default(), file, &GifOptions::default())?;
for (frame, delay_ms) in frames {
    gif.push_frame(&frame, delay_ms)?;
}
gif.finish()?;
```

### JavaScript

Every function returns a Promise.

**Node:**

```js
import { generate, generateSvg, generateGif, check } from "animateqr";

const png = await generate("https://example.com", { art: { picture: photoBytes } }, "png");
const svg = await generateSvg("https://example.com", { modulePx: 10 });
const gif = await generateGif("https://example.com", {}, gifBytes);
const { passed } = await check(png, "https://example.com");
```

**Browsers and workers:** load the WebAssembly once with the default export before calling anything:

```js
import init, { generate } from "animateqr";

await init();
const png = await generate("https://example.com", {}, "png");
```

Video frames can be pushed one at a time with `GifBuilder` (`pushFrame` takes `ImageData.data`).
TypeScript types are included. The generated types use `Symbol.dispose`, so set `lib` to
`esnext` or turn on `skipLibCheck`.

### C (iOS, Android)

```c
#include "animateqr.h"

AnimateqrRenderer *r = animateqr_renderer_new();
AnimateqrOptions o = animateqr_options_default();
AnimateqrBuffer out;
if (animateqr_generate(r, "https://example.com", &o, 0 /* PNG */, 90, &out) == ANIMATEQR_OK) {
    /* use out.data / out.len */
    animateqr_buffer_free(out);
} else {
    fprintf(stderr, "%s\n", animateqr_last_error());
}
animateqr_renderer_free(r);
```

`scripts/build-ios.sh` builds an XCFramework, and `scripts/build-android.sh` builds `.so`
files for each Android ABI. Both are in `crates/animateqr-ffi`.

### CLI

```bash
animateqr basic "https://example.com" -o qr.svg
animateqr art   "https://example.com" --picture photo.jpg -o qr.png
animateqr video "https://example.com" --gif clip.gif -o qr.gif
animateqr check qr.png "https://example.com"
```

The CLI checks every code it writes. If a check fails, it still writes the file, prints a
warning and exits with code 2.

## What the scan check promises

Every output format and mode in the test suite decodes with **two independent reference
decoders** (rqrr and rxing). It also decodes after these degradations: half size, JPEG at
quality 70, and a slight blur. `check()` runs one of those decoders at run time.

Faint codes are refused twice. Drawing needs the light colour to be at least 20% brighter
than the dark one (20% is the lowest passing contrast grade in ISO/IEC 15415). And
`check()` fails any code whose darkest and lightest pixels, measured within the code itself, differ by less than 20%,
because software decoders read faint codes that phone cameras often miss.

`check()` also fails a code whose light colour is less than 2.5 times as bright as its dark
one, for example a mid-tone blue such as `#3b82f6` on white. Such codes can be drawn, and
most phone cameras likely read them, but ZXing-based readers (many Android scanner apps and
the zxing-js browser library) miss them when reading a saved image. `ScanReport::low_contrast`
tells you when this or the 20% rule is why a check failed. For the widest support, use a
darker dark colour.

That is strong evidence a code scans, but it is not a promise about every phone camera, print
size or lighting. Smaller dots than the default (`dot_ratio` below 0.6) look more like the
picture and scan less reliably, so check them. See `docs/tuning.md`.

## Same output everywhere

With the same library version and the same input pixels, the output bytes (PNG, JPEG, GIF,
SVG) are identical on every platform. Drawing uses integer maths. CI compares output hashes on
Linux, macOS and WebAssembly.

## Safety with untrusted input

Pictures and GIFs are decoded with size limits (`Limits`: 4096 × 4096 per picture or frame,
1000 frames, 2 × 10⁹ pixels in total by default). These are checked before any large
allocation. The core crate has no `unsafe` code.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option.
