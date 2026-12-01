use crate::image::{Image, luma};
use crate::style::MIN_CONTRAST;

/// The result of [`check`].
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanReport {
    /// The image decoded to exactly the expected text.
    pub passed: bool,
    /// The first text a QR code in the image decoded to, if any.
    pub decoded_text: Option<String>,
}

/// Decodes `image` with a reference QR decoder and reports whether it reads
/// back as `expected_text`. Strong evidence a code scans, not a promise
/// about every phone camera.
///
/// An image whose darkest and lightest 2% of pixels differ in brightness
/// by less than 20% fails without decoding (`decoded_text` is `None`):
/// software reads such faint codes, phone cameras often don't.
pub fn check(image: &Image, expected_text: &str) -> ScanReport {
    if image.width() == 0 || image.height() == 0 {
        // nothing to decode (and rqrr panics on an empty side)
        return ScanReport {
            passed: false,
            decoded_text: None,
        };
    }
    let grey: Vec<u8> = image
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            // composite over white, then take brightness
            let a = p[3] as u32;
            let c = |v: u8| ((v as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
            luma([c(p[0]), c(p[1]), c(p[2]), 255])
        })
        .collect();
    if contrast(&grey) < MIN_CONTRAST {
        return ScanReport {
            passed: false,
            decoded_text: None,
        };
    }
    let mut decoded_text = None;
    // rqrr's adaptive threshold misses some codes with soft edges, so retry
    // on a copy split at mid-grey.
    let split: Vec<u8> = grey
        .iter()
        .map(|&v| if v < 128 { 0 } else { 255 })
        .collect();
    for buf in [&grey, &split] {
        for text in decode_all(buf, image.width() as usize, image.height() as usize) {
            if text == expected_text {
                return ScanReport {
                    passed: true,
                    decoded_text: Some(text),
                };
            }
            decoded_text.get_or_insert(text);
        }
    }
    ScanReport {
        passed: false,
        decoded_text,
    }
}

fn decode_all(grey: &[u8], w: usize, h: usize) -> Vec<String> {
    let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| grey[y * w + x]);
    prepared
        .detect_grids()
        .iter()
        .filter_map(|g| g.decode().ok().map(|(_, text)| text))
        .collect()
}

/// Brightness gap between the darkest and lightest 2% of pixels, so a few
/// stray pixels cannot make a faint code look sharp.
fn contrast(grey: &[u8]) -> u8 {
    let mut hist = [0usize; 256];
    for &v in grey {
        hist[v as usize] += 1;
    }
    let cut = grey.len() / 50;
    let dark = past_cut(&hist, cut, 0..256);
    let light = past_cut(&hist, cut, (0..256).rev());
    light.saturating_sub(dark) as u8
}

/// The first brightness, walking in `order`, that more than `cut` pixels
/// reach.
fn past_cut(hist: &[usize; 256], cut: usize, order: impl Iterator<Item = usize>) -> usize {
    let mut seen = 0;
    for v in order {
        seen += hist[v];
        if seen > cut {
            return v;
        }
    }
    0
}
