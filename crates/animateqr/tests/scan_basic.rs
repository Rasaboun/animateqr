mod common;
use animateqr::{Code, EcLevel, EncodeOptions, Image, Renderer, Style, check};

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
