# Benchmarks

The four scenarios from [design.md](design.md) (Performance targets). The native benches are in
`crates/animateqr/benches/render.rs`. The wasm benches must use the same names and inputs.

```sh
cargo bench -p animateqr -- --quick                              # all four, single thread
cargo bench -p animateqr --features parallel -- --quick 'gif|push'  # GIF benches, rayon
```

## Pass marks and results

The pass marks are the ones in [design.md](design.md). The Mac is not a target device, so its column says
nothing about pass or fail. The other columns are filled in when those runs happen.

| # | Bench | Target device | Pass mark | native (this Mac, Apple Silicon) | wasm/Node | phone browser | Lambda |
|---|---|---|---|---|---|---|---|
| 1 | `art_1200` | mid-range phone browser (iPhone 12 / Pixel 6a class) | ≤ 50 ms | 5.21 ms | 19.0 ms¹ | | |
| 2 | `art_redraw` | same | ≤ 8 ms (half a 60 fps frame) | 0.220 ms | 8.0 ms¹ | | |
| 3 | `gif_100x480` | same | ≤ 5 s | 824 ms (`parallel`: 348 ms) | 1082 ms | | |
| 3 | `gif_100x480` | server (one Lambda vCPU) | ≤ 2 s | 824 ms (`parallel`: 348 ms) | 1082 ms | | |
| 4 | `push_300x720p` | none yet | none yet | 2.20 s (`parallel`: 636 ms) | 3984 ms | | |

The native numbers are criterion's middle estimate. The wasm/Node numbers come from
`crates/animateqr-wasm/bench/RESULTS.md` (Node 24, the same Mac; Chromium desktop numbers are
there too). They go through the public npm API, so ¹ they also include decoding the input
picture and encoding the output PNG, which the native benches leave out.

**Reading the numbers:** a phone is roughly 2–4× slower than this Mac. `art_1200` and
`gif_100x480` should pass with room to spare. `art_redraw` (8.0 ms in Node, 6.7 ms in
Chromium) is about at its pass mark already, so live preview is the one place where milestone
5's GPU path may be needed. Measure on a real phone before deciding.

## Native run

- **Machine:** Apple M3 Pro, 11 cores (5 performance, 6 efficiency).
  - The machine was busy with other work during the run (load average 11 to 12), so treat these
    numbers as an upper bound.
- **Toolchain:** rustc 1.99.0 (Homebrew), `bench` profile. Criterion 0.7 in `--quick` mode.
- **Code:** benches committed on top of `820aa82`.
- **`parallel`:** rayon with its default thread count (11 here). One Lambda vCPU means a single
  thread, so the Lambda target compares against the plain number.

## Inputs

These are shared by every bench, and the wasm benches must use the same ones.

**Code**
- `Code::encode("https://example.com/animateqr", EncodeOptions::default())`: EC level M, which
  gives version 3 with 29 modules.
- `Style::default()`: `module_px` 8 and quiet zone 4. Output is 296 × 296 px, and the code area
  is 232 × 232 px.
- `ArtOptions::default()`: `Fit::Contain`, colour mode, and `dot_ratio` 0.45.

**Pictures**
- Every picture is tiled from the 400 × 300 `dark_photo` fixture
  (`tests/common/pictures.rs`). This is a noisy photo-like gradient.
- Frame *i* takes source pixel `((x + k*i) % 400, y % 300)`, so frames differ. k is 4 for GIF
  frames and 8 for pushed frames.

**Per bench**
- `art_1200`: a 1200 × 1200 picture. The bench measures drawing only, with no file encoding.
- `art_redraw`: a picture already 232 × 232, so fitting is a plain copy. This is the cost of one
  live-preview update.
- `gif_100x480`: a GIF of 100 frames at 480 × 480, built in setup with `gif::Frame::from_rgba_speed`
  (speed 30, one local palette per frame, 40 ms delay).
  - The noisy frames barely compress, so the input is 27.2 MB and decoding costs more than it
    would for a typical GIF.
  - The bench times the whole `gif_from_gif`: decode, draw, quantize and encode.
- `push_300x720p`: `gif_writer` into a `Vec`, with 300 frames at 1280 × 720 pushed at 40 ms each.
  - The frames cycle through 4 prebuilt pictures, because 300 distinct frames would take about
    1.1 GB.
  - Criterion `sample_size(10)`.
