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

/// Dot side and offset in pixels, from docs/design.md (Art codes): the
/// smallest side of at least module_px * dot_ratio pixels (to a thousandth of
/// a pixel) that leaves equal margins, so offset = (module_px - side) / 2 exactly.
fn dot(px: u32, ratio: f32) -> (u32, u32) {
    let at_least = ((px as f64 * ratio as f64 - 1e-3).ceil() as u32).clamp(1, px);
    let side = at_least + (px - at_least) % 2;
    assert_eq!((px - side) % 2, 0);
    (side, (px - side) / 2)
}

/// What an output pixel belongs to.
#[derive(Debug, PartialEq)]
enum Spot {
    /// Quiet zone or a function module: drawn as in the plain code.
    Fixed,
    /// The dot in the middle of a data module.
    Dot,
    /// The rest of a data module, at this position in the code area.
    Picture(u32, u32),
}

fn spot(code: &Code, s: &Style, (side, off): (u32, u32), x: u32, y: u32) -> Spot {
    let (px, qz) = (s.module_px, s.quiet_zone);
    let size = code.size() as u32;
    let (mx, my) = ((x / px).wrapping_sub(qz), (y / px).wrapping_sub(qz));
    if mx >= size || my >= size || code.role(mx as usize, my as usize) == ModuleRole::Function {
        return Spot::Fixed;
    }
    let inside = |v: u32| (off..off + side).contains(&(v % px));
    if inside(x) && inside(y) {
        Spot::Dot
    } else {
        Spot::Picture(x - qz * px, y - qz * px)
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
    let d = dot(s.module_px, a.dot_ratio);
    for y in 0..img.height() {
        for x in 0..img.width() {
            check(img.pixel(x, y), basic.pixel(x, y), spot(code, s, d, x, y));
        }
    }
}

// Function modules and the quiet zone look exactly as in the plain code, whatever the picture.
// (Function modules: finders, separators, timing, alignment, format and version information.)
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

// The default dot is half the module wide (docs/design.md, Art codes).
#[test]
fn default_dot_is_half_the_module() {
    assert_eq!(ArtOptions::default().dot_ratio, 0.5);
}

// Each data module has a dot of exactly the spec's size and place, in the module's QR colour.
// Every other pixel of the module shows the picture.
#[test]
fn dots_have_spec_size_position_and_colour() {
    // (module_px, dot_ratio, dot side, offset), worked by hand:
    let hand = [
        (8, 0.5, 4, 2),     // the default: 4, margins 2 and 2
        (8, 0.6, 6, 1),     // 4.8 -> 5 leaves 3 (odd) -> 6
        (10, 0.6, 6, 2),    // 6 exactly
        (25, 0.6, 15, 5),   // 15.000001 in f32: the tolerance keeps it 15, not 16 -> 17
        (20, 0.2005, 6, 7), // 4.01 is past the tolerance: 5 leaves 15 -> 6
        (10, 0.25, 4, 3),   // 2.5 -> 3 leaves 7 -> 4
        (9, 0.5, 5, 2),     // 4.5 -> 5 leaves 4
        (8, 0.2, 2, 3),     // 1.6 -> 2 leaves 6
        (12, 0.75, 10, 1),  // 9 leaves 3 -> 10
        (11, 0.3, 5, 3),    // 3.3 -> 4 leaves 7 -> 5
        (16, 0.35, 6, 5),   // 5.6 -> 6 leaves 10
        (8, 0.85, 8, 0),    // 6.8 -> 7 leaves 1 -> the whole module
        (32, 1.0, 32, 0),   // whole module
    ];
    // plus every module size with two ratios k/32 (exact in binary), every k
    // in 7..=32 used twice. Their expected side is integer arithmetic, not
    // the float formula: ceil(px * k / 32), plus one if that leaves an odd margin.
    let grid = (8..=32u32).flat_map(|px| {
        [px - 1, 40 - px].map(|k| {
            let at_least = (px * k).div_ceil(32);
            let side = at_least + (px - at_least) % 2;
            (px, k as f32 / 32.0, side, (px - side) / 2)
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
                    let mut dots = 0;
                    each_pixel(
                        code,
                        &s,
                        &a,
                        &render(code, &s, pic, &a),
                        |got, want, spot| match spot {
                            Spot::Dot => {
                                assert_eq!(got, want, "{px} px x {ratio}: dot pixel");
                                dots += 1;
                            }
                            Spot::Picture(..) => {
                                assert_eq!(got, fill, "{px} px x {ratio}: around the dot")
                            }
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
                Spot::Dot => assert_eq!(got, want),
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
    let d = dot(s.module_px, a.dot_ratio);
    for y in 0..one.height() {
        for x in 0..one.width() {
            if let Spot::Picture(..) = spot(&code, &s, d, x, y) {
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
