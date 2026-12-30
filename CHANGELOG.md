# Changelog

## Unreleased

## 0.5.0 (2026-12-30)

- **Logos:** a picture whole and unblended in the middle of a plain code, in a space left empty for
  it: `render_logo` and `svg_logo` with `LogoOptions` in Rust, the `logo` option in JavaScript, React
  Native, Swift and Kotlin, `animateqr logo` in the CLI, and the Logo look in the studio. Such codes
  use error-correction level H and version 3 or more unless you choose otherwise
  (`EncodeOptions::for_logo`), and a logo that covers too much for the code's level is refused.
- **Rounded corner patterns:** `finder_shape` also takes `rounded`, whose middle is a square with
  round corners. In art codes it rounds the small alignment patterns too. Rust, Swift and Kotlin now
  have a `FinderShape` type for this option, which was a `ModuleShape` in 0.4.0: **a breaking change**
  for code that sets it there. JavaScript, React Native and the CLI take the same strings as before.
- **Rounded picture corners:** `picture_corners` (`pictureCorners`, `--picture-corners`) rounds the
  corners of an art or video code's picture.
- **Margins below 4 modules:** `quiet_zone` goes down to 0. The default stays 4, which scanners need
  unless the code lies on a plain light background.
- `EncodeOptions::min_version` sets the smallest version the automatic choice may pick.

## 0.4.0 (2026-12-30)

- Round modules and round finder patterns: `module_shape` and `finder_shape` (`moduleShape` and
  `finderShape` in JavaScript, React Native, Swift and Kotlin, `--module-shape round` and
  `--finder-shape round` in the CLI, and in the studio's options). `module_shape` rounds the modules
  of plain codes and the dots of art and video codes. Square stays the default, and codes drawn
  without the options keep their exact bytes. A round dot covers less than a square one of the same
  width, so give it a larger `dot_ratio`: 0.62 or more in colour, 0.7 or more in mono.
- `check()` reads upright codes with round finder patterns, which its decoder alone cannot find.

## 0.3.0 (2026-12-17)

- Fixed video imports that stalled in iPhone Safari.
- The studio checks the preview as the dots change and identifies the first
  frame that fails to decode at full or half size.
- Compact GIFs use 64 colours and store only changed pixels when that saves
  space. The studio offers to fit large GIFs under 10 MB using fewer frames.
- Rust and JavaScript now support compact GIFs (`GifOptions.compact`, `compactGif`),
  byte budgets (`fit_gif`, `fitGif`), preview checks (`check_preview`, `checkPreview`)
  and animation checks (`check_gif`, `checkGif`).
- Light codes for dark backgrounds: with a fully transparent light colour, the dark colour may
  be the brighter one (white on clear, say), judged over black. iPhones and Google's ML Kit
  barcode reader read plain light codes; many ZXing-based Android scanner apps don't, and
  light art codes read reliably only on iPhones. GIF output still needs opaque colours.
- `check()` reads an image with see-through pixels a second time, as a light code over black
  with its brightness flipped, when it doesn't read over white. So a bright colour on a clear
  background that used to fail as too faint now passes, as a code for dark backgrounds.
- The CLI's low-contrast hint no longer assumes the dark colour is the darker one.
- Fixed art codes with a see-through colour: PNG and JPEG output cut holes in the picture where
  SVG showed it. The QR colours are now laid over the picture in every format, so a clear light
  colour shows the picture in the light modules. Opaque colours draw exactly as before.
- The studio offers a clear background for plain and picture codes, with a white plain code for
  dark pictures. A clear picture code that doesn't scan offers to darken or brighten the picture.

## 0.2.0 (2026-12-09)

- Swift: install by URL with Swift Package Manager (`https://github.com/Rasaboun/animateqr`),
  from this release on.
- Swift: a privacy manifest declaring file timestamp access (reason `C617.1`), for the `fstat`
  that Rust's standard library references.
- Releases start from the workflow (Run workflow, with the version), which tags them last.
- npm packages are published by the release workflow with trusted publishing, without an npm
  token, and with provenance (0.1.0 was published by hand).

## 0.1.0 (2026-12-04)

First release.

- Basic QR codes as PNG, JPEG and SVG.
- Art QR codes: a picture blended into the code, in colour or two-colour mode, with
  contrast, brightness, fit (contain or cover) and dot size options.
- Video QR codes: animated GIF output from a GIF or from frames pushed one at a time,
  with bounded memory and optional multi-threading (`parallel` feature).
- `check()`: decode a finished image and report whether it reads back as the expected text.
- A 20% minimum contrast: colour pairs closer than that are refused, and `check()` fails
  codes fainter than that. `check()` also fails codes whose light colour is less than 2.5 times
  as bright as the dark one, which ZXing-based readers miss (`ScanReport::low_contrast`).
- Size limits on every untrusted input.
- Same output bytes on every platform for the same version and input pixels.
- Packages: Rust crate, npm package (WebAssembly), command-line tool, and a Swift package
  (iOS, macOS) and Kotlin library (Android), generated with UniFFI.
  The npm, Swift and Android packages ship the licence notices of the code compiled into them.
- `animateqr-react-native` (published 2026-12-08, with the 0.1.0 Swift and Kotlin libraries):
  the library for React Native apps, with Expo or without (React Native 0.80 or later, Expo
  SDK 54 or later, New Architecture). `generate`, `generateSvg`, `generateGif` and `check` with
  the npm package's options, files in and out as `file://` URIs, every call on a background
  thread. It writes the same bytes as every other package.
