# animateqr design

What animateqr does, the rules it follows, and why. This records final decisions. Measurements
behind some of them are in [`tuning.md`](tuning.md) and [`benchmarks.md`](benchmarks.md).

## Purpose

animateqr is an open-source QR code generator for other developers. They call it from a
browser, a server, an iOS or Android app, or the command line. It produces QR codes that
**scan, look good, and come out the same on every platform**.

**Three kinds of code:**
- **Basic:** dark and light modules.
- **Art:** a picture blended into the code. The picture stays visible and the code still scans.
- **Animated:** a GIF, or a stream of video frames, blended into the code frame by frame.

**Sources:**
- QR rules: ISO/IEC 18004.
- The art idea: "Halftone QR Codes" (Chu et al., SIGGRAPH Asia 2013).

**Out of scope:**
- decoding video files: the host app decodes video and pushes frames;
- content helpers (Wi-Fi, vCard);
- AI models.

**Must never happen:**
- returning a code that does not scan without saying so;
- crashing or exhausting memory on hostile input.

## Packages

| Package | For | Ships as |
|---|---|---|
| `animateqr` | Rust; the core every other package wraps | crates.io |
| `animateqr-wasm` | browsers, workers, Node | npm `animateqr`. Every call returns a Promise |
| `animateqr-ffi` | iOS and macOS (Swift), Android (Kotlin) | Swift package installed by this repository's URL (each release tag carries its manifest); Android AAR attached to GitHub releases |
| `animateqr-cli` | shell and scripts | `cargo install animateqr-cli` |
| `animateqr-react-native` | React Native apps, with Expo or without | npm. A TurboModule over the Swift and Kotlin bindings, with their compiled files inside; files in and out as `file://` URIs |

**Platform and dependency rules:**
- **Rust:** edition 2024, minimum version 1.88.
- **Dependencies:** pure Rust only (no C libraries), so every target builds with plain Cargo.
- **WebAssembly:** single-threaded.
- **Native:** the `parallel` feature draws GIF frames on several threads.

## Encoding

- **Encoder:** `fast_qr`, behind the library's own types. `EcLevel` (L, M, Q, H) and the
  version (1 to 40, or automatic) never expose the encoder crate, so swapping it is not a
  breaking change.
- **Each module has a role:**
  - *function*: finder squares and their separators, timing lines, alignment squares, format
    and version information, the dark module;
  - *data*: everything else.

  Rule: every module that is not data is function. The version and the roles always come from
  the code actually generated, never from the requested options.
- **Text:** byte, numeric or alphanumeric mode, whichever is densest for the whole text. There
  is no mixed-mode segmentation and no ECI header; text is UTF-8.

## Options and sizes

- **`module_px`:** 4 to 32 pixels per module, default 8. Art codes need at least 8.
- **Quiet zone:** 0 to 16 modules, default 4, the least ISO/IEC 18004 asks for. Below 4 the code's
  surroundings must do the margin's work, and `check()` cannot see them.
- **Output side:** `(modules + 2 × quiet_zone) × module_px` pixels. The largest code, version 40
  at 32 px with a 16-module margin, is 6688 px.
- **Colours:** RGBA, default black on white.
  - The light colour may be transparent.
  - The dark colour must not be fully transparent.
  - The light colour must be at least **20% brighter** than the dark one, measured as BT.601
    luma after compositing over white. 20% is the lowest passing contrast grade in
    ISO/IEC 15415.
  - **Light codes:** when the light colour is fully transparent, the dark colour may instead
    be at least 20% brighter than it after compositing over black. That is a code for dark
    backgrounds, such as white modules printed straight onto a photo: the QR standard's dark
    modules are the bright ones. Any other light colour keeps the usual order, so swapped
    colours that are opaque or nearly so are refused. GIF output needs opaque colours.
  - **Who reads light codes** (tested 2026-12-17 on rendered images laid on photos, and with
    one phone, not Android, from a screen): Apple Vision and the phone read every plain and
    art light code. Google's ML Kit barcode reader, run on the images in an Android emulator,
    read every plain light code (14 of 14) but only 11 of 18 art ones: their bright modules
    are small dots, and whether it reads one changes with the dot size and the text. Android
    camera apps through a real lens were not tested. ZXing read none, and with its inverted
    option only those on dark backgrounds, not on a mid-bright photo. So `check()` passing a
    light art code is weaker evidence for Android than for iPhones.
- **Every option has its own default.** Leaving it out uses the library default. That is the
  single source of truth for every package.

## Art codes

1. **Fit the picture to the code area:**
   - `Contain` (default): the whole picture, padded with the light colour;
   - `Cover`: fills the area, cropped at the centre.
2. **Adjust it:** contrast and brightness, each 0 to 4, where 1 leaves it unchanged.
3. **Colour mode:**
   - `Color` keeps the picture's colours;
   - `Mono` turns it into the code's two colours, split at mid-brightness (128). Transparent
     areas and padding count as white, so they stay light.
4. **Draw each module:**
   - *function* modules are filled with the QR colour;
   - *data* modules get a centred **dot** in the true QR colour, and the rest of the module
     shows the picture.
   - The QR colour is laid over the picture with Porter-Duff "over", as the SVG draws it: an
     opaque colour covers the picture, a see-through one lets it show, and a fully transparent
     one leaves it unchanged. So a clear light colour shows the picture in the light modules
     rather than cutting holes in it.
   - In colour the dot is exactly `module_px × dot_ratio` wide, centred: it spans
     `(module_px − width) / 2` to `(module_px + width) / 2` on both axes. Each pixel of the
     module gets the share of it the dot covers on each axis; their product, × 255 and rounded,
     is the weight of the QR colour in that pixel. The QR colour counts by its weight times its
     alpha: with `s = qr alpha × weight`, `a = picture alpha × (65025 − s)` and `b = s × 255`,
     each colour channel is `(picture × a + qr × b + (a + b) × 127 / 255) / (a + b)` and the
     alpha is `(a + b + 32512) / 65025` (the picture pixel when `a + b` is 0). For opaque
     colours that is `(picture × (255 − weight) + qr × weight + 127) / 255`, and a see-through
     colour's invisible RGB never tints the result. Function modules and whole dot pixels have
     weight 255, so an opaque QR colour is the colour itself; weight 0 is the picture pixel, so
     a dot whose edges fall on whole pixels has no mixed pixels.
   - In mono the code keeps its two colours, so the dot is whole pixels: the side with equal
     margins nearest to `module_px × dot_ratio`, ties going to the larger dot (a margin within a
     thousandth of a pixel of a half counts as the half). Its size has the parity of the module
     (2, 4, 6 or 8 px in an 8 px module; 3, 5, 7 or 9 px in a 9 px one) and its offset is
     `(module_px − side) / 2`.
   - With `Style::module_shape` `Round`, a dot is a centred circle whose diameter is the width the
     square dot would have, in both colour modes. In mono it is the pixels whose centres are inside
     the circle. The SVG draws it as two half-circle arcs. It covers π/4 of the square dot, so it
     needs a larger `dot_ratio` to scan as well: 0.62 covers what a square dot does at 0.55. The
     default ratio does not change with the shape, so that `dot_ratio` always means the same width
     (see [`tuning.md`](tuning.md)).
   - SVG draws the same square dots as vectors over the embedded picture, at the same width;
     when the colour dot's edges fall between pixels, its paths use
     `shape-rendering="geometricPrecision"` so viewers smooth them like the raster's mixed pixels.
   - `dot_ratio` is 0.2 to 1.0, default 0.55. Colour dots pass the scan tests at every module
     size from 0.52 up (0.51 fails at 9 and 10 px); 0.55 keeps a margin above that edge (see
     [`tuning.md`](tuning.md)). Smaller
     dots show more of the picture; larger dots keep the code readable when it is small, far
     away or blurred.
5. **The quiet zone** stays plain light colour.

**Transparency:**
- Picture pixels are laid over the light colour with Porter-Duff "over".
- With a see-through light colour, transparent picture areas stay see-through.
- With a clear light colour and a white dark one, an art code is a light code drawn on the
  picture: white modules over the photo, readable where the photo is dark.
- The SVG lays the picture over a background rectangle in the light colour. With a light
  colour that is partly see-through (neither clear nor opaque), transparent and padded picture
  areas show that colour twice in the SVG and once in the raster.

## Shapes

`Style::module_shape` is `Square` (default) or `Round`, `Style::finder_shape` one of these or `Rounded`,
and `ArtOptions::picture_corners` `Square` (default) or `Rounded`.

- **Modules:** every dark module of a plain code outside its finder patterns is a circle as wide as
  the module. In an art code the option shapes the dots; timing, alignment and format modules stay
  square, because round ones fail the scan tests at 8 px.
- **Finder patterns:** a 7-module frame with corners of radius 2 modules, a 5-module hole with corners
  of radius 1, and a 3-module disc. It is drawn as one shape, not module by module, because the round
  frame crosses modules that are light in the grid. Full circles made rxing miss a few codes.
- **`Rounded`** finder patterns have the same frame and hole around a 3-module square with corners of
  radius 1. In an art code the alignment patterns follow: a dark 5-module square with corners of 1.5, a
  light 3-module one with corners of 1 and a dark disc. Plain codes keep theirs, whose modules are
  drawn like all others. The timing lines always stay square.
- **Picture corners** are cut with a radius of 3 modules, at most half the picture's shorter side, and
  show the light colour outside. The dots there stay, so no module is lost.
- **Checking round finder patterns:** `rqrr`, which `check()` uses, locates a code by the frame's
  corners: rounding them by half a module already breaks version 1 codes. So when the normal reads
  fail, `check()` looks for upright finder patterns by the 1:1:3:1:1 rhythm of their middle row and
  column, and compares every module of the 7 × 7 pattern off its diagonals. Where three of
  one size sit as a code's corners do, it reads a copy with their frames drawn square. Others, such as
  those of a QR code in the picture, stay as they are. The contrast rules still use the original pixels.
- **Edges:** a pixel's weight is the share of it the shape covers × 255, rounded, and mixes the dark
  colour over the light one. In an art code, a round finder pattern lies on light squares laid over
  the picture; in mono its pixels are whole, by their centres. With a see-through dark colour, round
  shapes are therefore laid over the light colour, as in the SVG, where a square module of a plain
  raster code replaces it.
- **Same bytes everywhere:** the share is summed over 128 thin rows of the pixel, each as long as the
  shape's chord at its middle. That needs only `sqrt` and basic arithmetic, which IEEE 754 rounds the
  same way on every platform; `sin` and `acos` it does not.

## Logos

`render_logo` and `svg_logo` draw a plain code with a picture in the middle.

1. **The logo's square** is the largest odd number of modules at or under `size × modules`. A code's
   side is odd too, so the square is centred on the grid.
2. **Fit:** always `Contain`, laid over the light colour. Rounded corners have a radius of a fifth of
   the fitted logo's shorter side.
3. **The space left empty** is every module the fitted logo touches and one more on each side. It is
   worked out at 32 px per module, so it does not change with `module_px`.
4. **What may be covered:** data and alignment modules only, never finder, timing or format ones, and
   of the data modules at most 4, 7, 8 and 16% at levels L, M, Q and H. More is an `InvalidOption`. The
   limits are under two thirds of the smallest share that failed a scan (see [`tuning.md`](tuning.md)).
5. **Encoding:** `EncodeOptions::for_logo()` is level H with `min_version` 3, where every allowed size
   fits. The packages use it when a logo is set; a level or version given by the caller wins.

The SVG embeds the logo once, resized to 32 px per module, over the same shapes as a plain code. GIFs
take no logo, and a logo with a blended picture is refused, not ignored.

## Picture preparation

This is integer and fixed-point maths only, so results are identical on every platform.
- **Resize:** each axis separately.
  - **Shrinking** averages whole source pixels: output *i* covers source
    `[i·s/d, max(i·s/d + 1, (i+1)·s/d))`, and the mean is rounded half up.
  - **Growing** is bilinear, with 8-bit weights.
- **Adjust:** `c = round(contrast × 256)` and `b = round(brightness × 256)`. Per channel,
  `v = ((v − 128) · c >> 8) + 128`, then `v = v · b >> 8`, each clamped to 0..=255.
- **Brightness (luma):** BT.601 weights in integer maths.

## Output formats

| Format | Notes |
|---|---|
| PNG | lossless |
| JPEG | quality 1 to 100 (90 by default in npm and the CLI); no transparency, so it is laid over white |
| SVG | basic: one path of dark modules. Art: function modules and dots as shapes, with the picture layer embedded once as a PNG |
| GIF | animated; loops forever by default, or a set number of times |

## Animated GIFs

- **Input:** a GIF is decoded by the library, following each frame's disposal rule. Pushed
  frames are RGBA with a width, a height and a delay.
- **Memory:** frames are never all held at once, so memory is the same for 10 frames or 10,000.
- **Palette:** each output frame has its own palette of up to 256 colours, from NeuQuant.
  - Slots 254 and 255 hold the exact dark and light colours, so QR dots never shift colour.
  - Compact mode uses 64 colours. The closest palette entries are set to the
    two exact QR colours. The studio enables this mode for animated codes.
  - Mono frames use a 2-colour palette.
  - There is no dithering.
- In compact mode the encoder compares pixels by colour across local palettes.
  When it saves bytes, it writes only the changed area and makes unchanged pixels
  transparent. A one-pixel transparent frame holds a repeated frame's delay.
- For generated GIFs of 10 MB or more, the studio offers a smaller download.
  `fit_gif` samples the composited frames and adds skipped delays to the preceding
  frame. It retries with fewer frames if the encoded result exceeds the budget.
  The original remains available if the user cancels or the animation cannot fit.
- **Delays:** milliseconds become hundredths of a second, `(ms + 5) / 10`, clamped to
  2..=65535. Browsers show delays under 2 as 10.

## Scan check

`check(image, expected_text)` decodes a finished image with `rqrr` and reports `passed`,
`decoded_text` and `low_contrast`.
- **Soft edges:** it retries on a copy split at mid-grey, for codes with soft edges.
- **Transparency:** see-through pixels are read over white. When that fails on an image with
  see-through pixels, it reads the image again as a light code: over black, with brightness
  flipped, so the rules below judge the bright modules as the dark ones. A pass therefore means
  the code reads over white or, for a light code, over a dark background. Only images with
  see-through pixels get this second read, so an opaque light-on-dark image fails as before.
- **A code counts as unreadable (`low_contrast`)** when, within the code itself and ignoring the
  darkest and lightest 2% of its pixels:
  - its dark and light differ by less than **20%**, because cameras miss faint codes; or
  - its light is less than **2.5 times** as bright as its dark, because ZXing-based readers
    miss those.
- **Reading:** decoding uses `Limits::for_check()`, so the library's own largest codes can be
  read.
- **Animation:** The studio runs `check_preview` on the rendered preview as the
  dots change. It checks both the full image and a half-size copy. `check_gif`
  repeats both checks on each composited frame of the download and stops at
  the first failure. The warning reflects the decoder result at the chosen dot size.
- **The CLI** checks every code it writes. When the check fails, it still writes the file,
  explains why, and exits with code 2.

## Limits and errors

**Defaults:** pictures and frames up to 4096 × 4096 pixels, at most 1000 frames, and at most
2 × 10⁹ input pixels in total.
- Each GIF frame counts its own size plus the whole screen.
- Every limit is checked from the file header, before any large allocation.

**Errors:** one error type with a case per cause:
- invalid option, naming the option;
- text too long;
- input too large;
- unreadable image;
- encoding failed.

**Safety:** the core has no `unsafe` code and does not panic on user input.

## Same output everywhere

- **The promise:** with the same library version and the same input pixels, PNG, JPEG, GIF and
  SVG output is byte-identical on every platform. That covers native Rust, WebAssembly, Swift
  and Kotlin.
- **How it is checked:** [`tests/cross_platform_hashes.txt`](../tests/cross_platform_hashes.txt)
  pins the output of 25 cases. Every platform's tests check against it.
- **Not promised:** identical decoding of input JPEGs across processors, or identical output
  across releases. A release that changes output says so.

## Swift and Kotlin

- **Generated by UniFFI:** UniFFI generates all the Swift and Kotlin code from plain Rust
  functions. No boundary code is written by hand.
- **API:** the same shape as the npm package:
  - `generate`, `generateSvg`, `generateGif` and `check`;
  - a `GifWriter` with `pushFrame` and `finish`;
  - every option optional.
- **Errors:** one per case, each carrying the core's message.
- **Calls are synchronous,** so apps call them off the main thread.
- **Swift:**
  - module `Animateqr`, an XCFramework for iOS device, iOS simulator and macOS;
  - minimums: iOS 15 and macOS 12;
  - installed by URL: the root `Package.swift` builds from the local XCFramework on `main`, and
    each release tag's commit points it at that release's `animateqrFFI.xcframework.zip`;
  - a privacy manifest declaring file timestamp access (`C617.1`): Rust's standard library
    references `fstat` in its panic-backtrace code. React Native apps get the same entry from
    React-Core.
- **Kotlin:**
  - package `io.github.rasaboun.animateqr`, minimum Android API 24;
  - an AAR with native libraries for arm64-v8a, armeabi-v7a and x86_64, each aligned for
    16 KB pages;
  - it reaches native code through JNA, which apps add as a dependency;
  - the AAR carries R8 keep rules, so release builds that shrink code keep what JNA looks up
    by name.

## Licences

- **animateqr:** `MIT OR Apache-2.0`.
- **Dependencies:** permissive licences only (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0), so
  no GPL, LGPL or AGPL code. `scripts/about.toml` enforces this list.
- **The one exception is UniFFI (MPL-2.0),** for the generated bindings.
- **JNA** is used under its Apache-2.0 option.
- **Notices:** each package ships the licences of the third-party code in it: the Rust crates
  compiled in (from `Cargo.lock`, for the targets it is built for), with their copyright lines
  and full licence texts. `bindings/THIRD-PARTY-NOTICES` ships in the Swift and Android
  packages (with UniFFI and JNA described first), `crates/animateqr-wasm/THIRD-PARTY-NOTICES`
  in the npm package. `scripts/notices.sh` writes both with cargo-about, from the crates'
  own licence files only (offline), and CI fails when either is out of date.

## Testing

Every test compares against something outside the code under test:
- the QR standard's tables;
- two independent readers (`rqrr`, `rxing`), on each output and on half-size, JPEG-70 and
  blurred copies;
- separate GIF readers;
- exact maths written in the tests;
- the shared hash file.

Golden files only detect change. Mutation testing (`cargo mutants`) checks that the tests catch
planted bugs.

## Performance targets

The benchmark scenarios (results in [`benchmarks.md`](benchmarks.md)):

| # | Scenario | Pass mark |
|---|---|---|
| 1 | Art code from a 1200 px photo, drawing only | ≤ 50 ms on a mid-range phone browser |
| 2 | Redraw with the picture already fitted (one live-preview update) | ≤ 8 ms, half a 60 fps frame |
| 3 | GIF from a 100-frame 480 px GIF | ≤ 5 s on a phone, ≤ 2 s on one server vCPU |
| 4 | 300 pushed 1280 × 720 frames | none yet |

Memory: a picture is never copied at full size (transparency is blended while it is resized),
and animated GIFs reuse their buffers frame after frame. `crates/animateqr/tests/alloc_budget.rs`
holds the limits:
- an art code from a 1200 px picture peaks under 2 MB;
- a pushed 1280 × 720 frame allocates under 1.85 MB;
- a 480 px frame of an input GIF allocates under 1.05 MB;
- a 1696 px animation on 4 threads peaks under 64 MiB.

A GIF writer keeps its working buffers from its first frame until `finish`: a composed frame,
its palette indices and a picture layer, about 8 bytes per output pixel for each frame drawn at
once. That is about 0.7 MB per frame at the default 296 px and about 30 MB for a 1952 px code.
With `parallel`, frames are drawn in batches of one per thread, but no more than fit in 64 MiB
and never fewer than one, so the writer's memory stays bounded whatever the thread count.
Default-size codes never reach the budget and use every thread: for 300 pushed 720p frames, the
peak is 15 MB on 8 threads (phone class) and 42 MB on 48. Larger codes are drawn on fewer
threads once a batch would pass 64 MiB (above about 900 px on 11 threads, 1,200 px on 6): a
1952 px code is drawn two frames at a time and peaks at 70 MB on any machine, but is slower:
2.8 s for 22 frames, where drawing them on every thread without the budget takes 0.9 to 1.65 s
and 136 to 364 MB. A single frame over 64 MiB (above about 2,800 px) is drawn alone and needs its
own size. The limits above are measured on 4 threads. To use fewer threads, run the calls inside
your own rayon pool (`ThreadPool::install`) or set `RAYON_NUM_THREADS`.

Speed-ups keep the output bytes identical: the shared hash file and the golden files pin them.

The CPU path is the reference. A GPU path is added only for a step that misses its pass mark
after CPU optimisation, it must pass the same scan tests, and it must stay within ±1 per colour
channel of the CPU.

## Releases and CI

- **Versions:** 0.x until a full API review; `0.1.0` is the first release.
- **Releases:** started by hand: Actions › Release › Run workflow on `main`, with the version.
  It tests and builds everything, then publishes to crates.io, then npm (`animateqr`, then
  `animateqr-react-native`), then, last, tags the release and creates the GitHub release with
  the Swift zips and the AAR. The tag comes last because SwiftPM reads the release zip's
  checksum from the tagged `Package.swift`, and the zip only exists after the build:
  `scripts/swift-release.sh` commits that manifest and the generated Swift on top of the
  released commit and tags it `vX.Y.Z`.
  npm publishing uses trusted publishing: npm trusts the workflow, so there is no npm token.
  The jobs that can publish to npm run no build code: they publish packages that earlier
  jobs built and checked. npm can only trust a workflow for a package that already exists,
  so a package not on npm yet is skipped with a notice: its first version is published by
  hand from the run's artifacts, then the workflow is added as its trusted publisher.
- **Repository settings the release depends on** (check them before a run: the tag is pushed
  after crates.io and npm have published, so a refused push strands a half-done release):
  - the `release` environment's deployment rules allow the `main` branch;
  - the `Release tags` ruleset (`refs/tags/v*`) lets the workflow's `GITHUB_TOKEN` create
    tags, and keeps blocking updates and deletions, which protect tags users have pinned;
  - immutable releases stay off, or the job's asset upload needs a draft release first.
  If the last job fails anyway, fix the cause and use "Re-run failed jobs": `swift-release.sh`
  finds the tag it already pushed and goes on to the upload. "Re-run all jobs" stops at the
  version check once the tag exists.
- **CI:** runs on pull requests and pushes to `main`, and is kept lean:
  - every job has a time limit;
  - builds are cached;
  - a newer pull-request push cancels the older run;
  - docs-only changes skip CI;
  - macOS Rust tests run on `main` only.
