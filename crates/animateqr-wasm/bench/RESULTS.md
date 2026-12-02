# animateqr-wasm benchmark results

The four scenarios from docs/design.md (Performance targets), with the same names as the native
criterion benches, run as WebAssembly through the public npm API.
These numbers belong in the wasm/Node column of `docs/benchmarks.md`.

Measured on 2026-12-01: Apple M3 Pro, macOS 26.6.2, release build from
`scripts/build-npm.sh` (wasm-pack ran wasm-opt; its flags were not checked). Each figure
is the median in milliseconds, after one warm-up run.

| Scenario | wasm / Node 24.22 | wasm / Chromium 158 (desktop, Playwright) | phone browser | Pass mark (docs/design.md) |
|---|---:|---:|---:|---|
| `art_1200` | 12.7 | 17.9 | not run | ≤ 50 ms on a mid-range phone |
| `art_redraw` | 5.7 | 6.7 | not run | ≤ 8 ms on a mid-range phone |
| `gif_100x480` | 879 | 954 | not run | ≤ 5 s phone, ≤ 2 s one Lambda vCPU |
| `push_300x720p` | 2066 | 2983 | not run | none |
| `basic_png` (reference) | 1.1 | 1.1 | not run | none |

The Node column is from 2026-12-02, after performance step A (`89a91e5`). The Chromium column is
from 2026-12-01, before it, and has not been rerun.

## Performance step A

Node 24.22, before (`252b161`) and after (`89a91e5`), run one after the other on the same Mac
(load average about 7):

| Scenario | before | after | change |
|---|---:|---:|---:|
| `art_1200` | 17.5 | 12.7 | −27% |
| `art_redraw` | 5.8 | 5.7 | −2% |
| `gif_100x480` | 970 | 879 | −9% |
| `push_300x720p` | 3042 | 2066 | −32% |
| `basic_png` (reference) | 1.1 | 1.1 | 0% |

`art_redraw` barely moves: the picture is already code-area sized, so most of its time is the PNG
decode and encode around the drawing, which step A does not change. WebAssembly has no threads,
so it gets none of the `parallel` gains.

## What each scenario measures

All scenarios use the text `"https://example.com/animateqr"` and default
options: EC level M, 8 px modules, 4-module quiet zone. That gives a 232 × 232 px
code area and a 296 × 296 px output. Inputs are generated deterministically in
`bench.mjs` (gradients plus LCG noise). They are not the same pixels as the
native benches.

- `art_1200`: `generate(text, { art: { picture } }, "png")` with a 1200 × 1200 PNG.
  Unlike the native bench (drawing only), it includes decoding the picture and
  encoding the output PNG. The picture is a PNG with stored (uncompressed)
  deflate blocks to keep the decode cost small.
- `art_redraw`: the same call with a 232 × 232 picture (already code-area
  sized), so the resize is a copy. It also includes the picture decode and the
  PNG encode. The npm API has no picture handle that stays decoded between calls.
- `gif_100x480`: `generateGif(text, {}, gif)` on a 100-frame 480 × 480 GIF
  (26 MB, 3-3-2 palette, uncompressed LZW), built in setup by `bench.mjs`.
- `push_300x720p`: `GifBuilder.create`, then 300 `pushFrame` calls with
  1280 × 720 RGBA frames (cycling through 4 prepared frames), then `finish`.
  Each push copies the frame into wasm memory.
- `basic_png`: `generate(text, {}, "png")` without a picture. It shows the
  fixed cost of the JS boundary plus the PNG encode that the art scenarios
  also pay.

## `.wasm` size

Release build from `wasm-pack build --release --target web`, after wasm-opt.

| Build | raw | gzip -9 | brotli -q 11 |
|---|---:|---:|---:|
| default features (with `check`, rqrr) | 893,283 B | 393,830 B | 323,836 B |
| `--no-default-features` (no scan check) | 755,144 B | 297,759 B | 236,885 B |
| scan check adds | 138,139 B | 96,071 B | 86,951 B |

## How to rerun

```sh
crates/animateqr-wasm/scripts/build-npm.sh
node crates/animateqr-wasm/bench/bench.mjs
# browser or phone: serve crates/animateqr-wasm over HTTP and open /bench/
python3 -m http.server -d crates/animateqr-wasm
# size without the scan check
(cd crates/animateqr-wasm && wasm-pack build --release --target web --out-dir /tmp/nocheck -- --no-default-features)
```
