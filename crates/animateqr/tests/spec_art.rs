//! The art-code drawing rules of docs/design.md (Art codes), each checked against an oracle
//! outside the drawing code: the plain render of the same code, the dot
//! formula, the input picture itself, or the two reference decoders.
mod common;
use animateqr::*;
use common::pictures::fixture_pictures;

/// A style unlike every default: coloured dark and light, 10 px modules,
/// quiet zone 5.
fn style() -> Style {
    let mut s = Style::default();
    s.dark = [20, 30, 90, 255];
    s.light = [240, 230, 200, 255];
    s.module_px = 10;
    s.quiet_zone = 5;
    s
}

/// Version 1 (no alignment pattern), a larger automatic version (alignment
/// pattern) and version 7 (the first with version information).
fn codes() -> Vec<Code> {
    let mut q = EncodeOptions::default();
    q.ec_level = EcLevel::Q;
    let mut v7 = EncodeOptions::default();
    v7.ec_level = EcLevel::H;
    v7.version = Some(7);
    let codes = vec![
        Code::encode("hello", &EncodeOptions::default()).unwrap(),
        Code::encode("https://example.com/art?with=alignment", &q).unwrap(),
        Code::encode("seven", &v7).unwrap(),
    ];
    assert_eq!(codes[0].version(), 1);
    assert!((2..7).contains(&codes[1].version()));
    assert_eq!(codes[2].version(), 7);
    codes
}

/// A `w` x `h` picture whose pixel (x, y) is `f(x, y)`.
fn picture(w: u32, h: u32, f: impl Fn(u32, u32) -> Rgba) -> Picture {
    let f = &f;
    let px = (0..h).flat_map(|y| (0..w).flat_map(move |x| f(x, y)));
    Picture::from_rgba(w, h, px.collect(), &Limits::default()).unwrap()
}

/// A repeatable pseudo-random byte for (x, y, salt).
fn hash(x: u32, y: u32, salt: u32) -> u8 {
    let mut v =
        x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ salt.wrapping_mul(0xC2B2_AE3D);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2C1B_3C6D);
    v ^= v >> 12;
    (v >> 8) as u8
}

/// Opaque noise the size of the code area (modules x module_px), so it is
/// used as it is, with no resize.
fn noise_for(code: &Code, s: &Style) -> Picture {
    let side = code.size() as u32 * s.module_px;
    picture(side, side, |x, y| {
        [hash(x, y, 1), hash(x, y, 2), hash(x, y, 3), 255]
    })
}

/// Mono dot side and offset in pixels, from docs/design.md (Art codes): the
/// whole-pixel size with equal margins nearest to module_px * dot_ratio, ties
/// going to the larger dot (a margin within a thousandth of a pixel of a half
/// counts as the half), so offset = (module_px - side) / 2 exactly.
/// Also the colour dot whenever its edges fall on whole pixels.
fn dot(px: u32, ratio: f32) -> (u32, u32) {
    let margin = px as f64 * (1.0 - ratio as f64) / 2.0;
    let off = (margin - 0.5 - 1e-3).ceil().max(0.0) as u32;
    (px - 2 * off, off)
}

/// Share of pixel `s` (0..module_px) of a module, along one axis, that a
/// colour dot covers, from docs/design.md (Art codes): the dot is exactly
/// module_px * dot_ratio wide, centred.
fn cover(px: u32, ratio: f32, s: u32) -> f64 {
    let w = px as f64 * ratio as f64;
    let lo = (px as f64 - w) / 2.0;
    ((s as f64 + 1.0).min(lo + w) - (s as f64).max(lo)).clamp(0.0, 1.0)
}

/// Weight of the QR colour in pixel (sx, sy) of a colour module, out of 255.
fn weight(px: u32, ratio: f32, sx: u32, sy: u32) -> u32 {
    (cover(px, ratio, sx) * cover(px, ratio, sy) * 255.0).round() as u32
}

/// `qr` laid over `pic` with weight `w` out of 255, every channel rounded.
fn mix(pic: Rgba, qr: Rgba, w: u32) -> Rgba {
    std::array::from_fn(|i| ((pic[i] as u32 * (255 - w) + qr[i] as u32 * w + 127) / 255) as u8)
}

/// What an output pixel belongs to.
#[derive(Debug, PartialEq)]
enum Spot {
    /// Quiet zone or a function module: drawn as in the plain code.
    Fixed,
    /// Fully inside the dot of a data module, at this position in the code area.
    Dot(u32, u32),
    /// Partly inside a colour dot: QR colour and picture mixed with this
    /// weight of QR colour, out of 255.
    Edge(u32, u32, u32),
    /// The rest of a data module, at this position in the code area.
    Picture(u32, u32),
}

fn spot(code: &Code, s: &Style, a: &ArtOptions, x: u32, y: u32) -> Spot {
    let (px, qz) = (s.module_px, s.quiet_zone);
    let size = code.size() as u32;
    let (mx, my) = ((x / px).wrapping_sub(qz), (y / px).wrapping_sub(qz));
    if mx >= size || my >= size || code.role(mx as usize, my as usize) == ModuleRole::Function {
        return Spot::Fixed;
    }
    let (cx, cy) = (x - qz * px, y - qz * px);
    let w = if a.color == ColorMode::Mono {
        let (side, off) = dot(px, a.dot_ratio);
        let inside = |v: u32| (off..off + side).contains(&(v % px));
        if inside(x) && inside(y) { 255 } else { 0 }
    } else {
        weight(px, a.dot_ratio, x % px, y % px)
    };
    match w {
        255 => Spot::Dot(cx, cy),
        0 => Spot::Picture(cx, cy),
        w => Spot::Edge(cx, cy, w),
    }
}

fn render(code: &Code, s: &Style, pic: &Picture, a: &ArtOptions) -> Image {
    Renderer::cpu().render_art(code, s, pic, a).unwrap()
}

/// Calls `check(pixel, basic render pixel, spot)` for every output pixel.
fn each_pixel(
    code: &Code,
    s: &Style,
    a: &ArtOptions,
    img: &Image,
    mut check: impl FnMut(Rgba, Rgba, Spot),
) {
    let basic = Renderer::cpu().render(code, s).unwrap();
    assert_eq!((img.width(), img.height()), (basic.width(), basic.height()));
    for y in 0..img.height() {
        for x in 0..img.width() {
            check(img.pixel(x, y), basic.pixel(x, y), spot(code, s, a, x, y));
        }
    }
}

// Function modules and the quiet zone look exactly as in the plain code, whatever the picture.
// (Function modules: finders, separators, timing, alignment, format and version information.)
// That holds for opaque colours; a see-through one lets the picture show
// (see_through_qr_colours_are_laid_over_the_picture).
#[test]
fn function_modules_and_quiet_zone_match_basic_render() {
    let s = style();
    let variants: [fn(&mut ArtOptions); 5] = [
        |_| {},
        |a| a.fit = Fit::Cover,
        |a| a.color = ColorMode::Mono,
        |a| (a.contrast, a.brightness) = (2.5, 0.6),
        |a| a.dot_ratio = 0.2,
    ];
    for code in codes() {
        // the 400 x 300 photos are resized on every render, slow in a debug
        // build, so larger codes get noise the size of their code area
        let pictures = match code.version() {
            1 => fixture_pictures(),
            _ => vec![("noise", noise_for(&code, &s)); 5],
        };
        for ((name, pic), variant) in pictures.iter().zip(variants) {
            let mut a = ArtOptions::default();
            variant(&mut a);
            let mut fixed = 0;
            each_pixel(
                &code,
                &s,
                &a,
                &render(&code, &s, pic, &a),
                |got, want, spot| {
                    if spot == Spot::Fixed {
                        assert_eq!(got, want, "version {} {name} {a:?}", code.version());
                        fixed += 1;
                    }
                },
            );
            assert!(fixed > 0);
        }
    }
}

// The default dot is 0.55 of the module wide (docs/design.md, Art codes): the
// smallest round ratio whose blended colour dots pass the scan stress tests at
// every module size, with margin (docs/tuning.md).
#[test]
fn default_dot_ratio_is_0_55() {
    assert_eq!(ArtOptions::default().dot_ratio, 0.55);
}

// In colour, each data module has a dot exactly module_px * dot_ratio wide,
// centred, in the module's QR colour. Pixels the dot covers only in part mix
// the QR colour and the picture by the share covered; the rest of the module
// shows the picture.
#[test]
fn colour_dots_are_exactly_dot_ratio_wide_with_blended_edges() {
    // (module_px, dot_ratio, share of each pixel covered), worked by hand:
    let full = |n: usize| vec![1.0; n];
    let hand: Vec<(u32, f32, Vec<f64>)> = vec![
        (8, 0.5, vec![0., 0., 1., 1., 1., 1., 0., 0.]), // the default: 4 px exactly
        (10, 0.5, vec![0., 0., 0.5, 1., 1., 1., 1., 0.5, 0., 0.]), // 5 px, 2.5 px margins
        (9, 0.5, vec![0., 0., 0.75, 1., 1., 1., 0.75, 0., 0.]), // 4.5 px, 2.25 px margins
        (8, 0.3, vec![0., 0., 0.2, 1., 1., 0.2, 0., 0.]), // 2.4 px
        (8, 0.2, vec![0., 0., 0., 0.8, 0.8, 0., 0., 0.]), // 1.6 px
        (8, 0.85, vec![0.4, 1., 1., 1., 1., 1., 1., 0.4]), // 6.8 px
        // 15.000001 px in f32: the extra millionth weighs nothing
        (25, 0.6, [vec![0.; 5], full(15), vec![0.; 5]].concat()),
        (32, 1.0, full(32)),
    ];
    for (px, ratio, shares) in &hand {
        for (s, share) in shares.iter().enumerate() {
            let got = cover(*px, *ratio, s as u32);
            assert!(
                (got - share).abs() < 1e-6,
                "{px} px x {ratio}, pixel {s}: {got}"
            );
        }
    }
    // plus every module size with two ratios k/32 (exact in binary), every k
    // in 7..=32 used twice. Their weights are integer arithmetic, not the
    // float formula: in 1/64 px the dot spans 32 px - px k to 32 px + px k.
    let grid: Vec<(u32, f32)> = (8..=32u32)
        .flat_map(|px| [px - 1, 40 - px].map(|k| (px, k)))
        .map(|(px, k)| {
            let c64 = |s: u32| {
                (64 * (s + 1))
                    .min(32 * px + px * k)
                    .saturating_sub((64 * s).max(32 * px - px * k))
            };
            let ratio = k as f32 / 32.0;
            for sy in 0..px {
                for sx in 0..px {
                    let want = (c64(sx) * c64(sy) * 255 + 2048) / 4096;
                    assert_eq!(weight(px, ratio, sx, sy), want, "{px} px x {k}/32");
                }
            }
            (px, ratio)
        })
        .collect();
    let cases: Vec<(u32, f32)> = hand
        .iter()
        .map(|(px, r, _)| (*px, *r))
        .chain(grid)
        .collect();

    let code = Code::encode("hello", &EncodeOptions::default()).unwrap();
    let fill = [200, 40, 160, 255]; // neither dark nor light
    std::thread::scope(|t| {
        for chunk in cases.chunks(cases.len().div_ceil(4)) {
            let code = &code;
            t.spawn(move || {
                for &(px, ratio) in chunk {
                    let mut s = style();
                    s.module_px = px;
                    s.quiet_zone = 4;
                    let mut a = ArtOptions::default();
                    a.dot_ratio = ratio;
                    // code-area size, so no resize blurs the fill
                    let side = code.size() as u32 * px;
                    let pic = &picture(side, side, |_, _| fill);
                    let img = render(code, &s, pic, &a);
                    let mut data = 0;
                    each_pixel(code, &s, &a, &img, |got, want, spot| {
                        if let Spot::Picture(x, y) | Spot::Dot(x, y) | Spot::Edge(x, y, _) = spot {
                            let w = weight(px, ratio, x % px, y % px);
                            assert_eq!(got, mix(fill, want, w), "{px} px x {ratio}");
                            data += 1;
                        }
                    });
                    assert!(data > 0);
                }
            });
        }
    });
}

// In mono, each data module has a dot of whole pixels: the mono dot rule's
// size and place, in the module's QR colour, so the code keeps its two colours.
// Every other pixel of the module shows the picture.
#[test]
fn mono_dots_are_whole_pixels_with_equal_margins() {
    // (module_px, dot_ratio, dot side, offset), worked by hand:
    let hand = [
        (8, 0.55, 4, 2),   // the default: 4.4 -> 4, margins 2 and 2
        (8, 0.5, 4, 2),    // 4 exactly
        (8, 0.6, 4, 2),    // 4.8 is nearer 4 than 6
        (8, 0.65, 6, 1),   // 5.2 is nearer 6 than 4
        (10, 0.5, 6, 2),   // 5 is as near 4 as 6: the larger
        (10, 0.7, 8, 1),   // 6.9999999 in f32 counts as the tie 7: the larger, 8
        (20, 0.55, 12, 4), // 11.0000002 in f32: the tie 11 -> 12
        (25, 0.6, 15, 5),  // 15.000001 in f32 -> 15
        (9, 0.5, 5, 2),    // 4.5 -> 5 (odd sizes in an odd module)
        (8, 0.2, 2, 3),    // 1.6 -> 2
        (12, 0.75, 10, 1), // 9 is as near 8 as 10: the larger
        (11, 0.3, 3, 4),   // 3.3 -> 3
        (16, 0.35, 6, 5),  // 5.6 -> 6
        (8, 0.85, 6, 1),   // 6.8 -> 6
        (8, 0.95, 8, 0),   // 7.6 -> the whole module
        (32, 1.0, 32, 0),  // whole module
    ];
    // plus every module size with two ratios k/32 (exact in binary), every k
    // in 7..=32 used twice. Their expected margin is integer arithmetic, not
    // the float formula: px (32 - k) / 64 rounded to the nearest whole pixel,
    // halves down.
    let grid = (8..=32u32).flat_map(|px| {
        [px - 1, 40 - px].map(|k| {
            let off = (px * (32 - k)).saturating_sub(32).div_ceil(64);
            (px, k as f32 / 32.0, px - 2 * off, off)
        })
    });
    let cases: Vec<(u32, f32)> = hand
        .into_iter()
        .chain(grid)
        .map(|(px, ratio, side, off)| {
            // the helper every pixel check below relies on must agree
            assert_eq!(dot(px, ratio), (side, off), "{px} px x {ratio}");
            (px, ratio)
        })
        .collect();

    let code = Code::encode("hello", &EncodeOptions::default()).unwrap();
    std::thread::scope(|t| {
        for chunk in cases.chunks(cases.len().div_ceil(4)) {
            let code = &code;
            t.spawn(move || {
                for &(px, ratio) in chunk {
                    let mut s = style();
                    s.module_px = px;
                    s.quiet_zone = 4;
                    let mut a = ArtOptions::default();
                    a.color = ColorMode::Mono;
                    a.dot_ratio = ratio;
                    // white turns light in mono, so the dot shows on dark and light modules alike
                    let side = code.size() as u32 * px;
                    let pic = &picture(side, side, |_, _| [255; 4]);
                    let mut dots = 0;
                    each_pixel(
                        code,
                        &s,
                        &a,
                        &render(code, &s, pic, &a),
                        |got, want, spot| match spot {
                            Spot::Dot(..) => {
                                assert_eq!(got, want, "{px} px x {ratio}: dot pixel");
                                dots += 1;
                            }
                            Spot::Picture(..) => {
                                assert_eq!(got, s.light, "{px} px x {ratio}: around the dot")
                            }
                            Spot::Edge(..) => panic!("mono pixels are never mixed"),
                            Spot::Fixed => {}
                        },
                    );
                    let (side, _) = dot(px, ratio);
                    assert!(dots > 0 && dots % (side * side) == 0);
                }
            });
        }
    });
}

// With dot_ratio 1.0 the art code is pixel for pixel the plain code, whatever the picture.
#[test]
fn full_size_dots_give_the_plain_code() {
    let s = style();
    for code in codes() {
        let mut a = ArtOptions::default();
        a.dot_ratio = 1.0;
        let plain = Renderer::cpu().render(&code, &s).unwrap();
        assert_eq!(render(&code, &s, &noise_for(&code, &s), &a), plain);
    }
}

// An unadjusted colour picture the size of the code area shows through every data module unchanged.
// (Colour mode, contrast and brightness 1.0: each picture pixel of a data
// module is the input picture's pixel at the same place.)
#[test]
fn unadjusted_picture_shows_through_unchanged() {
    let s = style();
    for code in codes() {
        let pic = noise_for(&code, &s);
        let a = ArtOptions::default();
        let mut shown = 0;
        each_pixel(
            &code,
            &s,
            &a,
            &render(&code, &s, &pic, &a),
            |got, want, spot| match spot {
                Spot::Picture(x, y) => {
                    assert_eq!(got, pic.as_image().pixel(x, y), "code-area pixel ({x},{y})");
                    shown += 1;
                }
                Spot::Edge(x, y, w) => assert_eq!(got, mix(pic.as_image().pixel(x, y), want, w)),
                Spot::Dot(..) => assert_eq!(got, want),
                Spot::Fixed => {}
            },
        );
        assert!(shown > 0);
    }
}

/// BT.601 luma (0.299 R + 0.587 G + 0.114 B), the usual perceived brightness.
fn luma(p: Rgba) -> f64 {
    0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64
}

// Mono art codes contain only the code's two colours, split at mid-grey.
// Each picture pixel darker than mid-grey becomes the dark colour, each
// brighter one the light colour (pixels within 2 levels are not judged).
#[test]
fn mono_uses_only_the_two_colours_split_at_mid_grey() {
    let s = style();
    let mut a = ArtOptions::default();
    a.color = ColorMode::Mono;
    let code = &codes()[1];
    let two = |p: Rgba| p == s.dark || p == s.light;
    for (name, pic) in fixture_pictures() {
        let img = render(code, &s, &pic, &a);
        assert!(
            img.pixels().chunks(4).all(|p| two(p.try_into().unwrap())),
            "{name}"
        );
    }
    let pic = noise_for(code, &s);
    let (mut dark, mut light) = (0, 0);
    each_pixel(code, &s, &a, &render(code, &s, &pic, &a), |got, _, spot| {
        assert!(two(got));
        if let Spot::Picture(x, y) = spot {
            let l = luma(pic.as_image().pixel(x, y));
            if l < 126.0 {
                assert_eq!(got, s.dark, "luma {l:.1}");
                dark += 1;
            } else if l > 130.0 {
                assert_eq!(got, s.light, "luma {l:.1}");
                light += 1;
            }
        }
    });
    assert!(dark > 1000 && light > 1000);
}

// Changing the picture changes only picture pixels, and both codes scan as the same text.
// Function modules, quiet zone and dots stay identical; both decoders read
// both codes, also after the three degradations.
#[test]
fn picture_changes_only_picture_pixels_and_both_scan() {
    let text = "https://example.com/metamorphic";
    let code = Code::encode(text, &EncodeOptions::default()).unwrap();
    let (s, a) = (Style::default(), ArtOptions::default());
    let pictures = fixture_pictures();
    let one = render(&code, &s, &pictures[0].1, &a); // dark photo
    let two = render(&code, &s, &pictures[1].1, &a); // light photo
    let (mut picture_px, mut differ) = (0, 0);
    for y in 0..one.height() {
        for x in 0..one.width() {
            if let Spot::Picture(..) | Spot::Edge(..) = spot(&code, &s, &a, x, y) {
                picture_px += 1;
                differ += (one.pixel(x, y) != two.pixel(x, y)) as u32;
            } else {
                assert_eq!(one.pixel(x, y), two.pixel(x, y), "({x},{y})");
            }
        }
    }
    // the 4:3 photos leave a light band (a quarter of the area) in both
    assert!(
        differ * 3 > picture_px * 2,
        "{differ} of {picture_px} picture pixels differ"
    );
    common::assert_scans(&one, text);
    common::assert_scans(&two, text);
}

// Cover shows a wide picture's centred square; Contain shows all of it, centred, padded light.
#[test]
fn contain_and_cover_place_the_expected_regions() {
    // 12 px modules: the code area S = 21 * 12 = 252 px. A 2S x S picture of
    // four bands A B C D, each S/2 = 126 px wide. Cover cuts the centred
    // S x S square, bands B and C, with no resize. Contain halves the picture
    // to S x S/2 (an exact 2:1 average inside each band), so bands are 63 px
    // wide, in rows S/4..3S/4 = 63..189, and the rest is light.
    let mut s = style();
    s.module_px = 12;
    let code = Code::encode("hello", &EncodeOptions::default()).unwrap();
    let side = code.size() as u32 * s.module_px;
    assert_eq!(side, 252);
    let bands: [Rgba; 4] = [
        [200, 30, 30, 255],
        [30, 160, 40, 255],
        [40, 60, 220, 255],
        [230, 200, 20, 255],
    ];
    let half = side / 2;
    let wide = picture(2 * side, side, |x, _| bands[(x / half) as usize]);
    let tall = picture(side, 2 * side, |_, y| bands[(y / half) as usize]);
    for (pic, along_x) in [(&wide, true), (&tall, false)] {
        for fit in [Fit::Cover, Fit::Contain] {
            let mut a = ArtOptions::default();
            a.fit = fit;
            each_pixel(
                &code,
                &s,
                &a,
                &render(&code, &s, pic, &a),
                |got, _, spot| {
                    if let Spot::Picture(x, y) = spot {
                        // position along the picture's long side, and across it
                        let (along, across) = if along_x { (x, y) } else { (y, x) };
                        let want = match fit {
                            Fit::Cover => bands[1 + (along / half) as usize],
                            _ if !(side / 4..3 * side / 4).contains(&across) => s.light,
                            _ => bands[(along / (side / 4)) as usize],
                        };
                        assert_eq!(
                            got, want,
                            "{fit:?} wide={along_x} code-area pixel ({x},{y})"
                        );
                    }
                },
            );
        }
    }
}

// Transparent picture pixels show the light colour; half-transparent ones mix with it by opacity.
// Mixing: (pixel * a + light * (255 - a)) / 255, within 1 level.
#[test]
fn transparent_picture_pixels_show_the_light_colour() {
    let s = style();
    let code = &codes()[1];
    let side = code.size() as u32 * s.module_px;
    // left half fully transparent (with stray colour values), right half any opacity
    let pic = picture(side, side, |x, y| {
        let alpha = if x < side / 2 { 0 } else { hash(x, y, 4) };
        [hash(x, y, 1), hash(x, y, 2), hash(x, y, 3), alpha]
    });
    let a = ArtOptions::default();
    each_pixel(code, &s, &a, &render(code, &s, &pic, &a), |got, _, spot| {
        if let Spot::Picture(x, y) = spot {
            let p = pic.as_image().pixel(x, y);
            if p[3] == 0 {
                assert_eq!(got, s.light, "({x},{y})");
            }
            let t = p[3] as f64 / 255.0;
            for c in 0..3 {
                let want = p[c] as f64 * t + s.light[c] as f64 * (1.0 - t);
                assert!(
                    (got[c] as f64 - want.round()).abs() <= 1.0,
                    "({x},{y}) {p:?}: {got:?}"
                );
            }
            assert_eq!(got[3], 255);
        }
    });
}

// With a see-through light colour, transparent picture pixels stay see-through like the margin.
// (style.rs allows it: "a transparent background is fine".)
#[test]
fn transparent_picture_stays_see_through_on_a_see_through_background() {
    let mut s = Style::default();
    s.light = [255, 255, 255, 0];
    let code = &codes()[0];
    let pic = picture(8, 8, |_, _| [0, 0, 0, 0]);
    let a = ArtOptions::default();
    each_pixel(code, &s, &a, &render(code, &s, &pic, &a), |got, _, spot| {
        if let Spot::Picture(..) = spot {
            assert_eq!(got, s.light);
        }
    });
}

// A see-through colour adds only what shows to a dot's edge: its invisible RGB never tints the
// mix. (Colour mode, 8 px modules at the default 0.55: edge pixels are covered 0.2 or 0.04.)
#[test]
fn dot_edges_mix_only_what_shows_of_see_through_colours() {
    let code = &codes()[0];
    let a = ArtOptions::default();
    // invisible white light, invisible picture: a dark dot's edge is dark, as opaque as covered
    let mut s = Style::default();
    s.light = [255, 255, 255, 0];
    let pic = picture(8, 8, |_, _| [0, 0, 0, 0]);
    let mut edges = 0;
    each_pixel(
        code,
        &s,
        &a,
        &render(code, &s, &pic, &a),
        |got, want, spot| {
            if let Spot::Edge(_, _, w) = spot {
                let dark_edge = [0, 0, 0, w as u8];
                assert_eq!(got, if want == s.light { s.light } else { dark_edge });
                edges += 1;
            }
        },
    );
    assert!(edges > 0);
    // invisible black light over an opaque red picture: a light dot, edge and all, shows the
    // red picture unchanged, with no dark ring and no hole
    s.light = [0, 0, 0, 0];
    let pic = picture(8, 8, |_, _| [255, 0, 0, 255]);
    each_pixel(
        code,
        &s,
        &a,
        &render(code, &s, &pic, &a),
        |got, want, spot| {
            if matches!(spot, Spot::Edge(..) | Spot::Dot(..)) && want == s.light {
                assert_eq!(got, [255, 0, 0, 255]);
            }
        },
    );
}

/// `qr` laid over `pic` (Porter-Duff "over") where it covers `w` out of 255
/// of the pixel, in floating point: RGB and alpha, 0 to 255.
fn laid_over(pic: Rgba, qr: Rgba, w: u32) -> [f64; 4] {
    let s = qr[3] as f64 / 255.0 * w as f64 / 255.0;
    let p = pic[3] as f64 / 255.0;
    let a = s + p * (1.0 - s);
    let c = |i: usize| (qr[i] as f64 * s + pic[i] as f64 * p * (1.0 - s)) / a;
    [c(0), c(1), c(2), a * 255.0]
}

// A see-through QR colour is laid over the picture, as the SVG draws it: function modules, dots
// and dot edges let the picture show, so over an opaque picture the code area has no see-through
// pixel. The quiet zone stays the light colour.
#[test]
fn see_through_qr_colours_are_laid_over_the_picture() {
    let code = &codes()[1];
    let colours: [(Rgba, Rgba); 4] = [
        ([20, 30, 90, 255], [240, 230, 200, 0]),   // clear light
        ([255, 255, 255, 255], [0, 0, 0, 0]),      // a light code: white on clear
        ([20, 30, 90, 128], [240, 230, 200, 255]), // half see-through dark
        ([20, 30, 90, 255], [240, 230, 200, 128]), // half see-through light
    ];
    // 0.55 of a 10 px module has mixed edge pixels, 0.6 has none
    for ((dark, light), ratio) in colours.into_iter().flat_map(|c| [(c, 0.55), (c, 0.6)]) {
        let mut s = style();
        (s.dark, s.light) = (dark, light);
        let pic = noise_for(code, &s);
        let mut a = ArtOptions::default();
        a.dot_ratio = ratio;
        let img = render(code, &s, &pic, &a);
        let plain = Renderer::cpu().render(code, &s).unwrap();
        let (px, qz, size) = (s.module_px, s.quiet_zone, code.size() as u32);
        let mut seen = 0;
        for y in 0..img.height() {
            for x in 0..img.width() {
                let (got, qr) = (img.pixel(x, y), plain.pixel(x, y));
                let (mx, my) = ((x / px).wrapping_sub(qz), (y / px).wrapping_sub(qz));
                if mx >= size || my >= size {
                    assert_eq!(got, light, "quiet zone ({x},{y})");
                    continue;
                }
                let p = pic.as_image().pixel(x - qz * px, y - qz * px);
                let w = match spot(code, &s, &a, x, y) {
                    Spot::Fixed | Spot::Dot(..) => 255,
                    Spot::Edge(_, _, w) => w,
                    Spot::Picture(..) => 0,
                };
                let want = laid_over(p, qr, w);
                let at = format!("{dark:?} on {light:?} at {ratio}, ({x},{y}) {p:?} {w}");
                assert_eq!(got[3], 255, "{at}: {got:?}");
                for c in 0..3 {
                    assert!((got[c] as f64 - want[c]).abs() <= 1.0, "{at}: {got:?}");
                }
                seen += (qr[3] < 255 && w > 0) as u32;
            }
        }
        assert!(seen > 0);
    }
}

// In mono, transparent picture pixels still show the light colour when it is darker than mid-grey.
// Style allows dark black with light grey 110 (contrast 110 >= 51), but mono
// splits at a fixed 128, after transparency has become the light colour.
#[test]
fn mono_keeps_transparent_areas_light_with_a_dim_light_colour() {
    let mut s = Style::default();
    s.light = [110, 110, 110, 255];
    let code = &codes()[0];
    let pic = picture(8, 8, |_, _| [0, 0, 0, 0]);
    let mut a = ArtOptions::default();
    a.color = ColorMode::Mono;
    each_pixel(code, &s, &a, &render(code, &s, &pic, &a), |got, _, spot| {
        if let Spot::Picture(..) = spot {
            assert_eq!(got, s.light);
        }
    });
}

/// Weight of the QR colour in each pixel of a dark data module with round dots,
/// row by row, read off a black code drawn over a white picture.
fn round_weights(px: u32, ratio: f32, color: ColorMode) -> Vec<u8> {
    let code = Code::encode("hello", &EncodeOptions::default()).unwrap();
    let mut s = Style::default();
    s.module_px = px;
    let mut a = ArtOptions::default();
    (a.dot_ratio, a.color) = (ratio, color);
    s.module_shape = ModuleShape::Round;
    let img = render(&code, &s, &picture(50, 50, |_, _| [255; 4]), &a);
    let (mx, my) = (0..code.size())
        .flat_map(|y| (0..code.size()).map(move |x| (x, y)))
        .find(|&(x, y)| code.role(x, y) == ModuleRole::Data && code.is_dark(x, y))
        .unwrap();
    let at = |m: usize| (m as u32 + s.quiet_zone) * px;
    (0..px * px)
        .map(|i| 255 - img.pixel(at(mx) + i % px, at(my) + i / px)[0])
        .collect()
}

// In colour, a round dot is a centred circle module_px * dot_ratio across: each
// pixel's weight is the share of it inside, counted here on a 64 x 64 grid.
#[test]
fn round_colour_dots_weigh_pixels_by_the_share_inside_the_circle() {
    for px in [8, 9, 10, 13, 32] {
        for ratio in [0.2, 0.55, 0.62, 1.0] {
            let got = round_weights(px, ratio, ColorMode::Color);
            let (r, c) = (px as f64 * ratio as f64 / 2.0, px as f64 / 2.0);
            for (i, &w) in got.iter().enumerate() {
                let (x, y) = (i as u32 % px, i as u32 / px);
                let d = |p: u32, k: u32| p as f64 + (k as f64 + 0.5) / 64.0 - c;
                let inside = (0..64 * 64)
                    .filter(|k| d(x, k % 64).powi(2) + d(y, k / 64).powi(2) < r * r)
                    .count();
                let want = inside as f64 / 4096.0 * 255.0;
                assert!(
                    (w as f64 - want).abs() <= 3.0,
                    "{px} px x {ratio}, pixel ({x},{y}): {w}, not {want}"
                );
                // the same from every side
                let at = |x: u32, y: u32| got[(y * px + x) as usize];
                assert_eq!(w, at(px - 1 - x, y), "{px} px x {ratio}: left and right");
                assert_eq!(w, at(x, px - 1 - y), "{px} px x {ratio}: top and bottom");
            }
        }
    }
}

// In mono, a round dot is the pixels whose centres lie in a circle as wide as
// the square mono dot. Drawn by hand.
#[test]
fn round_mono_dots_are_whole_pixels() {
    let cases: [(u32, f32, &[&str]); 4] = [
        (8, 0.2, &["##", "##"]), // 2 px: too small to round off
        (8, 0.55, &[".##.", "####", "####", ".##."]),
        (9, 0.55, &[".###.", "#####", "#####", "#####", ".###."]),
        (
            8,
            1.0,
            &[
                "..####..", ".######.", "########", "########", "########", "########", ".######.",
                "..####..",
            ],
        ),
    ];
    for (px, ratio, rows) in cases {
        let off = (px as usize - rows.len()) / 2;
        let mut want = vec![0; (px * px) as usize];
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                want[(y + off) * px as usize + x + off] = if c == '#' { 255 } else { 0 };
            }
        }
        let got = round_weights(px, ratio, ColorMode::Mono);
        assert_eq!(got, want, "{px} px x {ratio}");
    }
}

// Round finder patterns in an art code are the plain code's, whatever the
// picture, and mono keeps two colours. Timing and alignment patterns stay
// square even when modules are round.
#[test]
fn art_codes_draw_round_finders_and_square_timing() {
    let mut s = style();
    let code = &codes()[1];
    let square = Renderer::cpu().render(code, &s).unwrap();
    (s.module_shape, s.finder_shape) = (ModuleShape::Round, FinderShape::Round);
    let plain = Renderer::cpu().render(code, &s).unwrap();
    let (px, qz, far) = (s.module_px, s.quiet_zone, code.size() as u32 - 7);
    for color in [ColorMode::Color, ColorMode::Mono] {
        let mut a = ArtOptions::default();
        a.color = color;
        let img = render(code, &s, &noise_for(code, &s), &a);
        let (mut finder, mut other) = (0, 0);
        each_pixel(code, &s, &a, &img, |_, _, _| {}); // same size as the plain code
        for y in 0..img.height() {
            for x in 0..img.width() {
                let (mx, my) = ((x / px).wrapping_sub(qz), (y / px).wrapping_sub(qz));
                let size = code.size() as u32;
                if mx >= size || my >= size {
                    continue;
                }
                if code.role(mx as usize, my as usize) != ModuleRole::Function {
                    continue;
                }
                let got = img.pixel(x, y);
                if (mx < 7 || mx >= far) && (my < 7 || my >= far) && !(mx >= far && my >= far) {
                    finder += 1;
                    if color == ColorMode::Mono {
                        assert!(got == s.dark || got == s.light, "({x},{y}): {got:?}");
                    } else {
                        assert_eq!(got, plain.pixel(x, y), "({x},{y})");
                    }
                } else {
                    other += 1;
                    assert_eq!(got, square.pixel(x, y), "({x},{y})");
                }
            }
        }
        assert!(finder == 3 * 49 * px * px && other > 0);
    }
}

/// The share of pixel (`x`, `y`) inside a square of `side` with corners of
/// radius `r`, its top left corner at (`left`, `top`): counted on a 32 x 32 grid.
fn share(x: u32, y: u32, (left, top): (f64, f64), side: f64, r: f64) -> f64 {
    let into = |p: u32, k: u32, from: f64| {
        let v = p as f64 + (k as f64 + 0.5) / 32.0 - from;
        // how far outside the square, or into a corner's own square
        (
            (r - v).max(v - (side - r)).max(0.0),
            (0.0..=side).contains(&v),
        )
    };
    let inside = (0..32 * 32).filter(|k| {
        let ((dx, across), (dy, down)) = (into(x, k % 32, left), into(y, k / 32, top));
        across && down && dx * dx + dy * dy <= r * r
    });
    inside.count() as f64 / 1024.0
}

// Rounded alignment patterns are a dark frame, a light hole and a dark centre
// laid straight on the picture, which shows around the frame. Every other
// function module outside the finder patterns is the plain code's.
#[test]
fn rounded_alignment_patterns_lie_on_the_picture() {
    let (mut s, code) = (style(), &codes()[1]);
    let square = Renderer::cpu().render(code, &s).unwrap();
    s.finder_shape = FinderShape::Rounded;
    let (px, qz, n) = (s.module_px, s.quiet_zone, code.size() as u32);
    let first = n - 9; // the only alignment pattern of versions 2 to 6
    // one colour, so that a neighbour's pixel can't pass for the right one
    let paint = [200, 40, 120, 255];
    let pic = picture(20, 20, |_, _| paint);
    for color in [ColorMode::Color, ColorMode::Mono] {
        let mut a = ArtOptions::default();
        a.color = color;
        let img = render(code, &s, &pic, &a);
        let under = if color == ColorMode::Mono {
            s.dark
        } else {
            paint
        };
        for y in 0..n * px {
            for x in 0..n * px {
                let (mx, my) = (x / px, y / px);
                let got = img.pixel(x + qz * px, y + qz * px);
                let within = |v: u32| (first..first + 5).contains(&v);
                if !(within(mx) && within(my)) {
                    let finder = (mx < 7 || mx >= n - 7) && (my < 7 || my >= n - 7);
                    let function = code.role(mx as usize, my as usize) == ModuleRole::Function;
                    if function && !finder {
                        assert_eq!(got, square.pixel(x + qz * px, y + qz * px), "({x},{y})");
                    }
                    continue;
                }
                if color == ColorMode::Mono {
                    assert!(got == s.dark || got == s.light, "({x},{y}): {got:?}");
                    continue;
                }
                let part = |inset: f64, side: f64, r: f64| {
                    let at = (first as f64 + inset) * px as f64;
                    share(x, y, (at, at), side * px as f64, r * px as f64)
                };
                let (frame, hole, eye) = (
                    part(0.0, 5.0, 1.5),
                    part(1.0, 3.0, 1.0),
                    part(2.0, 1.0, 0.5),
                );
                for c in 0..3 {
                    let want = under[c] as f64 * (1.0 - frame)
                        + s.light[c] as f64 * (hole - eye)
                        + s.dark[c] as f64 * (frame - hole + eye);
                    assert!(
                        (got[c] as f64 - want).abs() <= 4.0,
                        "({x},{y}): {got:?}, not {want}"
                    );
                }
            }
        }
    }
}

// Rounded picture corners show the light colour outside a circle of 3 modules,
// wherever the picture lies: the whole code area, or the fitted picture inside
// it. The dots stay, and square corners are the default.
#[test]
fn rounded_picture_corners_show_the_light_colour() {
    let (s, code) = (style(), &codes()[0]);
    let (px, qz) = (s.module_px, s.quiet_zone);
    let area = code.size() as u32 * px;
    let paint = [200, 40, 120, 255];
    // (picture, fit, where it lands in the code area)
    let half = area.div_ceil(2);
    let cases = [
        (
            picture(20, 20, |_, _| paint),
            Fit::Contain,
            (0, 0, area, area),
        ),
        (
            picture(40, 20, |_, _| paint),
            Fit::Cover,
            (0, 0, area, area),
        ),
        (
            picture(40, 20, |_, _| paint),
            Fit::Contain,
            (0, (area - half) / 2, area, half),
        ),
        (
            picture(20, 40, |_, _| paint),
            Fit::Contain,
            ((area - half) / 2, 0, half, area),
        ),
    ];
    for (pic, fit, (left, top, w, h)) in &cases {
        let mut a = ArtOptions::default();
        a.fit = *fit;
        let before = render(code, &s, pic, &a);
        a.picture_corners = PictureCorners::Rounded;
        let img = render(code, &s, pic, &a);
        let r = 3.0 * px as f64;
        let mut rounded = 0;
        each_pixel(code, &s, &a, &img, |_, _, _| {}); // same size as the plain code
        for y in 0..img.height() {
            for x in 0..img.width() {
                let (got, was) = (img.pixel(x, y), before.pixel(x, y));
                let Spot::Picture(cx, cy) = spot(code, &s, &a, x, y) else {
                    if !matches!(spot(code, &s, &a, x, y), Spot::Edge(..)) {
                        assert_eq!(got, was, "a dot or function module at ({x},{y})");
                    }
                    continue;
                };
                assert!(x >= qz * px && y >= qz * px);
                // the distance into a corner's square, 0 away from the corners
                let into = |k: u32, v: u32, from: u32, len: u32| {
                    let v = v as f64 + (k as f64 + 0.5) / 32.0 - from as f64;
                    (
                        (r - v).max(v - (len as f64 - r)).max(0.0),
                        (0.0..=len as f64).contains(&v),
                    )
                };
                let inside = (0..32 * 32u32).filter(|k| {
                    let ((dx, across), (dy, down)) =
                        (into(k % 32, cx, *left, *w), into(k / 32, cy, *top, *h));
                    across && down && dx * dx + dy * dy <= r * r
                });
                let share = inside.count() as f64 / 1024.0;
                rounded += (share < 1.0 && was == paint) as u32;
                for c in 0..3 {
                    let want = s.light[c] as f64 * (1.0 - share) + paint[c] as f64 * share;
                    assert!(
                        (got[c] as f64 - want).abs() <= 4.0,
                        "({x},{y}): {got:?}, not {want}"
                    );
                }
            }
        }
        assert!(rounded > px * px / 4, "no corner in sight: {rounded}");
    }
}

// Mono keeps its two colours at the corners, and a clear light colour leaves
// them see-through.
#[test]
fn rounded_picture_corners_keep_mono_and_clear_colours() {
    let (mut s, code) = (style(), &codes()[0]);
    let pic = picture(20, 20, |_, _| [0, 0, 0, 255]);
    let mut a = ArtOptions::default();
    a.picture_corners = PictureCorners::Rounded;
    a.color = ColorMode::Mono;
    let last = (code.size() as u32 + s.quiet_zone) * s.module_px - 1;
    let img = render(code, &s, &pic, &a);
    assert_eq!(img.pixel(last, last), s.light);
    for y in 0..img.height() {
        for x in 0..img.width() {
            assert!([s.dark, s.light].contains(&img.pixel(x, y)), "({x},{y})");
        }
    }
    a.color = ColorMode::Color;
    s.light = [255, 255, 255, 0];
    assert_eq!(render(code, &s, &pic, &a).pixel(last, last)[3], 0);
}
