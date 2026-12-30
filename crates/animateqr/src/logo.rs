use crate::render::round_corners;
use crate::shape::{ALIGNMENT, alignment_patterns};
use crate::transform::{fit_into, fitted};
use crate::{
    Code, EcLevel, Error, Fit, Image, LogoOptions, ModuleRole, PictureCorners, Result, Style,
};
use std::ops::Range;

/// Most of a code's data modules a logo may cover, in percent: under two thirds
/// of the least that made a code fail the scan tests, which leaves the rest of
/// error correction for real damage (docs/tuning.md).
fn most_covered(level: EcLevel) -> usize {
    match level {
        EcLevel::L => 4,
        EcLevel::M => 7,
        EcLevel::Q => 8,
        EcLevel::H => 16,
    }
}

/// Where a logo goes in a code, in modules.
pub(crate) struct Place {
    /// The square the logo is fitted into, centred: its first module and its side.
    at: usize,
    side: usize,
    /// The columns and rows left empty for it: a module more than it covers.
    columns: Range<usize>,
    rows: Range<usize>,
}

impl Place {
    pub(crate) fn new(code: &Code, logo: &Image, options: &LogoOptions) -> Result<Place> {
        options.validate()?;
        let n = code.size();
        // an odd number of modules, like the code's, so that both share a centre
        let wanted = n as f64 * options.size as f64 + 1e-6;
        let side = (((wanted as usize).max(1) - 1) / 2) * 2 + 1;
        let at = (n - side) / 2;
        // Fitted as if modules were 32 pixels, so that the same modules are left
        // empty whatever their size.
        let (left, top, ..) = fitted(
            (logo.width(), logo.height()),
            side as u32 * 32,
            Fit::Contain,
        );
        let empty = |inset: u32| {
            let from = at + (inset / 32) as usize - 1;
            from..n - from
        };
        let place = Place {
            at,
            side,
            columns: empty(left),
            rows: empty(top),
        };
        let patterns = alignment_patterns(code);
        let aligned = |x: usize, y: usize| {
            let within = |v: usize, from: usize| (from..from + ALIGNMENT).contains(&v);
            patterns.iter().any(|&(l, t)| within(x, l) && within(y, t))
        };
        let too_large =
            Error::InvalidOption("logo is too large for this version and error-correction level");
        let (mut data, mut covered) = (0, 0);
        for y in 0..n {
            for x in 0..n {
                let is_data = code.role(x, y) == ModuleRole::Data;
                data += is_data as usize;
                if !place.clears(x, y) {
                    continue;
                }
                if !is_data && !aligned(x, y) {
                    return Err(too_large); // finder, timing or format modules
                }
                covered += is_data as usize;
            }
        }
        if covered * 100 > data * most_covered(code.ec_level()) {
            return Err(too_large);
        }
        Ok(place)
    }

    /// Whether module (`x`, `y`) is left empty for the logo.
    pub(crate) fn clears(&self, x: usize, y: usize) -> bool {
        self.columns.contains(&x) && self.rows.contains(&y)
    }
}

/// The logo fitted into its square, at `px` pixels per module, cut down to the
/// modules left empty for it, with the first column and row of those.
pub(crate) fn prepare_logo(
    place: &Place,
    logo: &Image,
    px: u32,
    style: &Style,
    options: &LogoOptions,
) -> (Image, usize, usize) {
    let mut spare = Vec::new();
    let side = place.side as u32 * px;
    let mut layer = fit_into(
        logo,
        side,
        Fit::Contain,
        style.light,
        &mut spare,
        Vec::new(),
    );
    if options.corners == PictureCorners::Rounded {
        let at = fitted((logo.width(), logo.height()), side, Fit::Contain);
        // about the corners of an app icon
        let radius = at.2.min(at.3) / 5;
        round_corners(&mut layer, at, radius, style.light, false);
    }
    // a wide or tall logo leaves modules of the code inside its square
    let within = |r: &Range<usize>| r.start.max(place.at)..r.end.min(place.at + place.side);
    let (columns, rows) = (within(&place.columns), within(&place.rows));
    let (w, h) = (columns.len() as u32 * px, rows.len() as u32 * px);
    let (left, top) = (
        (columns.start - place.at) as u32 * px,
        (rows.start - place.at) as u32 * px,
    );
    let mut shown = Image::new(w, h, style.light);
    for y in 0..h {
        for x in 0..w {
            shown.set_pixel(x, y, layer.pixel(left + x, top + y));
        }
    }
    (shown, columns.start, rows.start)
}
