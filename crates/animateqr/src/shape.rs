use crate::{ArtOptions, Code, ColorMode, ModuleShape, Style};

/// Modules per side of a finder pattern.
pub(crate) const FINDER: usize = 7;

/// Rows each pixel is cut into to measure how much of it a circle covers:
/// enough that no weight is off by more than about 1 in 255.
const ROWS: u32 = 128;

/// How much of each pixel a square with round corners covers, 0.0 to 1.0, row
/// by row. The shape is `across` pixels wide with corners of radius `corner`,
/// centred in a square of `side` pixels; a corner of half its width makes it a
/// circle. With `crisp`, whole pixels only: those whose centre is inside.
///
/// Only `sqrt` and basic arithmetic, which IEEE 754 rounds the same way
/// everywhere: `sin` or `acos` could change the bytes from one platform to
/// another.
fn shares(side: u32, across: f64, corner: f64, crisp: bool) -> Vec<f64> {
    let centre = side as f64 / 2.0;
    // from the centre to where the corners start
    let straight = across / 2.0 - corner;
    // half the shape's width at height y, 0 above and below it
    let half_chord = |y: f64| {
        let into_corner = ((y - centre).abs() - straight).max(0.0);
        if into_corner > corner {
            return 0.0;
        }
        straight + (corner * corner - into_corner * into_corner).sqrt()
    };
    let mut shares = Vec::with_capacity((side * side) as usize);
    for y in (0..side).map(f64::from) {
        if crisp {
            let h = half_chord(y + 0.5);
            shares.extend((0..side).map(|x| {
                let inside = (x as f64 + 0.5 - centre).abs() < h;
                if inside { 1.0 } else { 0.0 }
            }));
            continue;
        }
        // the share covered, summed over thin rows of the pixel
        let chords: Vec<f64> = (0..ROWS)
            .map(|k| half_chord(y + (k as f64 + 0.5) / ROWS as f64))
            .collect();
        let narrowest = chords.iter().copied().fold(f64::INFINITY, f64::min);
        let widest = chords.iter().copied().fold(0.0, f64::max);
        shares.extend((0..side).map(f64::from).map(|x| {
            // most pixels of a large circle are wholly inside or outside
            if x >= centre - narrowest && x + 1.0 <= centre + narrowest {
                return 1.0;
            }
            if x >= centre + widest || x + 1.0 <= centre - widest {
                return 0.0;
            }
            let covered: f64 = chords
                .iter()
                .map(|h| ((x + 1.0).min(centre + h) - x.max(centre - h)).max(0.0))
                .sum();
            covered / ROWS as f64
        }));
    }
    shares
}

fn weights(shares: impl Iterator<Item = f64>) -> Vec<u8> {
    shares.map(|s| (s * 255.0).round() as u8).collect()
}

/// Weight, out of 255, of a circle in each pixel of the square it is centred in.
pub(crate) fn circle_weights(side: u32, diameter: f64, crisp: bool) -> Vec<u8> {
    weights(shares(side, diameter, diameter / 2.0, crisp).into_iter())
}

/// Where module (`x`, `y`) lies in the finder pattern it belongs to, if any.
pub(crate) fn in_finder(size: usize, x: usize, y: usize) -> Option<(usize, usize)> {
    let far = size - FINDER;
    let along = |v: usize| match v {
        v if v < FINDER => Some((v, false)),
        v if v >= far => Some((v - far, true)),
        _ => None,
    };
    match (along(x)?, along(y)?) {
        ((_, true), (_, true)) => None, // no finder pattern in the last corner
        ((fx, _), (fy, _)) => Some((fx, fy)),
    }
}

/// A round finder pattern, outside in: each part's modules across and the
/// radius of its corners, dark, light and dark. Rounder frames make `rxing` miss
/// codes (docs/tuning.md).
pub(crate) const ROUND_FINDER: [(u32, f64); 3] = [(7, 2.0), (5, 1.0), (3, 1.5)];

/// The weights of the dark colour in modules that are not plain squares.
pub(crate) struct Rounded {
    px: usize,
    /// One dark module of a plain code: a circle as wide as the module.
    module: Option<Vec<u8>>,
    /// A whole finder pattern, drawn as one shape.
    finder: Option<Vec<u8>>,
}

impl Rounded {
    /// For a plain code, or an art code with these options. An art code draws
    /// its round modules as dots, and its timing and alignment patterns stay
    /// square: round ones fail the scan tests.
    pub(crate) fn new(style: &Style, art: Option<&ArtOptions>) -> Rounded {
        let px = style.module_px;
        let round = |s: ModuleShape| s == ModuleShape::Round;
        // a two-colour art code has no mixed pixels
        let crisp = art.is_some_and(|a| a.color == ColorMode::Mono);
        Rounded {
            px: px as usize,
            module: (art.is_none() && round(style.module_shape))
                .then(|| circle_weights(px, px as f64, crisp)),
            finder: round(style.finder_shape).then(|| {
                let [frame, hole, eye] = ROUND_FINDER.map(|(across, corner)| {
                    let (across, corner) = ((across * px) as f64, corner * px as f64);
                    shares(FINDER as u32 * px, across, corner, crisp)
                });
                weights((0..frame.len()).map(|i| frame[i] - hole[i] + eye[i]))
            }),
        }
    }

    /// Weights of the dark colour, over the light one, along pixel row `sy` of
    /// module (`x`, `y`); `None` when the module is a plain square.
    pub(crate) fn row(&self, code: &Code, x: usize, y: usize, sy: usize) -> Option<&[u8]> {
        let px = self.px;
        let (mask, start) = match in_finder(code.size(), x, y) {
            Some((fx, fy)) => (&self.finder, ((fy * px + sy) * FINDER + fx) * px),
            None if code.is_dark(x, y) => (&self.module, sy * px),
            None => return None,
        };
        mask.as_ref().map(|m| &m[start..start + px])
    }
}
