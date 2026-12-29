use crate::image::Rgba;
use crate::render::prepare_picture;
use crate::shape::{FINDER, ROUND_FINDER, in_finder};
use crate::{ArtOptions, Code, ColorMode, ModuleRole, ModuleShape, Picture, Result, Style, png};
use base64::Engine;
use std::fmt::Write;

/// A plain QR code as SVG: one path of dark modules on a light background,
/// and one each for round modules and round finder patterns.
/// Coordinates are in modules; `width`/`height` give the pixel size.
pub fn svg(code: &Code, style: &Style) -> Result<String> {
    style.validate()?;
    let mut out = header(code, style);
    let round = |x, y| match in_finder(code.size(), x, y) {
        Some(_) => style.finder_shape == ModuleShape::Round,
        None => style.module_shape == ModuleShape::Round,
    };
    let square = |x, y| code.is_dark(x, y) && !round(x, y);
    path(
        &mut out,
        &fill(style.dark),
        &runs(code, square, style.quiet_zone),
    );
    let attrs = fill(style.dark) + SMOOTH;
    if style.module_shape == ModuleShape::Round {
        let on = |x, y| code.is_dark(x, y) && in_finder(code.size(), x, y).is_none();
        let d = shapes(code, on, style.quiet_zone, (0.0, 0.5), &circle(1.0));
        path(&mut out, &attrs, &d);
    }
    round_finders(&mut out, code, style, &attrs);
    out.push_str("</svg>\n");
    Ok(out)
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
    let _ = write!(
        out,
        r#"<image x="{qz}" y="{qz}" width="{n}" height="{n}" image-rendering="pixelated" href="data:image/png;base64,{}"/>"#,
        base64::engine::general_purpose::STANDARD.encode(layer)
    );
    out.push('\n');
    let is_function = |x, y| code.role(x, y) == ModuleRole::Function;
    // round finder patterns are drawn on light squares, after them
    let round =
        |x, y| style.finder_shape == ModuleShape::Round && in_finder(code.size(), x, y).is_some();
    let function = |dark: bool| {
        let on = |x, y| is_function(x, y) && (code.is_dark(x, y) && !round(x, y)) == dark;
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

/// The finder patterns when they are round: frame, hole and eye share a
/// centre, and the even-odd rule fills every other one.
fn round_finders(out: &mut String, code: &Code, style: &Style, attrs: &str) {
    if style.finder_shape != ModuleShape::Round {
        return;
    }
    let (qz, far) = (style.quiet_zone, code.size() - FINDER);
    let mut d = String::new();
    for (x, y) in [(0, 0), (far, 0), (0, far)] {
        for (across, r) in ROUND_FINDER {
            let inset = qz + (FINDER as u32 - across) / 2;
            let (left, top) = (x as u32 + inset, (y as u32 + inset) as f64);
            let side = across as f64 - 2.0 * r;
            let _ = match (r, side) {
                (r, 0.0) => write!(d, "M{left} {}{}", top + r, circle(2.0 * r)),
                (r, s) => write!(
                    d,
                    "M{left} {}a{r} {r} 0 0 1 {r} -{r}h{s}a{r} {r} 0 0 1 {r} {r}v{s}\
                     a{r} {r} 0 0 1 -{r} {r}h-{s}a{r} {r} 0 0 1 -{r} -{r}z",
                    top + r
                ),
            };
        }
    }
    path(out, &format!(r#"{attrs} fill-rule="evenodd""#), &d);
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
