# Changelog

## 0.1.0 (unreleased)

First release.

- Basic QR codes as PNG, JPEG and SVG.
- Art QR codes: a picture blended into the code, in colour or two-colour mode, with
  contrast, brightness, fit (contain or cover) and dot size options.
- Video QR codes: animated GIF output from a GIF or from frames pushed one at a time,
  with bounded memory and optional multi-threading (`parallel` feature).
- `check()`: decode a finished image and report whether it reads back as the expected text.
- A 20% minimum contrast: colour pairs closer than that are refused, and `check()` fails
  images fainter than that.
- Size limits on every untrusted input.
- Same output bytes on every platform for the same version and input pixels.
- Packages: Rust crate, npm package (WebAssembly), C library with header and iOS/Android
  build scripts, command-line tool.
