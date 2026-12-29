//! Helpers shared by the integration tests.
#![allow(dead_code)]

pub mod pictures;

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

/// Which (decoder, variant) pairs fail to read `text`: the original image
/// and three degraded copies (half size, JPEG quality 70, slight blur).
pub fn scan_failures(image: &animateqr::Image, text: &str) -> Vec<String> {
    failures(image, text, ("rqrr", decode_rqrr))
}

/// The same for a code with round finder patterns. rqrr alone cannot find them,
/// so it reads through `check()`, which squares their corners; rxing reads the
/// image as it is.
pub fn round_scan_failures(image: &animateqr::Image, text: &str) -> Vec<String> {
    failures(
        image,
        text,
        ("check()", |img| {
            let (w, h) = img.dimensions();
            let copy = animateqr::Image::from_rgba(w, h, img.as_raw().clone()).unwrap();
            // no text matches this, so the decoded one is reported
            animateqr::check(&copy, "").decoded_text
        }),
    )
}

type Decoder = (&'static str, fn(&RgbaImage) -> Option<String>);

fn failures(image: &animateqr::Image, text: &str, first: Decoder) -> Vec<String> {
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
    let mut failures = Vec::new();
    for (name, img) in &variants {
        for (decoder, decode) in [first, ("rxing", decode_rxing)] {
            let decoded = decode(img);
            if decoded.as_deref() != Some(text) {
                failures.push(format!(
                    "{decoder} failed on {name} ({}x{})",
                    img.width(),
                    img.height()
                ));
            }
        }
    }
    failures
}

/// Panics unless both decoders read `text` from the image and from three
/// degraded copies (half size, JPEG quality 70, slight blur).
pub fn assert_scans(image: &animateqr::Image, text: &str) {
    let failures = scan_failures(image, text);
    assert!(failures.is_empty(), "{}", failures.join("; "));
}

/// A PNG that declares `w`×`h` pixels but carries no pixel data.
pub fn png_header_only(w: u32, h: u32) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut crc = crc32fast::Hasher::new();
        crc.update(kind);
        crc.update(data);
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        out.extend_from_slice(&crc.finalize().to_be_bytes());
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// Compares the SHA-256 of `bytes` with `tests/golden/{name}.sha256`.
/// Set `ANIMATEQR_BLESS=1` to write the file instead.
pub fn assert_golden(name: &str, bytes: &[u8]) {
    use sha2::{Digest, Sha256};
    let hex = format!("{:x}", Sha256::digest(bytes));
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let path = dir.join(format!("{name}.sha256"));
    if std::env::var_os("ANIMATEQR_BLESS").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, format!("{hex}\n")).unwrap();
        return;
    }
    // Mutation runs set this to see which bugs only a hash would catch.
    if std::env::var_os("ANIMATEQR_SKIP_GOLDEN").is_some() {
        return;
    }
    let want = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing {path:?}; run with ANIMATEQR_BLESS=1"));
    assert_eq!(hex, want.trim(), "output bytes changed for golden '{name}'");
}

/// Renders an SVG at its declared width and height.
pub fn rasterize_svg(svg: &str) -> animateqr::Image {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).unwrap();
    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height()).unwrap();
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    let px = pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    animateqr::Image::from_rgba(size.width(), size.height(), px).unwrap()
}
