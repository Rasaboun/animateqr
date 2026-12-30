//! Codes with a logo: what is drawn where, checked against the plain render and
//! the logo itself, and that both reference decoders read them.
mod common;
use animateqr::*;
use std::sync::Mutex;

const RED: Rgba = [200, 30, 30, 255];

fn logo(w: u32, h: u32, f: impl Fn(u32, u32) -> Rgba) -> Picture {
    let pixels = (0..w * h).flat_map(|i| f(i % w, i / w)).collect();
    Picture::from_rgba(w, h, pixels, &Limits::default()).unwrap()
}

fn encode(version: Option<u8>) -> Code {
    let mut e = EncodeOptions::for_logo();
    e.version = version;
    Code::encode("hello", &e).unwrap()
}

// A logo code is encoded for it: level H, and no smaller than version 3 unless
// the version is given. Longer texts get the version they need.
#[test]
fn for_logo_makes_room() {
    let code = encode(None);
    assert_eq!((code.version(), code.ec_level()), (3, EcLevel::H));
    assert_eq!(encode(Some(2)).version(), 2);
    let long = Code::encode(&"a".repeat(100), &EncodeOptions::for_logo()).unwrap();
    let mut plain = EncodeOptions::default();
    plain.ec_level = EcLevel::H;
    let same = Code::encode(&"a".repeat(100), &plain).unwrap();
    assert!(long.version() > 3 && long.version() == same.version());
}

// The logo's square is the odd number of modules at or under size x modules. One
// module around the logo is left light, and every other pixel is the plain code's.
#[test]
fn the_logo_lies_in_a_cleared_space_and_the_rest_is_the_plain_code() {
    // (version, modules, size, the logo's modules, logo width and height, rows cleared)
    let cases = [
        (3, 29, 0.25, 7, (50, 50), 9),   // 7.25
        (4, 33, 0.25, 7, (50, 50), 9),   // 8.25: not even
        (7, 45, 0.25, 11, (50, 50), 13), // over an alignment pattern
        (3, 29, 0.25, 7, (90, 30), 5),   // 2 1/3 modules high, touching 3, and 2 around
    ];
    for (version, n, size, side, (w, h), rows) in cases {
        let code = encode(Some(version));
        assert_eq!(code.size(), n);
        let mut s = Style::default();
        (s.module_px, s.quiet_zone) = (10, 2);
        s.light = [240, 230, 200, 255];
        s.finder_shape = FinderShape::Rounded;
        let mut o = LogoOptions::default();
        o.size = size;
        let plain = Renderer::cpu().render(&code, &s).unwrap();
        let img = Renderer::cpu()
            .render_logo(&code, &s, &logo(w, h, |_, _| RED), &o)
            .unwrap();
        assert_eq!((img.width(), img.height()), (plain.width(), plain.height()));
        let middle = (2.0 + n as f64 / 2.0) * 10.0;
        let half = |modules: f64| modules * 10.0 / 2.0;
        for y in 0..img.height() {
            for x in 0..img.width() {
                let (dx, dy) = (
                    (x as f64 + 0.5 - middle).abs(),
                    (y as f64 + 0.5 - middle).abs(),
                );
                let high = side as f64 * h as f64 / w as f64;
                let got = img.pixel(x, y);
                let at = format!("v{version} {w}x{h} ({x},{y})");
                if dx < half(side as f64) && dy < half(high) - 1.0 {
                    assert_eq!(got, RED, "{at}: the logo");
                } else if dx < half(side as f64 + 2.0) && dy < half(rows as f64) {
                    // a pixel of the logo's edge may round either way
                    if dx > half(side as f64) || dy > half(high) + 1.0 {
                        assert_eq!(got, s.light, "{at}: the space around it");
                    }
                } else {
                    assert_eq!(got, plain.pixel(x, y), "{at}: the code");
                }
            }
        }
    }
}

// Rounded corners and see-through logos show the light colour, clear included.
#[test]
fn the_light_colour_shows_through_and_around_the_logo() {
    let code = encode(None);
    for light in [[250, 240, 220, 255], [255, 255, 255, 0]] {
        let mut s = Style::default();
        s.light = light;
        let mut o = LogoOptions::default();
        let from = (4 + 11) * 8; // 29 modules, the logo's 7 start at 11
        let draw =
            |o: &LogoOptions, l: &Picture| Renderer::cpu().render_logo(&code, &s, l, o).unwrap();
        let ring = logo(70, 70, |x, y| match (x, y) {
            (20..50, 20..50) => [9, 9, 9, 0],
            _ => RED,
        });
        let img = draw(&o, &ring);
        assert_eq!(
            (img.pixel(from, from), img.pixel(from + 28, from + 28)),
            (RED, light)
        );
        o.corners = PictureCorners::Rounded;
        let img = draw(&o, &ring);
        let last = from + 7 * 8 - 1;
        for (x, y) in [(from, from), (last, from), (from, last), (last, last)] {
            assert_eq!(img.pixel(x, y), light, "corner ({x},{y})");
        }
        assert_eq!(img.pixel(from + 28, from), RED);
    }
}

// At the level and versions for_logo() picks, no allowed size is ever refused.
#[test]
fn every_size_fits_every_version_at_level_h() {
    let mut s = Style::default();
    s.module_px = 4;
    let red = logo(8, 8, |_, _| RED);
    for version in 3..=40 {
        let code = encode(Some(version));
        for percent in 10..=30 {
            let mut o = LogoOptions::default();
            o.size = percent as f32 / 100.0;
            let drawn = Renderer::cpu().render_logo(&code, &s, &red, &o);
            assert!(drawn.is_ok(), "v{version} at {percent}%");
        }
    }
}

/// Logos that are hard on a decoder: all dark, noise and stripes. (Not a QR code:
/// a reader may pick the inner one, whatever its size.)
fn hard_logos() -> Vec<(&'static str, Picture)> {
    let noise = |x: u32, y: u32| {
        let v = (x / 9).wrapping_mul(0x9E37_79B1) ^ (y / 9).wrapping_mul(0x5F35_6495);
        let v = v.wrapping_mul(0xC2B2_AE3D) >> 24;
        [v as u8, (v * 7) as u8, (v * 3) as u8, 255]
    };
    let stripes = |x: u32, _: u32| match x / 12 % 2 {
        0 => [0, 0, 0, 255],
        _ => [255; 4],
    };
    vec![
        ("black", logo(200, 200, |_, _| [0, 0, 0, 255])),
        ("noise", logo(200, 200, noise)),
        ("stripes", logo(200, 200, stripes)),
        ("wide", logo(300, 100, |_, _| [0, 0, 0, 255])),
    ]
}

// Every size the library accepts scans, at every level, in every kind of version.
#[test]
fn logo_codes_scan() {
    let logos = hard_logos();
    let mut cases = Vec::new();
    for ec in [EcLevel::L, EcLevel::M, EcLevel::Q, EcLevel::H] {
        for version in [3, 4, 5, 7, 8, 14, 20, 40] {
            for size in [0.1, 0.15, 0.2, 0.25, 0.3] {
                for l in 0..logos.len() {
                    // the large ones are slow to scan: one logo each
                    if version < 14 || l == 1 {
                        cases.push((ec, version, size, l));
                    }
                }
            }
        }
    }
    let (next, drawn) = (Mutex::new(cases.into_iter()), Mutex::new([0; 4]));
    let failed = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(8));
    std::thread::scope(|t| {
        for _ in 0..threads {
            t.spawn(|| {
                loop {
                    let Some((ec, version, size, l)) = next.lock().unwrap().next() else {
                        return;
                    };
                    let mut e = EncodeOptions::for_logo();
                    (e.ec_level, e.version) = (ec, Some(version));
                    let code = Code::encode("hello", &e).unwrap();
                    let (mut s, mut o) = (Style::default(), LogoOptions::default());
                    s.module_px = if version < 20 { 8 } else { 6 };
                    (s.module_shape, s.finder_shape) = (ModuleShape::Round, FinderShape::Rounded);
                    o.size = size;
                    let Ok(img) = Renderer::cpu().render_logo(&code, &s, &logos[l].1, &o) else {
                        assert!(ec != EcLevel::H, "H refused v{version} at {size}");
                        continue;
                    };
                    drawn.lock().unwrap()[ec as usize] += 1;
                    let failures = common::round_scan_failures(&img, "hello");
                    if !failures.is_empty() {
                        let name = logos[l].0;
                        let line = format!("{ec:?} v{version} {size} {name}: {failures:?}");
                        failed.lock().unwrap().push(line);
                    }
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "{failed:#?}");
    let drawn = drawn.into_inner().unwrap();
    assert!(drawn.iter().all(|&n| n > 10), "too few accepted: {drawn:?}");
}

// The SVG has the same shapes, and the logo once, sharp whatever the module size.
#[test]
fn logo_svg_matches_the_raster_and_scans() {
    let pic = &common::pictures::fixture_pictures()[1].1;
    let code = encode(Some(7));
    for px in [8, 16] {
        let (mut s, mut o) = (Style::default(), LogoOptions::default());
        s.module_px = px;
        o.corners = PictureCorners::Rounded;
        let drawn = svg_logo(&code, &s, pic, &o).unwrap();
        assert_eq!(drawn.matches("data:image/png;base64,").count(), 1);
        let vector = common::rasterize_svg(&drawn);
        assert_eq!(common::scan_failures(&vector, "hello"), [""; 0]);
        let raster = Renderer::cpu().render_logo(&code, &s, pic, &o).unwrap();
        // outside the logo's 11 modules they are the same; inside, resized twice
        let logo = (4 + 17) * px..(4 + 28) * px;
        for y in 0..raster.height() {
            for x in 0..raster.width() {
                if !(logo.contains(&x) && logo.contains(&y)) {
                    assert_eq!(raster.pixel(x, y), vector.pixel(x, y), "({x},{y})");
                }
            }
        }
    }
}

// A code without a margin scans, and is the one with a margin cut down to its
// modules.
#[test]
fn codes_without_a_margin_scan() {
    let (code, pic) = (
        encode(None),
        logo(60, 60, |x, y| [x as u8 * 4, 90, y as u8 * 4, 255]),
    );
    let mut s = Style::default();
    s.quiet_zone = 0;
    let (r, a) = (Renderer::cpu(), ArtOptions::default());
    for img in [
        r.render(&code, &s).unwrap(),
        r.render_art(&code, &s, &pic, &a).unwrap(),
        r.render_logo(&code, &s, &pic, &LogoOptions::default())
            .unwrap(),
    ] {
        assert_eq!((img.width(), img.height()), (29 * 8, 29 * 8));
        common::assert_scans(&img, "hello");
    }
    let whole = r.render(&code, &Style::default()).unwrap();
    let bare = r.render(&code, &s).unwrap();
    for y in 0..bare.height() {
        for x in 0..bare.width() {
            assert_eq!(bare.pixel(x, y), whole.pixel(x + 32, y + 32));
        }
    }
    s.finder_shape = FinderShape::Rounded;
    let round = r.render(&code, &s).unwrap();
    assert_eq!(common::round_scan_failures(&round, "hello"), [""; 0]);
}
