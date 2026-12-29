use crate::finders::squared;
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
    /// The check failed on a code that decodes but whose colours are too
    /// close in brightness to count (see [`check`]).
    pub low_contrast: bool,
}

/// Result of checking a GIF, stopping at the first unreadable frame.
#[cfg(feature = "gif")]
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GifScanReport {
    /// First failed check, or the last successful one if every frame passed.
    pub scan: ScanReport,
    /// Total frames on success, otherwise the one-based index of the first failure.
    pub checked_frames: u32,
    /// The failing frame read at full size but lost detail when reduced.
    pub failed_at_half_size: bool,
}

/// Check a preview at full and half resolution. The flag is true only
/// when the full-size image passed and the half-size copy failed.
pub fn check_preview(frame: &Image, text: &str) -> (ScanReport, bool) {
    check_sizes(frame, text, &mut Vec::new(), &mut Vec::new())
}

fn check_sizes(
    frame: &Image,
    text: &str,
    spare: &mut Vec<u8>,
    buffer: &mut Vec<u8>,
) -> (ScanReport, bool) {
    let full = check(frame, text);
    if !full.passed {
        return (full, false);
    }
    let small = crate::transform::resize_into(
        frame,
        frame.width().div_ceil(2),
        frame.height().div_ceil(2),
        spare,
        std::mem::take(buffer),
    );
    let scan = check(&small, text);
    *buffer = small.into_pixels();
    let failed = !scan.passed;
    (scan, failed)
}

/// Check each displayed frame of a finished GIF at full and half resolution.
/// The smaller copy catches fragile dots without simulating a specific camera.
#[cfg(feature = "gif")]
pub fn check_gif(bytes: &[u8], expected_text: &str) -> crate::Result<GifScanReport> {
    let mut frames = crate::GifFrames::new(bytes, &crate::Limits::for_check())?;
    let (mut spare, mut buffer) = (Vec::new(), Vec::new());
    let mut last = None;
    let mut checked_frames = 0;
    while let Some((frame, _)) = frames.next_canvas()? {
        checked_frames += 1;
        let (scan, failed_at_half_size) =
            check_sizes(frame, expected_text, &mut spare, &mut buffer);
        let passed = scan.passed;
        last = Some(GifScanReport {
            scan,
            checked_frames,
            failed_at_half_size,
        });
        if !passed {
            break;
        }
    }
    last.ok_or_else(|| crate::Error::UnreadableImage("GIF has no frames".into()))
}

/// The light colour must be at least 2.5 times as bright as the dark one
/// (`light * 2 >= dark * 5`). ZXing-based readers (many Android scanner apps,
/// zxing-js) give a flat patch a threshold of half its darkest value, so on a
/// clean image the inside of a dark module reads as light unless the light
/// colour is about twice as bright; 2.5 leaves room for blur and JPEG.
const MIN_RATIO_TIMES_2: u32 = 5;

/// Decodes `image` with a reference QR decoder and reports whether it reads
/// back as `expected_text`. Strong evidence a code scans, not a promise
/// about every phone camera.
///
/// A code counts as unreadable, and sets `low_contrast`, when its darkest and
/// lightest 2% of pixels differ in brightness by less than 20% (software
/// reads such faint codes, phone cameras often don't), or when its light
/// pixels are less than 2.5 times as bright as its dark ones (ZXing-based
/// readers miss those).
///
/// The decoder finds a code by the square corners of its finder patterns, so an
/// upright code with round ones ([`Style::finder_shape`](crate::Style)) is read
/// from a copy where they are square.
///
/// See-through pixels are read over white. When that fails on an image with
/// see-through pixels, it is read again as a light code for dark backgrounds:
/// over black, with brightness flipped, so the same rules judge its bright
/// modules as the dark ones.
pub fn check(image: &Image, expected_text: &str) -> ScanReport {
    if image.width() == 0 || image.height() == 0 {
        // nothing to decode (and rqrr panics on an empty side)
        return ScanReport {
            passed: false,
            decoded_text: None,
            low_contrast: false,
        };
    }
    let w = image.width() as usize;
    let on_white = scan(&brightness(image, 255, false), w, expected_text);
    let see_through = image.pixels().as_chunks::<4>().0.iter().any(|p| p[3] < 255);
    if on_white.passed || !see_through {
        return on_white;
    }
    let light_code = scan(&brightness(image, 0, true), w, expected_text);
    // keep what the read over white found, unless it found nothing at all
    let found = on_white.decoded_text.is_some() || on_white.low_contrast;
    if light_code.passed || !found {
        light_code
    } else {
        on_white
    }
}

/// Brightness of each pixel of `image` laid over the grey `backdrop`,
/// flipped (255 − v) when `flip` is set.
fn brightness(image: &Image, backdrop: u8, flip: bool) -> Vec<u8> {
    let g = backdrop as u32;
    image
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let a = p[3] as u32;
            let c = |v: u8| ((v as u32 * a + g * (255 - a) + 127) / 255) as u8;
            let v = luma([c(p[0]), c(p[1]), c(p[2]), 255]);
            if flip { 255 - v } else { v }
        })
        .collect()
}

/// Decodes the brightness image `grey`, `w` pixels wide.
fn scan(grey: &[u8], w: usize, expected_text: &str) -> ScanReport {
    let (mut decoded_text, mut low_contrast) = (None, false);
    // rqrr's adaptive threshold misses some codes with soft edges, so retry
    // on a copy split at mid-grey.
    let split: Vec<u8> = grey
        .iter()
        .map(|&v| if v < 128 { 0 } else { 255 })
        .collect();
    let read = [grey, &split].map(|buf| decode_all(buf, grey, w));
    // then with the corners of round finder patterns squared; the colours of a
    // dim code may both be below mid-grey, so also halfway between its own
    let whole = [(0, 0), (w, grey.len() / w)].map(|(x, y)| rqrr::Point {
        x: x as i32,
        y: y as i32,
    });
    let halfway = || {
        let (dark, light) = levels(grey, w, &[whole[0], whole[1], whole[0], whole[1]]);
        dark.midpoint(light)
    };
    let again = std::iter::once_with(|| squared(grey, w, [128, halfway()]))
        .flatten()
        .map(|copy| decode_all(&copy, grey, w));
    for (texts, low) in read.into_iter().chain(again) {
        low_contrast |= low;
        for text in texts {
            if text == expected_text {
                return ScanReport {
                    passed: true,
                    decoded_text: Some(text),
                    low_contrast: false,
                };
            }
            decoded_text.get_or_insert(text);
        }
    }
    ScanReport {
        passed: false,
        decoded_text,
        low_contrast,
    }
}

/// Texts of the codes rqrr finds in `buf`, and whether a code that decodes
/// was skipped because its colours in the original `grey` image are too close.
fn decode_all(buf: &[u8], grey: &[u8], w: usize) -> (Vec<String>, bool) {
    let h = grey.len() / w;
    let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| buf[y * w + x]);
    let (mut texts, mut low_contrast) = (Vec::new(), false);
    for grid in prepared.detect_grids() {
        let decoded = grid.decode().ok().map(|(_, text)| text);
        let (dark, light) = levels(grey, w, &grid.bounds);
        let distinct = light.saturating_sub(dark) >= MIN_CONTRAST
            && light as u32 * 2 >= dark as u32 * MIN_RATIO_TIMES_2;
        match decoded {
            Some(text) if distinct => texts.push(text),
            Some(_) => low_contrast = true,
            None => {}
        }
    }
    (texts, low_contrast)
}

/// Brightness of the darkest and lightest 2% of the pixels inside `bounds`,
/// so a few stray pixels cannot make a faint code look sharp.
fn levels(grey: &[u8], w: usize, bounds: &[rqrr::Point; 4]) -> (u8, u8) {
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
    (dark as u8, light as u8)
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

#[cfg(test)]
mod tests {
    use super::levels;
    use rqrr::Point;

    /// Reference for `levels`, written the slow obvious way: list every
    /// pixel of the box around `bounds` (clamped to the image), sort them,
    /// and take the values n/50 places in from each end.
    fn sorted_levels(grey: &[u8], w: usize, bounds: &[Point; 4]) -> (u8, u8) {
        let h = grey.len() / w;
        let inside = |x: i32, y: i32| {
            let xs = bounds.iter().map(|p| p.x.clamp(0, w as i32 - 1));
            let ys = bounds.iter().map(|p| p.y.clamp(0, h as i32 - 1));
            xs.clone().min() <= Some(x)
                && Some(x) <= xs.max()
                && ys.clone().min() <= Some(y)
                && Some(y) <= ys.max()
        };
        let mut px = Vec::new();
        for (i, &v) in grey.iter().enumerate() {
            if inside((i % w) as i32, (i / w) as i32) {
                px.push(v);
            }
        }
        px.sort();
        let cut = px.len() / 50;
        (px[cut], px[px.len() - 1 - cut])
    }

    #[test]
    fn two_percent_at_each_end_is_ignored() {
        // 100 pixels, so 2% is 2 pixels at each end
        let with = |stray: usize| {
            let mut grey = vec![128u8; 100];
            grey[..stray].fill(0);
            grey[100 - stray..].fill(255);
            let corners = [(0, 0), (9, 0), (9, 9), (0, 9)].map(|(x, y)| Point { x, y });
            levels(&grey, 10, &corners)
        };
        assert_eq!(
            with(2),
            (128, 128),
            "2 stray pixels at each end are ignored"
        );
        assert_eq!(with(3), (0, 255), "3 at each end are not");
    }

    #[test]
    fn levels_match_the_sorted_reference() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        for case in 0..3000 {
            let (w, h) = (1 + next(40) as usize, 1 + next(40) as usize);
            let grey: Vec<u8> = (0..w * h).map(|_| next(256) as u8).collect();
            // corners up to 8 pixels outside the image, as rqrr can report
            // for a code touching the edge
            let mut at = |n: usize| next(n as u64 + 16) as i32 - 8;
            let bounds = [(); 4].map(|_| Point { x: at(w), y: at(h) });
            assert_eq!(
                levels(&grey, w, &bounds),
                sorted_levels(&grey, w, &bounds),
                "case {case}: {w}x{h} {bounds:?}"
            );
        }
    }
}
