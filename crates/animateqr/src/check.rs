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
/// A code whose darkest and lightest 2% of pixels differ in brightness by
/// less than 20% counts as unreadable: software reads such faint codes,
/// phone cameras often don't.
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
    let mut decoded_text = None;
    // rqrr's adaptive threshold misses some codes with soft edges, so retry
    // on a copy split at mid-grey.
    let split: Vec<u8> = grey
        .iter()
        .map(|&v| if v < 128 { 0 } else { 255 })
        .collect();
    for buf in [&grey, &split] {
        for text in decode_all(buf, &grey, image.width() as usize) {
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

/// Texts of the codes rqrr finds in `buf`, skipping any whose area of the
/// original `grey` image is too faint for a phone camera.
fn decode_all(buf: &[u8], grey: &[u8], w: usize) -> Vec<String> {
    let h = grey.len() / w;
    let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| buf[y * w + x]);
    prepared
        .detect_grids()
        .iter()
        .filter(|g| contrast(grey, w, &g.bounds) >= MIN_CONTRAST)
        .filter_map(|g| g.decode().ok().map(|(_, text)| text))
        .collect()
}

/// Brightness gap between the darkest and lightest 2% of the pixels inside
/// `bounds`, so a few stray pixels cannot make a faint code look sharp.
fn contrast(grey: &[u8], w: usize, bounds: &[rqrr::Point; 4]) -> u8 {
    let h = grey.len() / w;
    let span = |v: fn(&rqrr::Point) -> i32, max: usize| {
        let vs = bounds
            .iter()
            .map(|p| v(p).clamp(0, max as i32 - 1) as usize);
        (vs.clone().min().unwrap_or(0), vs.max().unwrap_or(0))
    };
    let (x0, x1) = span(|p| p.x, w);
    let (y0, y1) = span(|p| p.y, h);
    let mut hist = [0usize; 256];
    for y in y0..=y1 {
        for &v in &grey[y * w + x0..=y * w + x1] {
            hist[v as usize] += 1;
        }
    }
    let cut = (x1 - x0 + 1) * (y1 - y0 + 1) / 50;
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
