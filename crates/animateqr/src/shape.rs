use crate::{ArtOptions, Code, ColorMode, FinderShape, ModuleShape, Style};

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

/// A pattern with round corners, outside in: each part's modules across and the
/// radius of its corners, dark, light and dark.
pub(crate) type Parts = [(u32, f64); 3];

/// The parts of a finder pattern, unless it is square. Rounder frames make
/// `rxing` miss codes (docs/tuning.md).
pub(crate) fn finder_parts(shape: FinderShape) -> Option<Parts> {
    match shape {
        FinderShape::Square => None,
        FinderShape::Round => Some([(7, 2.0), (5, 1.0), (3, 1.5)]),
        FinderShape::Rounded => Some([(7, 2.0), (5, 1.0), (3, 1.0)]),
    }
}

/// Modules per side of an alignment pattern.
pub(crate) const ALIGNMENT: usize = 5;

/// The parts of an art code's alignment patterns when its finder patterns are
/// [`FinderShape::Rounded`]; they are square with the others.
pub(crate) fn alignment_parts(shape: FinderShape) -> Option<Parts> {
    (shape == FinderShape::Rounded).then_some([(5, 1.5), (3, 1.0), (1, 0.5)])
}

/// The top left modules of the code's alignment patterns.
pub(crate) fn alignment_patterns(code: &Code) -> Vec<(usize, usize)> {
    let v = code.version() as usize;
    if v == 1 {
        return Vec::new();
    }
    // the rows and columns of their centres (ISO/IEC 18004, annex E): the first
    // is 6, the others are evenly spaced back from the last
    let count = v / 7 + 2;
    let step = match v {
        32 => 26,
        _ => (v * 4 + count * 2 + 1) / (count * 2 - 2) * 2,
    };
    let last = code.size() - 7;
    let centre = |i: usize| {
        if i == 0 {
            6
        } else {
            last - (count - 1 - i) * step
        }
    };
    let all = (0..count).flat_map(|i| (0..count).map(move |j| (i, j)));
    // none where a finder pattern is
    all.filter(|&at| ![(0, 0), (0, count - 1), (count - 1, 0)].contains(&at))
        .map(|(i, j)| (centre(j) - 2, centre(i) - 2))
        .collect()
}

/// The weights of the QR colours in modules that are not plain squares.
pub(crate) struct Rounded {
    px: usize,
    /// One dark module of a plain code: a circle as wide as the module.
    module: Option<Vec<u8>>,
    /// A whole finder pattern, drawn as one shape.
    finder: Option<Vec<u8>>,
    alignment: Option<Alignment>,
}

/// An art code's alignment patterns when they are not square. The picture shows
/// around them, so the light colour has weights of its own.
struct Alignment {
    patterns: Vec<(usize, usize)>,
    light: Vec<u8>,
    dark: Vec<u8>,
}

impl Rounded {
    /// For a plain code, or an art code with these options. An art code draws
    /// its round modules as dots, and its timing patterns stay square: round
    /// ones fail the scan tests.
    pub(crate) fn new(code: &Code, style: &Style, art: Option<&ArtOptions>) -> Rounded {
        let px = style.module_px;
        // a two-colour art code has no mixed pixels
        let crisp = art.is_some_and(|a| a.color == ColorMode::Mono);
        let covers = |modules: usize, parts: Parts| {
            parts.map(|(across, corner)| {
                let (across, corner) = ((across * px) as f64, corner * px as f64);
                shares(modules as u32 * px, across, corner, crisp)
            })
        };
        let alignment = art.and_then(|_| alignment_parts(style.finder_shape));
        Rounded {
            px: px as usize,
            module: (art.is_none() && style.module_shape == ModuleShape::Round)
                .then(|| circle_weights(px, px as f64, crisp)),
            finder: finder_parts(style.finder_shape).map(|parts| {
                let [frame, hole, eye] = covers(FINDER, parts);
                weights((0..frame.len()).map(|i| frame[i] - hole[i] + eye[i]))
            }),
            alignment: alignment.map(|parts| {
                let [frame, hole, eye] = covers(ALIGNMENT, parts);
                let dark = |i: usize| frame[i] - hole[i] + eye[i];
                // The dark colour goes on top and covers its share of the light
                // one too, so the light one's share is of what it leaves.
                let light = |i: usize| match 1.0 - dark(i) {
                    left if left > 0.0 => ((hole[i] - eye[i]) / left).clamp(0.0, 1.0),
                    _ => 0.0,
                };
                Alignment {
                    patterns: alignment_patterns(code),
                    light: weights((0..frame.len()).map(light)),
                    dark: weights((0..frame.len()).map(dark)),
                }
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

    /// Weights of the light colour over the picture, then of the dark one over
    /// both, along pixel row `sy` of module (`x`, `y`); `None` outside the
    /// alignment patterns and when they are square.
    pub(crate) fn alignment_row(&self, x: usize, y: usize, sy: usize) -> Option<(&[u8], &[u8])> {
        let (a, px) = (self.alignment.as_ref()?, self.px);
        let within = |v: usize, from: usize| (from..from + ALIGNMENT).contains(&v);
        let mut patterns = a.patterns.iter();
        let &(left, top) = patterns.find(|&&(l, t)| within(x, l) && within(y, t))?;
        let start = (((y - top) * px + sy) * ALIGNMENT + x - left) * px;
        Some((&a.light[start..start + px], &a.dark[start..start + px]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EncodeOptions, ModuleRole};

    // The encoder's own grid is the oracle: every place is a dark ring around a
    // light one around a dark module, all function modules, and with the finder,
    // timing, format and version areas they account for every function module.
    #[test]
    fn alignment_patterns_are_where_the_encoder_draws_them() {
        for version in 1..=40 {
            let e = EncodeOptions {
                version: Some(version),
                ..Default::default()
            };
            let code = Code::encode("hello", &e).unwrap();
            let (n, patterns) = (code.size(), alignment_patterns(&code));
            let inside = |x: usize, y: usize| {
                let within = |v: usize, from: usize| (from..from + ALIGNMENT).contains(&v);
                patterns
                    .iter()
                    .find(|&&(l, t)| within(x, l) && within(y, t))
            };
            for y in 0..n {
                for x in 0..n {
                    let function = code.role(x, y) == ModuleRole::Function;
                    if let Some(&(l, t)) = inside(x, y) {
                        let ring = (x - l).abs_diff(2).max((y - t).abs_diff(2));
                        assert!(function && code.is_dark(x, y) == (ring != 1), "v{version}");
                        continue;
                    }
                    let corner = |a: usize, b: usize| a < 9 && !(9..n - 8).contains(&b);
                    let information = |a: usize, b: usize| version >= 7 && a < 6 && b >= n - 11;
                    let other = x == 6 || y == 6 || corner(x, y) || corner(y, x);
                    let other = other || information(x, y) || information(y, x);
                    assert_eq!(function, other, "v{version} ({x},{y})");
                }
            }
        }
    }
}
