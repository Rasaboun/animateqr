//! Negative controls for the scan harness every other test trusts: it must
//! accept a good code and reject everything that does not read as the text.
mod common;
use animateqr::{Code, EcLevel, EncodeOptions, Image, Renderer, Style};

const ALL_PAIRS: usize = 8; // 2 decoders x 4 variants

fn hello() -> Image {
    let mut o = EncodeOptions::default();
    o.ec_level = EcLevel::M;
    let code = Code::encode("hello", &o).unwrap();
    assert_eq!(code.size(), 21); // version 1: the module layout below relies on it
    Renderer::cpu().render(&code, &Style::default()).unwrap()
}

#[test]
fn harness_accepts_a_good_code() {
    assert_eq!(
        common::scan_failures(&hello(), "hello"),
        Vec::<String>::new()
    );
}

#[test]
fn harness_rejects_the_wrong_text() {
    assert_eq!(common::scan_failures(&hello(), "goodbye").len(), ALL_PAIRS);
    assert_eq!(common::scan_failures(&hello(), "hell").len(), ALL_PAIRS);
}

#[test]
fn harness_rejects_a_blank_image() {
    let blank = Image::new(232, 232, [255, 255, 255, 255]);
    assert_eq!(common::scan_failures(&blank, "hello").len(), ALL_PAIRS);
}

#[test]
fn harness_rejects_a_code_damaged_past_its_error_correction() {
    // Whiten modules 9..=20 on both axes: the bottom-right data area, clear
    // of finders, timing and format bits. That flips far more codewords than
    // version 1-M's 10 error-correction codewords can repair.
    let img = hello();
    let (px, qz) = (8usize, 4usize);
    let w = img.width() as usize;
    let mut pixels = img.into_pixels();
    for y in (qz + 9) * px..(qz + 21) * px {
        for x in (qz + 9) * px..(qz + 21) * px {
            pixels[(y * w + x) * 4..(y * w + x) * 4 + 3].fill(255);
        }
    }
    let damaged = Image::from_rgba(w as u32, w as u32, pixels).unwrap();
    assert_eq!(common::scan_failures(&damaged, "hello").len(), ALL_PAIRS);
}
