mod common;
use animateqr::{
    Code, EcLevel, EncodeOptions, FinderShape, Image, ModuleShape, Renderer, Rgba, Style, check,
};

fn render(text: &str, ec: EcLevel) -> Image {
    let mut o = EncodeOptions::default();
    o.ec_level = ec;
    Renderer::cpu()
        .render(&Code::encode(text, &o).unwrap(), &Style::default())
        .unwrap()
}

#[test]
fn basic_codes_scan() {
    let long = "x".repeat(300);
    for ec in [EcLevel::L, EcLevel::M, EcLevel::Q, EcLevel::H] {
        for t in ["hello", "https://example.com/?q=1&x=é 🎉", long.as_str()] {
            common::assert_scans(&render(t, ec), t);
        }
    }
}

#[test]
fn check_passes_on_good_code() {
    let r = check(&render("hello", EcLevel::M), "hello");
    assert!(r.passed && !r.low_contrast);
    assert_eq!(r.decoded_text.as_deref(), Some("hello"));
}

#[test]
fn check_fails_on_blank_image() {
    let r = check(&Image::new(200, 200, [255; 4]), "hello");
    assert!(!r.passed);
    assert_eq!(r.decoded_text, None);
}

#[test]
fn check_reports_mismatch() {
    let r = check(&render("hello", EcLevel::M), "bye");
    assert!(!r.passed);
    assert_eq!(r.decoded_text.as_deref(), Some("hello"));
}

// rqrr's own thresholding misses some codes with slightly soft edges;
// check() must still read them.
#[test]
fn check_reads_softened_edges() {
    let text = "x".repeat(300);
    let img = render(&text, EcLevel::M);
    let soft = image::imageops::blur(
        &image::RgbaImage::from_raw(img.width(), img.height(), img.pixels().to_vec()).unwrap(),
        0.5,
    );
    let soft = Image::from_rgba(soft.width(), soft.height(), soft.into_raw()).unwrap();
    assert!(check(&soft, &text).passed);
}

#[test]
fn check_handles_empty_images() {
    for (w, h) in [(0, 0), (0, 5), (5, 0), (1, 1)] {
        let r = check(&Image::new(w, h, [255; 4]), "hello");
        assert!(!r.passed, "{w}x{h}");
        assert_eq!(r.decoded_text, None, "{w}x{h}");
    }
}

/// A black-on-white code repainted as `dark` on `light`, pixel for pixel.
fn repaint(img: &Image, dark: u8, light: u8) -> Image {
    let px = img
        .pixels()
        .iter()
        .enumerate()
        .map(|(i, &v)| match i % 4 {
            3 => 255,
            _ if v < 128 => dark,
            _ => light,
        })
        .collect();
    Image::from_rgba(img.width(), img.height(), px).unwrap()
}

/// The code with its dark modules black at opacity `alpha` and its light
/// modules fully transparent.
fn translucent(img: &Image, alpha: u8) -> Image {
    let px = img
        .pixels()
        .chunks(4)
        .flat_map(|p| {
            if p[0] < 128 {
                [0, 0, 0, alpha]
            } else {
                [9, 9, 9, 0]
            }
        })
        .collect();
    Image::from_rgba(img.width(), img.height(), px).unwrap()
}

#[test]
fn check_sees_translucent_pixels_as_they_look_on_white() {
    // On white, black at opacity a looks like grey 255 - a, and a fully
    // transparent pixel looks white whatever its colour channels say.
    // a = 40 looks like #d7d7d7: a 16% gap, too faint.
    // a = 120 looks like #878787: white is only 1.9 times as bright.
    // a = 165 looks like #5a5a5a: white is 2.8 times as bright, readable.
    let text = "https://example.com";
    let good = render(text, EcLevel::M);
    assert!(!check(&translucent(&good, 40), text).passed);
    assert!(!check(&translucent(&good, 120), text).passed);
    assert!(check(&translucent(&good, 165), text).passed);
}

#[test]
fn check_fails_faint_codes() {
    let text = "https://example.com";
    let good = render(text, EcLevel::M);
    // #7a7a7a on #868686: decodes in software, but too faint for a camera
    let r = check(&repaint(&good, 0x7a, 0x86), text);
    assert!(!r.passed && r.low_contrast, "{r:?}");
}

#[test]
fn check_contrast_threshold_is_twenty_percent() {
    let text = "https://example.com";
    let good = render(text, EcLevel::M);
    assert!(check(&repaint(&good, 30, 81), text).passed); // gap 51, 2.7 times
    let r = check(&repaint(&good, 30, 80), text); // gap 50
    assert!(!r.passed && r.low_contrast, "{r:?}");
}

// ZXing-family readers (rxing in the tests) need the light colour about twice
// as bright as the dark one; check() asks for 2.5 times, the smallest ratio
// both test readers read on every damaged copy (tests/roundtrip.rs).
#[test]
fn check_needs_light_two_and_a_half_times_as_bright_as_dark() {
    let text = "https://example.com";
    let good = render(text, EcLevel::M);
    assert!(check(&repaint(&good, 102, 255), text).passed); // 255 / 102 = 2.5
    let r = check(&repaint(&good, 103, 255), text); // 2.48
    assert!(!r.passed && r.low_contrast, "{r:?}");
    assert_eq!(r.decoded_text, None);
}

#[test]
fn stray_pixels_do_not_make_a_faint_code_pass() {
    let text = "https://example.com";
    let faint = repaint(&render(text, EcLevel::M), 0x7a, 0x86);
    let mut px = faint.pixels().to_vec();
    // paint 1% of the pixels pure black and 1% pure white
    let n = px.len() / 4;
    for i in (0..n).step_by(100) {
        px[i * 4..i * 4 + 3].fill(0);
        let j = (i + 50).min(n - 1);
        px[j * 4..j * 4 + 3].fill(255);
    }
    let noisy = Image::from_rgba(faint.width(), faint.height(), px).unwrap();
    assert!(!check(&noisy, text).passed);
}

#[test]
fn check_passes_a_small_sharp_code_in_a_large_image() {
    // A crisp code covering about 1% of a white canvas: contrast must be
    // measured on the code, not on the whole image.
    let text = "https://example.com";
    let code = render(text, EcLevel::M);
    let side = code.width() * 9;
    let mut canvas = Image::new(side, side, [255, 255, 255, 255]).into_pixels();
    let (w, x0) = (
        code.width() as usize,
        (side as usize - code.width() as usize) / 2,
    );
    for y in 0..w {
        let row = &code.pixels()[y * w * 4..(y + 1) * w * 4];
        let at = ((x0 + y) * side as usize + x0) * 4;
        canvas[at..at + w * 4].copy_from_slice(row);
    }
    let canvas = Image::from_rgba(side, side, canvas).unwrap();
    assert!(check(&canvas, text).passed);
}

/// `text` as a light code: dark modules drawn in `bright`, everything else
/// fully transparent, for laying on a dark picture.
fn light_code(text: &str, bright: u8) -> Image {
    let mut s = Style::default();
    s.dark = [bright, bright, bright, 255];
    s.light = [0, 0, 0, 0];
    Renderer::cpu()
        .render(&Code::encode(text, &EncodeOptions::default()).unwrap(), &s)
        .unwrap()
}

/// `img` laid over the opaque grey `g`.
fn over_grey(img: &Image, g: u8) -> Image {
    let px = img
        .pixels()
        .chunks(4)
        .flat_map(|p| {
            let a = p[3] as u32;
            let c = |v: u8| ((v as u32 * a + g as u32 * (255 - a) + 127) / 255) as u8;
            [c(p[0]), c(p[1]), c(p[2]), 255]
        })
        .collect();
    Image::from_rgba(img.width(), img.height(), px).unwrap()
}

/// Reads `img` with rxing set to also try the image inverted, as ZXing apps
/// that support light-on-dark codes do.
fn rxing_inverted(img: &Image) -> Option<String> {
    let grey: Vec<u8> = common::luma(
        &image::RgbaImage::from_raw(img.width(), img.height(), img.pixels().to_vec()).unwrap(),
    );
    let mut hints = rxing::DecodeHints::default()
        .with(rxing::DecodeHintValue::TryHarder(true))
        .with(rxing::DecodeHintValue::AlsoInverted(true));
    rxing::helpers::detect_in_luma_with_hints(grey, img.width(), img.height(), None, &mut hints)
        .ok()
        .map(|r| r.getText().to_string())
}

// A light code (white on clear, as printed over a dark photo) is invisible on
// white, so check() reads it over black with brightness flipped. An inverted
// reader reads the same thing; opaque white-on-black is not read as a light
// code, because check() keeps its promise to readers that only take dark on
// light (most ZXing apps).
#[test]
fn check_reads_light_codes_over_black() {
    let text = "https://example.com";
    let white = light_code(text, 255);
    let r = check(&white, text);
    assert!(r.passed && !r.low_contrast, "{r:?}");
    assert_eq!(rxing_inverted(&over_grey(&white, 0)).as_deref(), Some(text));
    assert!(!check(&over_grey(&white, 0), text).passed);
    // the SVG draws the same code
    let code = Code::encode(text, &EncodeOptions::default()).unwrap();
    let mut s = Style::default();
    s.dark = [255; 4];
    s.light = [0, 0, 0, 0];
    let svg = common::rasterize_svg(&animateqr::svg(&code, &s).unwrap());
    assert!(check(&svg, text).passed);
}

/// `img` laid over black with its brightness flipped: a light code as a
/// reader that inverts light-on-dark codes sees it.
fn flipped(img: &Image) -> Image {
    let px = over_grey(img, 0)
        .pixels()
        .chunks(4)
        .flat_map(|p| [255 - p[0], 255 - p[1], 255 - p[2], 255])
        .collect();
    Image::from_rgba(img.width(), img.height(), px).unwrap()
}

// Over black a flipped light code is judged like any other: grey 200 is 4.6
// times as bright as black once flipped (55 on 255), grey 120 only 1.9 times.
// The dim one check() passes survives the damaged copies with both readers.
#[test]
fn light_codes_need_the_same_contrast() {
    let text = "https://example.com";
    assert!(check(&light_code(text, 200), text).passed);
    common::assert_scans(&flipped(&light_code(text, 200)), text);
    let r = check(&light_code(text, 120), text);
    assert!(!r.passed && r.low_contrast, "{r:?}");
}

// A picture code with a clear light colour and white dots reads as a light
// code too when the picture is dark: its light function modules are clear.
#[test]
fn check_reads_light_picture_codes() {
    let text = "https://example.com";
    let code = Code::encode(text, &EncodeOptions::default()).unwrap();
    let mut s = Style::default();
    s.dark = [255; 4];
    s.light = [0, 0, 0, 0];
    let picture = animateqr::Picture::from_rgba(
        16,
        16,
        [60, 40, 20, 255].repeat(256),
        &animateqr::Limits::default(),
    )
    .unwrap();
    let img = Renderer::cpu()
        .render_art(&code, &s, &picture, &animateqr::ArtOptions::default())
        .unwrap();
    assert!(check(&img, text).passed);
}

// Round modules and round finder patterns scan at every module size, together
// and alone, from the smallest code to the largest.
#[test]
fn round_plain_codes_scan() {
    use animateqr::{FinderShape as Finder, ModuleShape as Module};
    let sizes = (4..=12).chain([16, 24, 32]).map(|px| (1, px));
    let versions = [2, 5, 7, 10]
        .map(|v| (v, 8))
        .into_iter()
        .chain([(20, 4), (40, 4)]);
    let cases: Vec<(u8, u32)> = sizes.chain(versions).collect();
    std::thread::scope(|t| {
        for shapes in [
            (Module::Round, Finder::Square),
            (Module::Square, Finder::Round),
            (Module::Round, Finder::Round),
            (Module::Square, Finder::Rounded),
            (Module::Round, Finder::Rounded),
        ] {
            let cases = &cases;
            t.spawn(move || {
                for &(version, px) in cases {
                    let mut e = EncodeOptions::default();
                    e.version = Some(version);
                    let mut s = Style::default();
                    (s.module_shape, s.finder_shape) = shapes;
                    s.module_px = px;
                    let code = Code::encode("hello", &e).unwrap();
                    let img = Renderer::cpu().render(&code, &s).unwrap();
                    let failures = if shapes.1 != Finder::Square {
                        common::round_scan_failures(&img, "hello")
                    } else {
                        common::scan_failures(&img, "hello")
                    };
                    assert!(
                        failures.is_empty(),
                        "{shapes:?} v{version} {px} px: {failures:?}"
                    );
                    assert!(check(&img, "hello").passed, "{shapes:?} v{version} {px} px");
                }
            });
        }
    });
}

// Round finder patterns are held to the same rules: every colour pair check()
// accepts for a square code, it accepts for a round one, dim and light codes
// included, and it still refuses the faint ones.
#[test]
fn check_judges_round_finders_like_square_ones() {
    let pairs: [(Rgba, Rgba); 7] = [
        ([0, 0, 0, 255], [255; 4]),
        ([20, 33, 61, 255], [251, 246, 234, 255]),
        ([102, 102, 102, 255], [255; 4]),
        ([10, 10, 10, 255], [90, 90, 90, 255]), // both below mid-grey
        ([0, 0, 0, 255], [255, 255, 255, 0]),
        ([255; 4], [0; 4]),              // a light code
        ([59, 130, 246, 255], [255; 4]), // under 2.5 times: refused
    ];
    for (i, (dark, light)) in pairs.into_iter().enumerate() {
        let report = |module: ModuleShape, finder: FinderShape| {
            let mut s = Style::default();
            (s.dark, s.light) = (dark, light);
            (s.module_shape, s.finder_shape) = (module, finder);
            let code = Code::encode("hello", &EncodeOptions::default()).unwrap();
            check(&Renderer::cpu().render(&code, &s).unwrap(), "hello")
        };
        let square = report(ModuleShape::Square, FinderShape::Square);
        assert_eq!(square.passed, i != 6, "{dark:?} on {light:?}");
        for finder in [FinderShape::Round, FinderShape::Rounded] {
            let round = report(ModuleShape::Round, finder);
            assert_eq!(round, square, "{finder:?}, {dark:?} on {light:?}");
        }
    }
}

// A code missing one round finder pattern, or with its data blanked, still fails.
#[test]
fn check_fails_damaged_codes_with_round_finders() {
    let mut s = Style::default();
    s.finder_shape = FinderShape::Round;
    let code = Code::encode("hello", &EncodeOptions::default()).unwrap();
    let good = Renderer::cpu().render(&code, &s).unwrap();
    assert!(check(&good, "hello").passed);
    assert!(!check(&good, "other").passed);
    let (px, far) = (8, (code.size() as u32 + 4 - 7) * 8);
    for (x0, y0, w, h) in [(far, 32, 56, 56), (13 * px, 13 * px, 12 * px, 12 * px)] {
        let mut data = good.pixels().to_vec();
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                let i = ((y * good.width() + x) * 4) as usize;
                data[i..i + 4].fill(255);
            }
        }
        let bad = Image::from_rgba(good.width(), good.height(), data).unwrap();
        assert!(!check(&bad, "hello").passed, "blanked at ({x0},{y0})");
    }
}
