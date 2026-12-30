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

- Found: the 0.45 default had only been tuned at `module_px` 8, but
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

## 2026-12-02: dots always centred; `dot_ratio` default 0.6 → 0.5

- Why: a smaller default dot shows more of the picture.
- Found: rounding the dot to the nearest pixel often left an odd margin, so the dot sat half a
  pixel off-centre. In the half-size copy of the scan tests it then blurred into the picture,
  which is why smaller ratios failed at some module sizes (10, 11, 13) and not at others.
- Change: the dot side is the smallest whole number of pixels at least `module_px × dot_ratio`
  that leaves equal margins (one pixel more when the margin would be odd).
- Measured: art codes that fail any check, out of 20 per cell (5 fixtures × colour/mono ×
  short/long text, `art_codes_scan` degradations), by `module_px`:

  | dot_ratio, rounding | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 20–32 |
  |---|---|---|---|---|---|---|---|---|---|---|
  | 0.4, nearest | 18 | 6 | 10 | 17 | 0 | 2 | 0 | 7 | 0 | 0 |
  | 0.45, nearest | 0 | 6 | 10 | 7 | 0 | 2 | 0 | 0 | 0 | 0 |
  | 0.5, nearest | 0 | 0 | 10 | 7 | 0 | 0 | 0 | 0 | 0 | 0 |
  | 0.55, nearest | 0 | 0 | 0 | 7 | 0 | 0 | 0 | 0 | 0 | 0 |
  | 0.6, nearest (old default) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
  | 0.4, centred | 0 | 0 | 10 | 7 | 0 | 0 | 0 | 0 | 0 | 0 |
  | 0.45, centred | 0 | 0 | 0 | 7 | 0 | 0 | 0 | 0 | 0 | 0 |
  | **0.5, centred (new default)** | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
  | 0.55, centred | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

- Result: of the ratios measured, 0.5 is the smallest that passes every size; 0.45 still fails
  at 11 px.
- Also measured with Apple Vision and ZXing on a 1254 px photo (version 4, EC H, 8 px modules,
  camera blur 0.8 px, JPEG 75): the code still reads at 4 camera pixels per module, against 3
  with the old default and 5 with a ratio of 0.34.
- Side effects:
  - Within one module size, dot sizes now come in steps of 2 px.
  - With the new default, the dot is smaller than before at 8, 12, 13, and 16 px and above
    except 19, and the same as before at 9, 10, 11, 14, 15 and 19 px, where centring rounds it
    back up.

## 2026-12-02: colour dot edges blend with the picture; `dot_ratio` default 0.5 → 0.55

- Why: with whole-pixel centred dots, an 8 px module had only four dot sizes (2, 4, 6, 8 px),
  so most moves of a dot-size control changed nothing, and from 0.8 up the picture vanished.
- Change:
  - In colour, the dot is exactly `module_px × dot_ratio` wide, and pixels on its edge mix the
    QR colour and the picture by the share the dot covers. Every ratio now draws a different
    code (0.2 to 1.0 in steps of 0.05 at 8 px, tested).
  - Mono keeps whole pixels, now the centred size nearest to `module_px × dot_ratio` (ties to
    the larger dot) instead of the smallest size at least that wide. With the new default its
    dot is unchanged from 8 to 16 px and 2 px larger at 20, 24, 28 and 32 px.
- Measured: colour art codes that fail any check, out of 10 per cell (5 fixtures × short/long
  text, `art_codes_scan` degradations), by `module_px`:

  | dot_ratio (blended edges) | 8 | 9 | 10 | 11 | 12–32 |
  |---|---|---|---|---|---|
  | 0.45 | 0 | 3 | 5 | 4 | 0 |
  | 0.5 (old default) | 0 | 3 | 5 | 0 | 0 |
  | 0.51 | 0 | 1 | 5 | 0 | 0 |
  | 0.52 | 0 | 0 | 0 | 0 | 0 |
  | 0.53, 0.54 | 0 | 0 | 0 | 0 | 0 |
  | **0.55 (new default)** | 0 | 0 | 0 | 0 | 0 |
  | 0.6 | 0 | 0 | 0 | 0 | 0 |

  Every failure was rqrr on the half-size copy. With six texts instead of two (versions 1 to
  5, 30 codes per cell), 0.52, 0.55 and 0.6 still fail none at 8 to 13 px.
- Result: 0.52 is the smallest ratio measured that passes every size. The edge is sharp (at
  10 px, 0.51 fails 5 of 10 and 0.52 none), so the default is 0.55, a margin above it. At 8 px
  that is 4 px of QR colour with a faint edge, close to the old 4 px dot.
- Side effects: colour codes at the default change bytes at every module size. Mono PNG, JPEG
  and GIF output at the default keeps its bytes from 8 to 16 px; mono SVG now writes dot
  coordinates to 4 decimals (a ten-thousandth of a module), so its bytes change where they had
  more, with the same geometry.

## 2026-12-12 · Studio animations

The studio starts animations at a dot ratio of 0.55. Still pictures keep 0.4.
The slider can override either default. The studio warns when a decode check
fails, including when a frame reads at full size and fails at half size.

Apple Vision read the following numbers of frames from compact GIFs with the
same payload (`https://animateqr.com`), version 6 and 8 pixels per module.
The first three inputs were FFmpeg test patterns sampled at 10 fps.

| Input | 0.40 | 0.50 | 0.52 | 0.55 |
|---|---:|---:|---:|---:|
| Portrait MP4 | 0/20 | 12/20 | 16/20 | 20/20 |
| Portrait MOV | 0/20 | 12/20 | 16/20 | 20/20 |
| Rotated 1080p MOV, first two seconds | 9/20 | 20/20 | 20/20 | 20/20 |
| `docs/readme/video-0.3.gif` | 22/22 | 22/22 | 22/22 | 22/22 |

With the same 0.55 ratio, switching from 256 to 64 colours reduced file size
by 17–30% across these four inputs. Timing, resolution and the exact QR
colours stayed the same. Gradient detail can decrease.

In a separate iPhone simulator test, Safari imported the entire ten-second
MOV through Photos. The built-in decoder read all 100 frames at both ratios
at full and half size. Apple Vision on macOS read 68 at 0.40 and 100 at 0.55.
These checks use the exported pixels. A physical camera also depends on the
display, lighting and distance.

### GIF size

The following local tests compare 64-colour GIFs before and after the encoder
started storing changed pixels. FFmpeg decoded identical pixels and timing for
every frame in each pair. Sizes use decimal MB.

| Input | Whole frames | With changed pixels |
|---|---:|---:|
| 50 identical frames | 1.20 MB | 0.026 MB |
| 10 s, 1176 × 1176 | 8.45 MB | 6.56 MB |
| 15 s of noise, 784 × 784 | 22.29 MB | 21.20 MB |

Noise changes almost every pixel. For that clip, fitting under 10 MB kept 57
of 150 frames in 8.47 MB. In a separate browser download test the same option
reduced 14.71 MB to 8.31 MB, keeping 54 of 100 frames. Both kept the duration
and dimensions. Motion is less smooth. Apple Vision on macOS read all 57 and
54 retained frames respectively.

## 2026-12-29: round dots need a larger `dot_ratio`

- Why: `Style::module_shape` can draw round dots. At the same `dot_ratio` a circle covers π/4 of
  the square, so the ratios measured for square dots don't carry over.
- Measured: art codes with round dots that fail any check, out of 10 per cell (5 fixtures ×
  short/long text, `art_codes_scan` degradations), by `module_px`:

  | dot_ratio, round | 8 | 9 | 10 | 11 | 12–32 |
  |---|---|---|---|---|---|
  | colour 0.55, 0.57 | 0 | 3 | 5 | 4 | 0 |
  | colour 0.58 | 0 | 1 | 5 | 4 | 0 |
  | colour 0.59 | 0 | 0 | 5 | 0 | 0 |
  | colour 0.6 to 1.0 | 0 | 0 | 0 | 0 | 0 |
  | mono 0.55 to 0.66 | 0 | 3 | 0 | 0 | 0 |
  | mono 0.67 to 1.0 | 0 | 0 | 0 | 0 | 0 |

  Every failure was on the half-size copy. The mono one is the 5 px dot of a 9 px module,
  which loses its four corners; from 0.67 up that dot is 7 px.
- Result: `dot_ratio` stays the dot's width for both shapes and keeps its 0.55 default. The docs
  give 0.62 for round dots in colour, the ratio that covers as much as a square dot at 0.55
  (0.55 × 2/√π), and 0.7 in mono. Both are tested at every module size.
- The studio starts round dots at 0.62 in animations and 0.45 in still pictures, which cover as
  much as its square dots at 0.55 and 0.4.

## 2026-12-29: how round the modules and finder patterns can be

- Measured: codes that fail any check of the scan harness (rqrr and rxing; original, half size,
  JPEG 70, blur). The finder rows are plain codes and colour and mono art codes, versions 1 to 40,
  4 to 16 px, 202 codes per row unless noted.

  | Finder pattern | Fail |
  |---|---|
  | circles 7, 5 and 3 modules across | all: rqrr reads none (12 module sizes, plain and art) |
  | frame corners of 0.5 module (106 codes) | 30, every version 1 code among them |
  | square frame, hole corners 0 or 1, round centre | 0 |
  | square frame, hole corners 1.5, round centre | 3 |
  | square frame, hole corners 2, round centre | 4 |
  | square frame, round hole (2.5), round centre | 101, nearly all rxing |

  Drawing the plain codes with round modules as well gave the same 0 for hole corners 0 and 1.
- Round modules as wide as the module: 0 of 72 plain codes fail at 4 to 32 px. In art codes with
  round timing, alignment and format modules, 4 of 10 fail at 8 px in colour and in mono.
- The same sweep with the frame's corners at radius 2, the hole's at 1 and a round centre: rxing
  failed none of 144 codes; rqrr failed all of them. At 2.75, 3 and 3.5 (circles) rxing failed 1 or 2.
- Result: a round finder pattern is a frame with corners of 2 modules, a hole with corners of 1 and a
  round centre. `check()` squares the frame's corners on a copy before rqrr reads it (see
  [`design.md`](design.md)). Art codes keep square timing and alignment patterns.
- Apple Vision on macOS read that style at full and half size, blurred and tilted. A phone
  read four codes with round modules and round finder patterns from a screen: plain, navy on cream,
  and picture codes in colour (0.62) and mono (0.7), all version 2 at 16 px. Print and other phones
  were not tested.

## 2026-12-30: rounded corners, logos and thin margins

- **Rounded finder and alignment patterns, rounded picture corners.** 48 picture codes, versions 1 to
  30, each at full and half size (96 images), counted as read by each reader:

  | | `check()` | ZXing | Apple Vision |
  |---|---|---|---|
  | round finder patterns, as in 0.4.0 | 96 | 96 | 92 |
  | and rounded alignment patterns | 96 | 96 | 90 |
  | and rounded finder centres and picture corners | 94 | 96 | 90 |

  The two `check()` misses are version 1 codes at 4 px per module, from half-size copies. A corner of 1
  module on the 3-module centre beat 0.75 (46 against 45 of 48 read at half size). Picture corners of 2
  and 3 modules read equally well (48 of 48).
- **Logos.** The share of data modules a logo and its margin cover, against the scan harness (rqrr and
  rxing; original, half size, JPEG 70, blur). 12 versions from 2 to 40, 7 sizes from 0.15 to 0.5, with
  a black, a noisy and a striped logo, round modules and round finder patterns, 8 px (6 from version 20):

  | Level | Smallest share that failed | Most allowed |
  |---|---|---|
  | L | 8% | 4% |
  | M | 12% | 7% |
  | Q | 13% | 8% |
  | H | 26% | 16% |

  At H every size up to 0.3 stays under the
  limit from version 3 up, hence the 0.3 maximum. The default of 0.25 covers at
  most 14% (version 3).
- A QR code used as the logo failed one blurred copy at 0.15: a reader may pick the inner code.
- **Margins of 0 to 4 modules**, plain and picture codes, square and rounded, 10 images per kind and
  margin. Alone, on white and on mid-grey, no margin at all is read by both decoders. On black and
  on noise, `check()` reads none without a margin and rxing misses all on black and about half on noise;
  one module is enough, except for one rounded picture code: `check()` misses it with one module on
  grey and on noise, and at every margin on black, 4 included.
- 1800 more codes, black on white, versions 1 to 12, margins 0 to 4, alone and on white: both decoders
  read all of them. With a dark colour that is not black, rxing misses codes without a margin when the
  image ends at the code: all of them at 16 to 32 px per module for `#5a5a5a`, at 24 and 32 px for
  `#4a1942` and `#8d0a75`. It reads them all with a module of light around, be it margin or page.
- Result: the default stays 4, and 0 is allowed for codes laid on a plain light background.
- Apple Vision on macOS read four logo codes (sizes 0.25 and 0.3, one without a margin) and a plain code
  with rounded finder patterns, at full and half size, blurred and tilted. A phone read the same five
  from a screen, at 16 px per module. Print and other phones were not tested.
