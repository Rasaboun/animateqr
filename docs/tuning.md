# Tuning log

Defaults changed because scan tests failed. The test degradations (half size
with a bilinear filter, JPEG quality 70, blur sigma 0.8, read by both rqrr and
rxing) are never weakened to make a test pass.

## 2026-12-01: `ArtOptions::dot_ratio` default 0.35 → 0.45

- Test: `art_codes_scan`, i.e. 5 fixture pictures × colour/mono × short and long
  text, at `module_px` 8.
- Measured failures across all degradations:

  | dot_ratio | EC M | EC Q | EC H |
  |---|---|---|---|
  | 0.35 (3 px dot) | 34 | 28 | 22 |
  | 0.45 (4 px dot) | 0 | 0 | 0 |
  | 0.55 | 0 | 0 | 0 |
  | 0.65 | 0 | 0 | 0 |

- Failures were at half size, where a 3 px dot becomes 1.5 px and blends into
  the picture (worst on the dark photo).
- Change: the default is 0.45. The allowed range stays 0.2..=1.0. Smaller dots
  look more like the picture but scan less reliably, so run `check()` on
  anything below the default.

## 2026-12-01: `dot_ratio` default 0.45 → 0.6; art codes need `module_px` ≥ 8

- Found by the final review: the 0.45 default had only been tuned at `module_px` 8, but
  `Style` accepts 4..=32. Most other sizes failed, and at 5 even `check()` failed on the
  undegraded image.
- Measured: art codes that fail any check, out of 20 per cell (5 fixtures × colour/mono ×
  short/long text):

  | dot_ratio | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14–32 |
  |---|---|---|---|---|---|---|---|---|---|---|---|
  | 0.45 | 20 | 20 | 13 | 12 | 0 | 6 | 10 | 7 | 0 | 2 | 0 |
  | 0.5 | 20 | 1 | 13 | 1 | 0 | 0 | 10 | 7 | 0 | 0 | 0 |
  | 0.55 | 20 | 1 | 13 | 1 | 0 | 0 | 0 | 7 | 0 | 0 | 0 |
  | 0.6 | 20 | 1 | 19 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
  | 0.65 | 20 | 1 | 19 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

- At 4–6 px per module, the half-size copy has 2–3 px modules. Art codes there fail whatever
  the dot size.
- Change:
  - Art codes (`render_art`, `svg_art`, `gif_writer`) refuse `module_px` < 8. Plain codes keep
    4..=32.
  - The default `dot_ratio` is 0.6, which passes every allowed size.
  - The test `art_codes_scan_at_every_module_size` covers 8..=16, 20, 24, 28 and 32.
