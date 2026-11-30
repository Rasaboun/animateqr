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
