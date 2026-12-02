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
| 1 | `art_1200` | mid-range phone browser (iPhone 12 / Pixel 6a class) | ≤ 50 ms | 1.30 ms (`parallel`: 0.46 ms) | 12.7 ms¹ | | |
| 2 | `art_redraw` | same | ≤ 8 ms (half a 60 fps frame) | 0.075 ms | 5.7 ms¹ | | |
| 3 | `gif_100x480` | same | ≤ 5 s | 676 ms (`parallel`: 266 ms) | 879 ms | | |
| 3 | `gif_100x480` | server (one Lambda vCPU) | ≤ 2 s | 676 ms (`parallel`: 266 ms) | 879 ms | | |
| 4 | `push_300x720p` | none yet | none yet | 1.32 s (`parallel`: 286 ms) | 2066 ms | | |

The native numbers are criterion's middle estimate. The wasm/Node numbers come from
`crates/animateqr-wasm/bench/RESULTS.md` (Node 24, the same Mac; Chromium desktop numbers from
before performance step A are there too). They go through the public npm API, so ¹ they also include decoding the input
picture and encoding the output PNG, which the native benches leave out.

**Reading the numbers:** a phone is roughly 2–4× slower than this Mac. `art_1200` and
`gif_100x480` should pass with room to spare. `art_redraw` (5.7 ms in Node) could still miss its
8 ms pass mark on a phone. Drawing is only 0.075 ms of it natively: nearly all of the time is the
PNG decode and encode that the npm call includes. So a live preview that skips the PNG round
trip, rather than a GPU path, is the likely fix. Measure on a real phone before deciding.

## Native run

- **Machine:** Apple M3 Pro, 11 cores (5 performance, 6 efficiency).
  - Load average 7 to 12 during the run, mostly from the benches' own threads and the test runs
    just before them.
- **Toolchain:** rustc 1.100.0, `bench` profile. Criterion 0.7, full runs (not `--quick`).
- **Code:** `89a91e5`, the end of performance step A.
- **`parallel`:** rayon with its default thread count (11 here). One Lambda vCPU means a single
  thread, so the Lambda target compares against the plain number.

## Inputs

These are shared by every bench, and the wasm benches must use the same ones.

**Code**
- `Code::encode("https://example.com/animateqr", EncodeOptions::default())`: EC level M, which
  gives version 3 with 29 modules.
- `Style::default()`: `module_px` 8 and quiet zone 4. Output is 296 × 296 px, and the code area
  is 232 × 232 px.
- `ArtOptions::default()` at the time: `Fit::Contain`, colour mode, and `dot_ratio` 0.6.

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

## Performance step A

Step A made drawing faster and lighter without changing a single output byte: the shared hash
file (`tests/cross_platform_hashes.txt`) and the golden files are
unchanged, on both the plain and the `parallel` build.

**Time** (criterion middle estimates on this Mac; before is `252b161`):

| Bench | before | after | change | before, `parallel` | after, `parallel` | change |
|---|---:|---:|---:|---:|---:|---:|
| `art_1200` | 7.10 ms | 1.30 ms | −82% | 3.43 ms | 0.46 ms | −87% |
| `art_redraw` | 318 µs | 75 µs | −77% | 218 µs | 76 µs | −65% |
| `gif_100x480` | 904 ms | 676 ms | −25% | 358 ms | 266 ms | −26% |
| `push_300x720p` | 2.40 s | 1.32 s | −45% | 514 ms | 286 ms | −44% |

**Memory** (heap, measured with a counting allocator on the bench inputs; `parallel` with 11
threads). Peak is the most memory in use at once; allocated is everything allocated over the run.

| Bench | peak before → after | allocated before → after | `parallel` peak | `parallel` allocated |
|---|---|---|---|---|
| `art_1200` | 6.8 → 1.3 MB | 7.3 → 1.6 MB | 6.8 → 1.4 MB | 7.3 → 1.7 MB |
| `art_redraw` | 0.6 → 0.5 MB | 1.0 → 0.8 MB | 0.6 → 0.5 MB | 1.0 → 0.8 MB |
| `gif_100x480` | 7.8 → 7.9 MB | 511 → 37 MB | 27.8 → 14.2 MB | 511 → 47 MB |
| `push_300x720p` | 14.2 → 10.9 MB | 2,651 → 132 MB | 87.5 → 17.2 MB | 2,651 → 151 MB |

The GIF being written (about 7 MB for `gif_100x480`) makes up most of the remaining GIF peaks.
With `parallel`, frames are drawn in batches of one per thread, but no more than fit in 64 MiB
(about 8 bytes per output pixel per frame, kept until `finish`). At the default size that is
never reached, so those peaks grow with the thread count by about 0.7 MB per thread: for
`push_300x720p` the peak is 14.1 MB on 6 threads, 15.4 MB on 8 and 42.1 MB on 48
(`RAYON_NUM_THREADS`); the total allocated stays between 147 and 174 MB.

Large codes reach the 64 MiB budget and are drawn on fewer threads. For 22 pushed 720p frames
drawn as a 1952 px code (32 px modules), on the same machine and load:

| Threads | milestone 1 peak, time | step A without the budget | step A |
|---:|---|---|---|
| 4 | 123 MB, 2.1 s | 136 MB, 1.65 s | 70 MB, 2.8 s |
| 6 | 172 MB, 1.8 s | 201 MB, 1.23 s | 70 MB, 2.9 s |
| 8 | 215 MB, 1.5 s | not measured | 70 MB, 2.9 s |
| 11 | 290 MB, 1.5 s | 364 MB, 0.89 s | 70 MB, 2.8 s |

At that size two frames fit in the budget, so memory no longer grows with the thread count, and
the time is that of two threads. A code whose single frame is over 64 MiB (above about
2,800 px) is drawn one frame at a time and needs that frame's size.

`crates/animateqr/tests/alloc_budget.rs` keeps these gains from coming back:

| Test | limit | before | after | after, `parallel` (4 threads) |
|---|---:|---:|---:|---:|
| art from a 1200 px picture, peak | 2 MB | 7.09 MB | 1.33 MB | 1.34 MB |
| per pushed 1280 × 720 frame, allocated | 1.85 MB | 5.48 MB | 0.35 MB | 0.49 MB |
| per 480 px frame of an input GIF, allocated | 1.05 MB | 4.47 MB | 0.45 MB | 0.56 MB |
| 1696 px mono animation of 4 frames, peak | 64 MiB | 24.2 MB (94 MB on 4 threads) | 27.9 MB | 52.9 MB |

**Where the time and memory went:**
- A picture is never copied at full size: transparency is blended while it is resized.
- The resize works out each output pixel's sources once per axis, reads opaque rows in place and,
  with `parallel`, splits its rows across threads (not for small pictures, where splitting
  costs more than it saves).
- Animated GIFs reuse their buffers frame after frame and draw input GIF frames from the decoder's
  own canvas.
- With `parallel`, each frame's GIF compression runs on the batch's threads.

**What is left:** the colour quantizer (`color_quant`, about 60% of GIF time) and the GIF
compressor (`weezl`) take most of the remaining GIF time. Making them faster changes the output
bytes, which step A ruled out.
