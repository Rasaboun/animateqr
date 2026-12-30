# animateqr

<p align="center">
  <img src="https://raw.githubusercontent.com/Rasaboun/animateqr/main/docs/readme/banner.webp" width="760" alt="Three QR codes for https://animateqr.com fanned out like cards: a laughing face, a frog that moves, and an egg frying in a pan">
</p>

QR codes that **scan**, **look good**, and **come out the same on every platform**.

- **Basic codes:** clean QR codes as PNG, JPEG or SVG.
- **Art codes:** a picture blended into the code. The picture shows through every data
  module around a small dot of true QR colour, while the finder, timing and alignment
  patterns stay solid so cameras can still lock on.
- **Logo codes:** a plain code with a picture whole in the middle, in a space left empty for it.
- **Video codes:** an animated GIF, or any stream of video frames, blended into the code
  frame by frame and written as an animated GIF.
- **A built-in scan check:** `check()` decodes a finished image and tells you whether it
  reads back as the text you encoded.

One Rust core, shipped as:

| Platform | Package |
|---|---|
| Rust | `animateqr` on crates.io |
| Browsers, workers, Node | `animateqr` on npm (WebAssembly, Promise-based) |
| iOS, macOS (Swift) | Swift package `Animateqr`: `https://github.com/Rasaboun/animateqr` (0.2.0 or later) |
| Android (Kotlin) | `animateqr.aar` on each GitHub release |
| React Native, with Expo or without | `animateqr-react-native` on npm (from the next release) |
| Command line | `animateqr-cli` (`cargo install animateqr-cli`) |

## Examples

Every code here reads as `https://animateqr.com`: try scanning one. Each row is one kind of code
at three dot sizes, from more picture to more code (see [Dot size](#dot-size)).

| | `dot_ratio` 0.3 | 0.55 (default) | 0.8 |
|---|---|---|---|
| **Art code** (PNG, from a picture) | <img src="https://raw.githubusercontent.com/Rasaboun/animateqr/main/docs/readme/picture-0.3.png" width="200" alt="Art QR code with a laughing face, dot ratio 0.3"> | <img src="https://raw.githubusercontent.com/Rasaboun/animateqr/main/docs/readme/picture-0.55.png" width="200" alt="Art QR code with a laughing face, dot ratio 0.55"> | <img src="https://raw.githubusercontent.com/Rasaboun/animateqr/main/docs/readme/picture-0.8.png" width="200" alt="Art QR code with a laughing face, dot ratio 0.8"> |
| **Video code** (GIF, from a GIF) | <img src="https://raw.githubusercontent.com/Rasaboun/animateqr/main/docs/readme/video-0.3.gif" width="200" alt="Animated QR code with an egg frying in a pan, dot ratio 0.3"> | <img src="https://raw.githubusercontent.com/Rasaboun/animateqr/main/docs/readme/video-0.55.gif" width="200" alt="Animated QR code with an egg frying in a pan, dot ratio 0.55"> | <img src="https://raw.githubusercontent.com/Rasaboun/animateqr/main/docs/readme/video-0.8.gif" width="200" alt="Animated QR code with an egg frying in a pan, dot ratio 0.8"> |
| **Video code, mono** (the code's two colours) | <img src="https://raw.githubusercontent.com/Rasaboun/animateqr/main/docs/readme/mono-0.3.gif" width="200" alt="Animated two-colour QR code with a bicycle, dot ratio 0.3"> | <img src="https://raw.githubusercontent.com/Rasaboun/animateqr/main/docs/readme/mono-0.55.gif" width="200" alt="Animated two-colour QR code with a bicycle, dot ratio 0.55"> | <img src="https://raw.githubusercontent.com/Rasaboun/animateqr/main/docs/readme/mono-0.8.gif" width="200" alt="Animated two-colour QR code with a bicycle, dot ratio 0.8"> |

Made with the CLI, for example
`animateqr video https://animateqr.com -o pan.gif --gif cooking.gif --dark 3a2008 --dot-ratio 0.3`.
To keep this page light the GIFs were then compressed with ffmpeg (fewer frames and colours);
every file still passes `animateqr check`. Emoji: [Noto Emoji](https://googlefonts.github.io/noto-emoji-animation/)
animations by Google, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), blended into the codes.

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

Set `GifOptions.compact` to `true` for a smaller 64-colour palette and to store
only changed pixels when that saves space. The QR colours stay exact. Use
`fit_gif(&bytes, max_bytes)?` to fit a generated GIF into a byte budget by
keeping fewer frames. Use `check_gif(&bytes, code.text())?` to check the finished animation
at full and half size. The result gives the first failing frame number or the
total frame count if all passed.

### JavaScript

Every function returns a Promise.

**Node:**

```js
import { generate, generateSvg, generateGif, fitGif, check, checkGif } from "animateqr";

const png = await generate("https://example.com", { art: { picture: photoBytes } }, "png");
const svg = await generateSvg("https://example.com", { modulePx: 10 });
const gif = await generateGif("https://example.com", { compactGif: true }, gifBytes);
const { passed } = await check(png, "https://example.com");
const download = await fitGif(gif, 9_999_999);
const animation = await checkGif(download, "https://example.com");
if (!animation.passed) console.warn("Check frame", animation.checkedFrames);
```

**Browsers and workers:** load the WebAssembly once with the default export before calling anything:

```js
import init, { generate } from "animateqr";

await init();
const png = await generate("https://example.com", {}, "png");
```

Video frames can be pushed one at a time with `GifBuilder` (`pushFrame` takes `ImageData.data`).
`fitGif()` leaves a generated GIF within budget unchanged. Otherwise it reduces
the frame rate while keeping duration and dimensions. It rejects if it cannot
fit at least two frames. Keep the original in case the user prefers smoother motion.
`checkPreview()` checks a rendered preview at full and half size.
`check()` reads only the first frame of a GIF. `checkGif()` stops at the first
failure and sets `failedAtHalfSize` if that frame passed at full size.
TypeScript types are included. The generated types use `Symbol.dispose`, so set `lib` to
`esnext` or turn on `skipLibCheck`.

### Swift (iOS, macOS)

```swift
import Animateqr

let png = try generate(text: "https://example.com", options: Options(modulePx: 10), format: .png)
let art = try generate(text: "https://example.com",
                       options: Options(art: ArtOptions(picture: photoData)),
                       format: .jpeg(quality: 90))
let report = try check(image: png, expectedText: "https://example.com")  // .passed, .lowContrast

let writer = try GifWriter(text: "https://example.com", options: Options())
try writer.pushFrame(rgba: frameData, width: 640, height: 480, delayMs: 40)
let gif = try writer.finish()
```

Errors arrive as `AnimateqrError` (`.InvalidOption(message:)`, `.DataTooLong(message:)`, …),
each with the library's own message. To add it in Xcode, choose File › Add Package Dependencies,
paste `https://github.com/Rasaboun/animateqr` and pick Up to Next Major Version from 0.2.0
(0.1.0 shipped only as a zip). In a `Package.swift`:

```swift
.package(url: "https://github.com/Rasaboun/animateqr", from: "0.2.0"),
// in the target's dependencies:
.product(name: "Animateqr", package: "animateqr"),
```

The package carries a privacy manifest: it declares file timestamp access (reason `C617.1`),
which Rust's standard library references, and no tracking or data collection. To build it
yourself, run `crates/animateqr-ffi/scripts/build-apple.sh` (needs Xcode).

### Kotlin (Android)

```kotlin
import io.github.rasaboun.animateqr.*

val png = generate("https://example.com", Options(modulePx = 10u), Format.Png)
val report = check(png, "https://example.com")  // .passed, .lowContrast
val gif = GifWriter("https://example.com", Options()).use { w ->
    w.pushFrame(frameRgba, 640u, 480u, 40u)
    w.finish()
}
```

Errors are `AnimateqrException` subclasses (`InvalidOption`, `DataTooLong`, …) whose
`message` is the library's own wording. Add `animateqr.aar` from a release to your app,
plus JNA, which the bindings use to reach the native library:

```kotlin
dependencies {
    implementation(files("libs/animateqr.aar"))
    implementation("net.java.dev.jna:jna:5.19.1@aar")
}
```

The AAR carries R8 keep rules for JNA and the bindings, so release builds that shrink code
keep what JNA looks up by name. Its native libraries are aligned for 16 KB memory pages
(Android 15+). To build it yourself, run `crates/animateqr-ffi/scripts/build-android.sh`
(needs the Android NDK and cargo-ndk).

**On both platforms:**
- Every option is optional; leaving one out uses the library default.
- Calls are synchronous. A basic code takes milliseconds, a large art code or a GIF much
  longer, so call them off the main thread.
- The Swift and Kotlin code is generated with [UniFFI](https://github.com/mozilla/uniffi-rs)
  from `crates/animateqr-ffi`; none of it is written by hand.

### React Native

```tsx
import { check, generate } from 'animateqr-react-native';

const uri = await generate('https://example.com', { art: { picture: photoUri } }); // a file:// URI
const { passed } = await check(uri, 'https://example.com');
// <Image source={{ uri }} />
```

The same options as the npm package; pictures and outputs are `file://` URIs. It works in Expo
apps (development builds and EAS, not Expo Go) and in plain React Native apps, on React Native
0.80 or later (Expo SDK 54 or later). It ships on npm from the next release; until then, build it from source as
[`bindings/react-native/README.md`](bindings/react-native/README.md) explains.

### CLI

```bash
animateqr basic "https://example.com" -o qr.svg
animateqr logo  "https://example.com" --picture logo.png -o qr.png
animateqr art   "https://example.com" --picture photo.jpg -o qr.png
animateqr video "https://example.com" --gif clip.gif -o qr.gif
animateqr check qr.png "https://example.com"
```

The CLI checks every code it writes. If a check fails, it still writes the file, prints a
warning and exits with code 2.

## Dot size

Each data module of an art code keeps a dot of true QR colour in its middle, square unless you
ask for [round ones](#round-shapes); the rest of the module shows the picture. `dot_ratio` sets the dot's width as a share of the module: 0.2 to
1.0, default 0.55. It is `dotRatio` in JavaScript, Swift and Kotlin and `--dot-ratio` in the CLI.

- Smaller dots show more of the picture. Larger dots keep the code readable when it is small,
  far away or blurred.
- **In colour** the dot is exactly `module_px × dot_ratio` wide and always centred. Pixels on
  its edge that it only partly covers mix the QR colour and the picture by the share covered,
  so every change of `dot_ratio` changes the code. At the default 8 px module, 0.55 draws a
  4.4 px dot: 4 px of QR colour with a faint edge. Only 1.0 gives the plain code.
- **In mono** the code keeps its two colours, so the dot is whole pixels: the centred size
  nearest to `module_px × dot_ratio`, ties going to the larger dot. It is even in an even module
  and odd in an odd one, so a mono dot moves in steps of 2 px. In an 8 px module it can only be
  2, 4, 6 or 8 px, and from 0.875 up it fills the module: the plain code.

  | Module size (px) | 8 | 9 | 10 | 11 | 12 | 16 | 32 |
  |---|---|---|---|---|---|---|---|
  | Colour dot at the default 0.55 (px) | 4.4 | 4.95 | 5.5 | 6.05 | 6.6 | 8.8 | 17.6 |
  | Mono dot at the default 0.55 (px) | 4 | 5 | 6 | 7 | 6 | 8 | 18 |

- SVG output draws the same dots as vector squares. Colour dot edges that fall between pixels
  are drawn smooth, like the blended pixels of the raster output.
- The default passes the scan stress tests at every module size, in colour and mono. Below
  0.55 some sizes fail (0.5 fails at 9 and 10 px), so run `check()` on those codes. See
  `docs/tuning.md`.

## Round shapes

Three options round a code's shapes, together or alone. All are `square` by default:

| | JavaScript, Swift, Kotlin | CLI | Values | What it rounds |
|---|---|---|---|---|
| `module_shape` | `moduleShape` | `--module-shape` | `round` | the modules of a plain code, the dots of an art or video code |
| `finder_shape` | `finderShape` | `--finder-shape` | `round`, `rounded` | the three finder patterns in the corners |
| `picture_corners` | `art.pictureCorners` | `--picture-corners` | `rounded` | the corners of an art or video code's picture |

```sh
animateqr basic "https://example.com" -o code.png --module-shape round --finder-shape round
animateqr art "https://example.com" -o art.png --picture photo.jpg --module-shape round --dot-ratio 0.62
```

- **Art codes need a larger `dot_ratio` with round dots.** The ratio is a round dot's diameter, so
  it covers about a fifth less than a square dot of the same width: 0.62 covers as much as a square
  dot at 0.55. Round dots pass the scan stress tests at every module size from 0.6 in colour and
  0.67 in mono. The default 0.55, tuned for square dots, fails them in some modules of 9 to 11 px.
- In mono a round dot is whole pixels, so it only looks round from about 4 px across. Even at 1.0
  the picture shows in the corners between the dots.
- **Round finder patterns** are a frame with round corners around a centre: a disc for `round`, a
  square with round corners for `rounded`. In an art code `rounded` also rounds the small alignment
  patterns. Phone readers and
  ZXing find them by their centre. One of our two reference decoders, rqrr, needs the frame's square
  corners and can't read these codes directly, nor can apps built on it or on quirc, which it is
  based on. `check()` squares the corners on a copy first; it does so for upright images, like the
  ones the library writes, not for tilted photos.
- The timing patterns of an art code, the dashed lines between the corners, stay square; round ones
  failed the scan tests.

## Logos

A logo sits whole and unblended in the middle of a plain code, with a module of empty space around it:

```rust
let code = Code::encode("https://example.com", &EncodeOptions::for_logo())?;
let image = Renderer::cpu().render_logo(&code, &Style::default(), &logo, &LogoOptions::default())?;
```

```js
await generate("https://example.com", { logo: { picture: logoBytes, corners: "rounded" } }, "png");
```

- **`size`** is the side of the square the logo is fitted into, as a share of the code's: 0.1 to 0.3,
  default 0.25. **`corners`** is `square` (the default) or `rounded`.
- See-through parts of the logo show the light colour. Colours and [round shapes](#round-shapes) work
  as in any plain code.
- **The modules under the logo are lost**, and error correction makes up for them. So the code gets
  level H, the strongest, and at least version 3. If you set a lower level or a version yourself, a
  logo that covers too much is refused rather than drawn into a code that may not scan.
- It works for PNG, JPEG and SVG, not for GIFs, nor together with a blended picture.
- Don't use a QR code as the logo: a reader may pick that one.

## Margin

`quiet_zone` (`quietZone`, `--quiet-zone`) is the empty margin around the code, in modules: 0 to 16,
default 4, which is what the QR standard asks for. Scanners find a code by that empty space. With less
than 4, put the code on a plain light background: with no margin at all, codes on a black or a busy
background failed our scan tests. So did coloured codes read straight from a file that ends at the
code, as when someone uploads the image to a scanner app; one module of margin is enough there.
`check()` sees only the image, not what you put around it.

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

A fully transparent light colour also allows a light code for dark backgrounds, like white
modules printed straight onto a photo: for example `--dark ffffff --light 00000000` in the CLI.
`check()` reads it over black, so its pass means the code reads on a dark background, not on
white. iPhones and Google's ML Kit barcode reader read plain light codes; many ZXing-based
Android scanner apps don't, so prefer a dark code on a light background when every phone must
read it. Light *art* codes, whose bright modules are small dots, read reliably only on iPhones
in our tests. In an art code the clear modules show the picture, so the picture does half the
work: dark enough under a white code, light enough under a dark one. `--brightness` is the
usual fix.

That is strong evidence a code scans, but it is not a promise about every phone camera, print
size or lighting. Smaller dots than the default (`dot_ratio` below 0.55) look more like the
picture and scan less reliably, so check them. See `docs/tuning.md`.

## Same output everywhere

With the same library version and the same input pixels, the output bytes (PNG, JPEG, GIF,
SVG) are identical on every platform. Drawing uses integer maths. CI compares output hashes on
Linux, macOS and WebAssembly.

## Safety with untrusted input

Pictures and GIFs are decoded with size limits (`Limits`: 4096 × 4096 per picture or frame,
1000 frames, 2 × 10⁹ pixels in total by default). These are checked before any large
allocation. The core crate has no `unsafe` code.

## Credits

Art and video codes build on the idea in
[“Halftone QR Codes”](https://doi.org/10.1145/2508363.2508408) by Hung-Kuo Chu,
Chia-Sheng Chang, Ruen-Rone Lee and Niloy J. Mitra (ACM Transactions on Graphics 32(6),
SIGGRAPH Asia 2013). QR encoding is done by [fast_qr](https://github.com/erwanvivien/fast_qr),
which follows ISO/IEC 18004, and `check()` decodes with [rqrr](https://github.com/WanzenBug/rqrr).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option.

The packages also contain code from other projects, each under its own licence; every
package ships their notices. The Swift package and the Android library contain code from
UniFFI, the tool that generates the bindings, under the Mozilla Public License 2.0, and the
Android library needs JNA, which animateqr uses under the Apache License 2.0. All other
compiled-in code is under permissive licences (MIT, Apache-2.0, ISC, Zlib, Unicode-3.0). See
`bindings/THIRD-PARTY-NOTICES` (Swift and Android) and
`crates/animateqr-wasm/THIRD-PARTY-NOTICES` (npm).
