use crate::image::Rgba;
use crate::logo::{Place, prepare_logo};
use crate::render::prepare_picture;
use crate::shape::{
    ALIGNMENT, FINDER, alignment_parts, alignment_patterns, finder_parts, in_finder,
};
use crate::style::MAX_MODULE_PX;
use crate::{
    ArtOptions, Code, ColorMode, FinderShape, LogoOptions, ModuleRole, ModuleShape, Picture,
    Result, Style, png,
};
use base64::Engine;
use std::fmt::Write;

/// A plain QR code as SVG: one path of dark modules on a light background,
/// and one each for round modules and round finder patterns.
/// Coordinates are in modules; `width`/`height` give the pixel size.
pub fn svg(code: &Code, style: &Style) -> Result<String> {
    style.validate()?;
    let mut out = header(code, style);
    modules(&mut out, code, style, |_, _| true);
    out.push_str("</svg>\n");
    Ok(out)
}

/// A plain QR code with `logo` in the middle as SVG: the shapes of [`svg`], and
/// the logo embedded once as a PNG.
pub fn svg_logo(
    code: &Code,
    style: &Style,
    logo: &Picture,
    options: &LogoOptions,
) -> Result<String> {
    style.validate()?;
    let place = Place::new(code, logo.as_image(), options)?;
    // sharp when enlarged, whatever the size of the modules
    let px = MAX_MODULE_PX;
    let (layer, column, row) = prepare_logo(&place, logo.as_image(), px, style, options);
    let mut out = header(code, style);
    modules(&mut out, code, style, |x, y| !place.clears(x, y));
    let qz = style.quiet_zone as usize;
    let size = (layer.width() / px, layer.height() / px);
    image(&mut out, (column + qz, row + qz), size, "", &png(&layer)?);
    out.push_str("</svg>\n");
    Ok(out)
}

/// The dark modules of a plain code where `on(x, y)`.
fn modules(out: &mut String, code: &Code, style: &Style, on: impl Fn(usize, usize) -> bool) {
    let round = |x, y| match in_finder(code.size(), x, y) {
        Some(_) => style.finder_shape != FinderShape::Square,
        None => style.module_shape == ModuleShape::Round,
    };
    let dark = |x, y| code.is_dark(x, y) && on(x, y);
    let square = |x, y| dark(x, y) && !round(x, y);
    path(
        out,
        &fill(style.dark),
        &runs(code, square, style.quiet_zone),
    );
    let attrs = fill(style.dark) + SMOOTH;
    if style.module_shape == ModuleShape::Round {
        let on = |x, y| dark(x, y) && in_finder(code.size(), x, y).is_none();
        let d = shapes(code, on, style.quiet_zone, (0.0, 0.5), &circle(1.0));
        path(out, &attrs, &d);
    }
    round_finders(out, code, style, &attrs);
}

/// `png` drawn over `w` x `h` modules from module (`x`, `y`), margin included.
fn image(out: &mut String, (x, y): (usize, usize), (w, h): (u32, u32), attrs: &str, png: &[u8]) {
    let _ = writeln!(
        out,
        r#"<image x="{x}" y="{y}" width="{w}" height="{h}"{attrs} href="data:image/png;base64,{}"/>"#,
        base64::engine::general_purpose::STANDARD.encode(png)
    );
}

/// An art code as SVG: the prepared picture embedded once as a PNG, then
/// function modules and true-QR dots as vector shapes on top.
pub fn svg_art(code: &Code, style: &Style, picture: &Picture, art: &ArtOptions) -> Result<String> {
    style.validate()?;
    art.validate(style)?;
    let layer = png(&prepare_picture(
        code,
        style,
        picture.as_image(),
        art,
        &mut Vec::new(),
        Vec::new(),
    ))?;
    let (qz, n) = (style.quiet_zone, code.size());
    let mut out = header(code, style);
    image(
        &mut out,
        (qz as usize, qz as usize),
        (n as u32, n as u32),
        r#" image-rendering="pixelated""#,
        &layer,
    );
    let is_function = |x, y| code.role(x, y) == ModuleRole::Function;
    // round finder patterns are drawn on light squares, after them
    let round =
        |x, y| style.finder_shape != FinderShape::Square && in_finder(code.size(), x, y).is_some();
    // alignment patterns that are not square are drawn on the picture itself
    let alignment = alignment_parts(style.finder_shape).map(|p| (p, alignment_patterns(code)));
    let aligned = |x: usize, y: usize| {
        let within = |v: usize, from: usize| (from..from + ALIGNMENT).contains(&v);
        let mut patterns = alignment.iter().flat_map(|(_, patterns)| patterns);
        patterns.any(|&(left, top)| within(x, left) && within(y, top))
    };
    let function = |dark: bool| {
        let on = |x, y| {
            is_function(x, y) && !aligned(x, y) && (code.is_dark(x, y) && !round(x, y)) == dark
        };
        runs(code, on, qz)
    };
    path(&mut out, &fill(style.dark), &function(true));
    path(&mut out, &fill(style.light), &function(false));
    let smooth = if art.color == ColorMode::Mono {
        ""
    } else {
        SMOOTH
    };
    round_finders(&mut out, code, style, &(fill(style.dark) + smooth));
    if let Some((parts, patterns)) = &alignment {
        let [_, hole, eye] = parts.map(|(across, r)| (across as f64, r));
        // The light part reaches under the middle of an opaque frame, so the
        // picture can't show between two smoothed edges.
        let light = if style.dark[3] == 255 {
            vec![(4.0, 1.25)]
        } else {
            vec![hole, eye]
        };
        let dark = parts.map(|(across, r)| (across as f64, r));
        for (colour, parts) in [(style.light, &light[..]), (style.dark, &dark[..])] {
            let mut d = String::new();
            for &at in patterns {
                nested(&mut d, at, qz, ALIGNMENT, parts);
            }
            path(&mut out, &(fill(colour) + smooth + EVEN_ODD), &d);
        }
    }
    let px = style.module_px as f64;
    let dot = art.dot_width(style.module_px);
    let off = (px - dot) / 2.0;
    // every dot is the same outline, moved to its module
    let (dy, outline) = match style.module_shape {
        ModuleShape::Square => (off / px, format!("h{s}v{s}h-{s}z", s = num(dot / px))),
        ModuleShape::Round => (0.5, circle(dot / px)),
    };
    // edges off the pixel grid are drawn smooth, like the raster's blended edges
    let smooth = art.dot_weights(style).iter().any(|w| !matches!(w, 0 | 255));
    for dark in [true, false] {
        let on = |x, y| code.role(x, y) == ModuleRole::Data && code.is_dark(x, y) == dark;
        let d = shapes(code, on, qz, (off / px, dy), &outline);
        let mut attrs = fill(if dark { style.dark } else { style.light });
        if smooth {
            attrs.push_str(SMOOTH);
        }
        path(&mut out, &attrs, &d);
    }
    out.push_str("</svg>\n");
    Ok(out)
}

const SMOOTH: &str = r#" shape-rendering="geometricPrecision""#;

/// A circle `d` across as path data, from its leftmost point: two half circles.
fn circle(d: f64) -> String {
    let (r, d) = (num(d / 2.0), num(d));
    format!("a{r} {r} 0 1 0 {d} 0a{r} {r} 0 1 0 -{d} 0z")
}

/// `outline` drawn in every module where `on(x, y)`, starting at `from`.
fn shapes(
    code: &Code,
    on: impl Fn(usize, usize) -> bool,
    qz: u32,
    from: (f64, f64),
    outline: &str,
) -> String {
    let mut d = String::new();
    for y in 0..code.size() {
        for x in (0..code.size()).filter(|&x| on(x, y)) {
            let (mx, my) = ((x as u32 + qz) as f64, (y as u32 + qz) as f64);
            let _ = write!(d, "M{} {}{outline}", num(mx + from.0), num(my + from.1));
        }
    }
    d
}

const EVEN_ODD: &str = r#" fill-rule="evenodd""#;

/// The finder patterns when they are not square.
fn round_finders(out: &mut String, code: &Code, style: &Style, attrs: &str) {
    let Some(parts) = finder_parts(style.finder_shape) else {
        return;
    };
    let parts = parts.map(|(across, r)| (across as f64, r));
    let far = code.size() - FINDER;
    let mut d = String::new();
    for at in [(0, 0), (far, 0), (0, far)] {
        nested(&mut d, at, style.quiet_zone, FINDER, &parts);
    }
    path(out, &format!("{attrs}{EVEN_ODD}"), &d);
}

/// Squares with round corners that share the centre of the pattern of
/// `modules` per side at module (`x`, `y`): each part's modules across and the
/// radius of its corners. The even-odd rule fills every other one.
fn nested(d: &mut String, (x, y): (usize, usize), qz: u32, modules: usize, parts: &[(f64, f64)]) {
    for &(across, r) in parts {
        let inset = qz as f64 + (modules as f64 - across) / 2.0;
        let (left, top) = (num(x as f64 + inset), num(y as f64 + inset + r));
        let s = across - 2.0 * r;
        let _ = if s == 0.0 {
            write!(d, "M{left} {top}{}", circle(across))
        } else {
            write!(
                d,
                "M{left} {top}a{r} {r} 0 0 1 {r} -{r}h{s}a{r} {r} 0 0 1 {r} {r}v{s}\
                 a{r} {r} 0 0 1 -{r} {r}h-{s}a{r} {r} 0 0 1 -{r} -{r}z"
            )
        };
    }
}

/// `v` to 4 decimals, without trailing zeros: a ten-thousandth of a module
/// is far below a pixel at every module size.
fn num(v: f64) -> String {
    let s = format!("{v:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn header(code: &Code, style: &Style) -> String {
    let n = code.size() as u32 + 2 * style.quiet_zone;
    let side = n * style.module_px;
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}" width="{side}" height="{side}" shape-rendering="crispEdges">"#
    );
    let _ = write!(
        out,
        "\n<rect width=\"{n}\" height=\"{n}\"{}/>\n",
        fill(style.light)
    );
    out
}

/// Path data covering modules where `on(x, y)`, merged into horizontal runs.
fn runs(code: &Code, on: impl Fn(usize, usize) -> bool, qz: u32) -> String {
    let mut d = String::new();
    for y in 0..code.size() {
        let mut x = 0;
        while x < code.size() {
            if !on(x, y) {
                x += 1;
                continue;
            }
            let start = x;
            while x < code.size() && on(x, y) {
                x += 1;
            }
            let len = x - start;
            let _ = write!(
                d,
                "M{} {}h{len}v1h-{len}z",
                start as u32 + qz,
                y as u32 + qz
            );
        }
    }
    d
}

fn path(out: &mut String, attrs: &str, d: &str) {
    if !d.is_empty() {
        let _ = writeln!(out, "<path{attrs} d=\"{d}\"/>");
    }
}

fn fill(c: Rgba) -> String {
    let mut s = format!(r##" fill="#{:02x}{:02x}{:02x}""##, c[0], c[1], c[2]);
    if c[3] < 255 {
        let _ = write!(s, r#" fill-opacity="{}""#, c[3] as f64 / 255.0);
    }
    s
}
