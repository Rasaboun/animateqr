//! The layout of every code and every rendered image, checked against the
//! geometry of ISO/IEC 18004:2015: size, function patterns, the role of each
//! module, quiet zone and the pixels of each module.
mod common;
use animateqr::{Code, EcLevel, EncodeOptions, Image, ModuleRole, Renderer, Rgba, Style, svg};

// ISO/IEC 18004:2015 Table 1, "Number of data modules" / 8 = total codewords,
// per version 1..=40 (checked against rxing's table below).
const TOTAL_CODEWORDS: [usize; 40] = [
    26, 44, 70, 100, 134, 172, 196, 242, 292, 346, 404, 466, 532, 581, 655, 733, 815, 901, 991,
    1085, 1156, 1258, 1364, 1474, 1588, 1706, 1828, 1921, 2051, 2185, 2323, 2465, 2611, 2761, 2876,
    3034, 3196, 3362, 3532, 3706,
];

// ISO/IEC 18004:2015 Table 1, "Remainder bits": modules left over after the
// last whole codeword.
fn remainder_bits(v: usize) -> usize {
    match v {
        2..=6 => 7,
        14..=20 | 28..=34 => 3,
        21..=27 => 4,
        _ => 0,
    }
}

// ISO/IEC 18004:2015 Annex E, Table E.1: row/column coordinates of the
// alignment pattern centres per version (checked against rxing below).
const ALIGNMENT: [&[usize]; 40] = [
    &[],
    &[6, 18],
    &[6, 22],
    &[6, 26],
    &[6, 30],
    &[6, 34],
    &[6, 22, 38],
    &[6, 24, 42],
    &[6, 26, 46],
    &[6, 28, 50],
    &[6, 30, 54],
    &[6, 32, 58],
    &[6, 34, 62],
    &[6, 26, 46, 66],
    &[6, 26, 48, 70],
    &[6, 26, 50, 74],
    &[6, 30, 54, 78],
    &[6, 30, 56, 82],
    &[6, 30, 58, 86],
    &[6, 34, 62, 90],
    &[6, 28, 50, 72, 94],
    &[6, 26, 50, 74, 98],
    &[6, 30, 54, 78, 102],
    &[6, 28, 54, 80, 106],
    &[6, 32, 58, 84, 110],
    &[6, 30, 58, 86, 114],
    &[6, 34, 62, 90, 118],
    &[6, 26, 50, 74, 98, 122],
    &[6, 30, 54, 78, 102, 126],
    &[6, 26, 52, 78, 104, 130],
    &[6, 30, 56, 82, 108, 134],
    &[6, 34, 60, 86, 112, 138],
    &[6, 30, 58, 86, 114, 142],
    &[6, 34, 62, 90, 118, 146],
    &[6, 30, 54, 78, 102, 126, 150],
    &[6, 24, 50, 76, 102, 128, 154],
    &[6, 28, 54, 80, 106, 132, 158],
    &[6, 32, 58, 84, 110, 136, 162],
    &[6, 26, 54, 82, 110, 138, 166],
    &[6, 30, 58, 86, 114, 142, 170],
];

/// The ISO tables above, asserted equal to rxing's independent copy.
fn check_tables_against_rxing() {
    use rxing::qrcode::common::Version;
    for v in 1..=40usize {
        let r = Version::getVersionForNumber(v as u32).unwrap();
        assert_eq!(
            r.getTotalCodewords() as usize,
            TOTAL_CODEWORDS[v - 1],
            "v{v}"
        );
        let centres: Vec<usize> = r
            .getAlignmentPatternCenters()
            .iter()
            .map(|&c| c as usize)
            .collect();
        assert_eq!(centres, ALIGNMENT[v - 1], "v{v}");
    }
}

fn code(v: u8) -> Code {
    let mut o = EncodeOptions::default();
    o.ec_level = EcLevel::M;
    o.version = Some(v);
    Code::encode("layout", &o).unwrap()
}

/// The layout of a version-`v` symbol, from ISO/IEC 18004:2015 6.3 and 7.9
/// (Figures 2, 25 and 26).
struct Layout {
    v: usize,
    s: usize,
    /// alignment pattern centres (x, y): every pair of Table E.1 coordinates
    /// except the three that would sit on a finder pattern (6.3.6)
    centres: Vec<(usize, usize)>,
}

impl Layout {
    fn new(v: usize) -> Layout {
        let c = ALIGNMENT[v - 1];
        let (first, last) = (c.first().copied(), c.last().copied());
        let centres = c
            .iter()
            .flat_map(|&x| c.iter().map(move |&y| (x, y)))
            .filter(|&(x, y)| {
                let at = |a, b| (Some(x), Some(y)) == (a, b);
                !(at(first, first) || at(last, first) || at(first, last))
            })
            .collect();
        Layout {
            v,
            s: 17 + 4 * v,
            centres,
        }
    }

    /// Whether module (x, y) is a function module.
    fn is_function(&self, x: usize, y: usize) -> bool {
        let s = self.s;
        // the three finder patterns with their separators: 8 x 8 corners
        let finder = (x < 8 && y < 8) || (x >= s - 8 && y < 8) || (x < 8 && y >= s - 8);
        let timing = x == 6 || y == 6;
        // format information next to the finders, including the dark module
        let format = (y == 8 && (x <= 8 || x >= s - 8)) || (x == 8 && (y <= 8 || y >= s - 8));
        // version information: two 6 x 3 blocks, versions 7 and up
        let version = self.v >= 7
            && ((y < 6 && (s - 11..s - 8).contains(&x)) || (x < 6 && (s - 11..s - 8).contains(&y)));
        let alignment = self
            .centres
            .iter()
            .any(|&(cx, cy)| x.abs_diff(cx) <= 2 && y.abs_diff(cy) <= 2);
        finder || timing || format || version || alignment
    }

    /// The colour the standard fixes for module (x, y) (`Some(true)` = dark),
    /// or `None` where it depends on the data.
    fn fixed_colour(&self, x: usize, y: usize) -> Option<bool> {
        let s = self.s;
        // finder (6.3.3): dark 7x7 ring, light 5x5 ring, dark 3x3 centre;
        // separator (6.3.4): the light strip around it
        for (ox, oy) in [(0, 0), (s - 7, 0), (0, s - 7)] {
            let d = (x as isize - ox as isize - 3)
                .abs()
                .max((y as isize - oy as isize - 3).abs());
            if d <= 4 {
                return Some(d != 2 && d != 4);
            }
        }
        // alignment (6.3.6): dark 5x5 ring, light 3x3 ring, dark centre
        for &(cx, cy) in &self.centres {
            let d = x.abs_diff(cx).max(y.abs_diff(cy));
            if d <= 2 {
                return Some(d != 1);
            }
        }
        // timing (6.3.5): row and column 6, dark on even coordinates
        if (y == 6 && (8..s - 8).contains(&x)) || (x == 6 && (8..s - 8).contains(&y)) {
            return Some((x + y).is_multiple_of(2));
        }
        // the dark module (7.9.1) at column 8, row 4v + 9
        if (x, y) == (8, 4 * self.v + 9) {
            return Some(true);
        }
        None
    }
}

// For every version 1-40 the code is 17 + 4 x version modules across, and
// each module is marked "function" or "data" exactly as the standard lays the
// symbol out; the data modules number total codewords x 8 + remainder bits.
#[test]
fn module_roles_match_the_standard_layout_for_every_version() {
    check_tables_against_rxing();
    for v in 1..=40u8 {
        let c = code(v);
        let vu = v as usize;
        let layout = Layout::new(vu);
        assert_eq!((c.version(), c.size()), (v, 17 + 4 * vu));
        let mut data = 0;
        for y in 0..c.size() {
            for x in 0..c.size() {
                let want = if layout.is_function(x, y) {
                    ModuleRole::Function
                } else {
                    ModuleRole::Data
                };
                assert_eq!(c.role(x, y), want, "v{v} module ({x},{y})");
                data += (want == ModuleRole::Data) as usize;
            }
        }
        assert_eq!(
            data,
            TOTAL_CODEWORDS[vu - 1] * 8 + remainder_bits(vu),
            "v{v}"
        );
    }
}

// In every version, the finder, separator, timing and alignment patterns and
// the always-dark module have the dark/light pattern the standard draws.
#[test]
fn function_patterns_have_the_standard_colours_in_every_version() {
    for v in 1..=40u8 {
        let c = code(v);
        let layout = Layout::new(v as usize);
        for y in 0..c.size() {
            for x in 0..c.size() {
                if let Some(dark) = layout.fixed_colour(x, y) {
                    assert_eq!(c.is_dark(x, y), dark, "v{v} module ({x},{y})");
                }
            }
        }
    }
}

/// Pixels compare equal if identical, or if both are fully transparent (an
/// SVG rasteriser does not keep the colour of a transparent fill).
fn same(a: Rgba, b: Rgba) -> bool {
    a == b || (a[3] == 0 && b[3] == 0)
}

fn styles() -> Vec<(&'static str, Style)> {
    let mut custom = Style::default();
    custom.dark = [20, 40, 120, 255];
    custom.light = [250, 240, 200, 255];
    custom.module_px = 5;
    custom.quiet_zone = 7;
    let mut clear = Style::default();
    clear.dark = [90, 0, 60, 255];
    clear.light = [255, 255, 255, 0];
    clear.module_px = 4;
    clear.quiet_zone = 16;
    vec![
        ("default", Style::default()),
        ("custom", custom),
        ("transparent light", clear),
    ]
}

/// Checks one rendered image of `c` pixel by pixel.
fn check_image(img: &Image, c: &Code, style: &Style, what: &str) {
    let (px, qz, n) = (style.module_px, style.quiet_zone, c.size() as u32);
    let layout = Layout::new(c.version() as usize);
    // image side: (modules + 2 x quiet zone) x module_px (docs/design.md, Options and sizes)
    let side = (n + 2 * qz) * px;
    assert_eq!((img.width(), img.height()), (side, side), "{what}: side");
    for my in 0..n + 2 * qz {
        for mx in 0..n + 2 * qz {
            let inside = (qz..qz + n).contains(&mx) && (qz..qz + n).contains(&my);
            let (cx, cy) = (mx.wrapping_sub(qz) as usize, my.wrapping_sub(qz) as usize);
            // the quiet zone is light; a module is dark or light like the code,
            // and patterns have the colour the standard fixes
            let (want, pattern) = match inside {
                false => (style.light, None),
                true => (
                    if c.is_dark(cx, cy) {
                        style.dark
                    } else {
                        style.light
                    },
                    layout.fixed_colour(cx, cy),
                ),
            };
            if let Some(dark) = pattern {
                let fixed = if dark { style.dark } else { style.light };
                assert!(
                    same(want, fixed),
                    "{what}: pattern module ({cx},{cy}) has the wrong colour"
                );
            }
            // every pixel of the block is exactly that colour
            for y in my * px..(my + 1) * px {
                for x in mx * px..(mx + 1) * px {
                    let p = img.pixel(x, y);
                    assert!(
                        same(p, want),
                        "{what}: pixel ({x},{y}) of {} is {p:?}, want {want:?}",
                        if inside {
                            format!("module ({cx},{cy})")
                        } else {
                            "the quiet zone".into()
                        }
                    );
                }
            }
        }
    }
}

// Rendered images (raster and SVG) are (modules + 2 x quiet zone) x module_px
// wide, have a quiet zone of only the light colour, and draw every module as
// a solid block of exactly the dark or light colour, with finders,
// separators, timing, alignment patterns (Annex E positions) and the dark
// module where the standard puts them; for default, custom and transparent
// light colours.
#[test]
fn rendered_images_follow_the_standard_layout() {
    for v in [1u8, 2, 7, 14, 40] {
        let c = code(v);
        for (name, style) in styles() {
            let raster = Renderer::cpu().render(&c, &style).unwrap();
            check_image(&raster, &c, &style, &format!("raster v{v} {name}"));
            let vector = common::rasterize_svg(&svg(&c, &style).unwrap());
            check_image(&vector, &c, &style, &format!("svg v{v} {name}"));
        }
    }
}
