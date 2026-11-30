//! Helpers shared by the integration tests.
#![allow(dead_code)]

use image::{DynamicImage, RgbaImage, imageops};

/// Grey level of each pixel, alpha composited over white.
pub fn luma(img: &RgbaImage) -> Vec<u8> {
    img.pixels()
        .map(|p| {
            let a = p[3] as u32;
            let c = |v: u8| (v as u32 * a + 255 * (255 - a) + 127) / 255;
            ((77 * c(p[0]) + 150 * c(p[1]) + 29 * c(p[2]) + 128) >> 8) as u8
        })
        .collect()
}

fn to_rgba(img: &animateqr::Image) -> RgbaImage {
    RgbaImage::from_raw(img.width(), img.height(), img.pixels().to_vec()).unwrap()
}

// Like animateqr::check: rqrr on the grey image, then on a copy split at
// mid-grey, because rqrr's adaptive threshold misses some soft edges.
fn decode_rqrr(img: &RgbaImage) -> Option<String> {
    let grey = luma(img);
    let split: Vec<u8> = grey
        .iter()
        .map(|&v| if v < 128 { 0 } else { 255 })
        .collect();
    let w = img.width() as usize;
    [grey, split].iter().find_map(|l| {
        let mut prepared =
            rqrr::PreparedImage::prepare_from_greyscale(w, img.height() as usize, |x, y| {
                l[y * w + x]
            });
        prepared
            .detect_grids()
            .iter()
            .find_map(|g| g.decode().ok().map(|(_, text)| text))
    })
}

fn decode_rxing(img: &RgbaImage) -> Option<String> {
    rxing::helpers::detect_in_luma(
        luma(img),
        img.width(),
        img.height(),
        Some(rxing::BarcodeFormat::QR_CODE),
    )
    .ok()
    .map(|r| r.getText().to_string())
}

fn jpeg70(img: &RgbaImage) -> RgbaImage {
    let rgb = DynamicImage::ImageRgba8(img.clone()).to_rgb8();
    let mut buf = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 70)
        .encode_image(&rgb)
        .unwrap();
    image::load_from_memory(&buf).unwrap().to_rgba8()
}

/// Panics unless both decoders read `text` from the image and from three
/// degraded copies (half size, JPEG quality 70, slight blur).
pub fn assert_scans(image: &animateqr::Image, text: &str) {
    let original = to_rgba(image);
    let variants = [
        ("original", original.clone()),
        (
            "half size",
            imageops::resize(
                &original,
                original.width() / 2,
                original.height() / 2,
                imageops::FilterType::Triangle,
            ),
        ),
        ("jpeg 70", jpeg70(&original)),
        ("blur 0.8", imageops::blur(&original, 0.8)),
    ];
    for (name, img) in &variants {
        for (decoder, decoded) in [("rqrr", decode_rqrr(img)), ("rxing", decode_rxing(img))] {
            assert_eq!(
                decoded.as_deref(),
                Some(text),
                "{decoder} failed on {name} ({}x{})",
                img.width(),
                img.height()
            );
        }
    }
}
