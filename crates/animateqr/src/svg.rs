use crate::image::Rgba;
use crate::render::prepare_picture;
use crate::{ArtOptions, Code, ModuleRole, Picture, Result, Style, png};
use base64::Engine;
use std::fmt::Write;

/// A plain QR code as SVG: one path of dark modules on a light background.
/// Coordinates are in modules; `width`/`height` give the pixel size.
pub fn svg(code: &Code, style: &Style) -> Result<String> {
    style.validate()?;
    let mut out = header(code, style);
    let d = runs(code, |x, y| code.is_dark(x, y), style.quiet_zone);
    path(&mut out, style.dark, &d);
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
    let function = |dark: bool| {
        runs(
            code,
            move |x, y| code.role(x, y) == ModuleRole::Function && code.is_dark(x, y) == dark,
            qz,
        )
    };
    path(&mut out, style.dark, &function(true));
    path(&mut out, style.light, &function(false));
    let px = style.module_px as f64;
    let dot = art.dot_px(style.module_px) as f64;
    let off = ((style.module_px as f64 - dot) / 2.0).floor();
    for dark in [true, false] {
        let mut d = String::new();
        for y in 0..n {
            for x in 0..n {
                if code.role(x, y) == ModuleRole::Data && code.is_dark(x, y) == dark {
                    let (mx, my) = ((x as u32 + qz) as f64, (y as u32 + qz) as f64);
                    let _ = write!(
                        d,
                        "M{} {}h{s}v{s}h-{s}z",
                        mx + off / px,
                        my + off / px,
                        s = dot / px
                    );
                }
            }
        }
        path(&mut out, if dark { style.dark } else { style.light }, &d);
    }
    out.push_str("</svg>\n");
    Ok(out)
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

fn path(out: &mut String, color: Rgba, d: &str) {
    if !d.is_empty() {
        let _ = writeln!(out, "<path{} d=\"{d}\"/>", fill(color));
    }
}

fn fill(c: Rgba) -> String {
    let mut s = format!(r##" fill="#{:02x}{:02x}{:02x}""##, c[0], c[1], c[2]);
    if c[3] < 255 {
        let _ = write!(s, r#" fill-opacity="{}""#, c[3] as f64 / 255.0);
    }
    s
}
