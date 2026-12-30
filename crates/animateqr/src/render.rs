use crate::image::{Image, Rgba};
use crate::logo::{Place, prepare_logo};
use crate::shape::{Rounded, circle_weights};
use crate::style::{ArtOptions, ColorMode, LogoOptions, PictureCorners};
use crate::transform::{adjust, fit_into, fitted, mix, to_mono};
use crate::{Code, ModuleRole, Picture, Result, Style};

/// Draws codes. CPU only for now; later versions may pick a GPU when one
/// helps, behind the same API.
#[derive(Clone, Debug, Default)]
pub struct Renderer {
    _cpu: (),
}

impl Renderer {
    pub fn cpu() -> Renderer {
        Renderer::default()
    }

    /// Renders a plain QR code.
    pub fn render(&self, code: &Code, style: &Style) -> Result<Image> {
        style.validate()?;
        Ok(draw_modules(code, style, |_, _| true))
    }

    /// Renders a plain QR code with `logo` in the middle, whole and unblended,
    /// in a space left empty for it. Encode the code with
    /// [`EncodeOptions::for_logo`](crate::EncodeOptions::for_logo): the modules
    /// the logo covers are made up for by error correction.
    pub fn render_logo(
        &self,
        code: &Code,
        style: &Style,
        logo: &Picture,
        options: &LogoOptions,
    ) -> Result<Image> {
        style.validate()?;
        let place = Place::new(code, logo.as_image(), options)?;
        let mut img = draw_modules(code, style, |x, y| !place.clears(x, y));
        let px = style.module_px;
        let (layer, column, row) = prepare_logo(&place, logo.as_image(), px, style, options);
        let left = (column as u32 + style.quiet_zone) * px;
        let top = (row as u32 + style.quiet_zone) * px;
        for y in 0..layer.height() {
            for x in 0..layer.width() {
                img.set_pixel(left + x, top + y, layer.pixel(x, y));
            }
        }
        Ok(img)
    }

    /// Renders an art code: `picture` shows through every data module around
    /// a dot of true QR colour; function modules stay solid.
    pub fn render_art(
        &self,
        code: &Code,
        style: &Style,
        picture: &Picture,
        art: &ArtOptions,
    ) -> Result<Image> {
        style.validate()?;
        art.validate(style)?;
        let layer = prepare_picture(
            code,
            style,
            picture.as_image(),
            art,
            &mut Vec::new(),
            Vec::new(),
        );
        let side = style.side_px(code.size());
        let mut img = Image::new(side, side, style.light);
        compose_into(code, style, art, &layer, &mut img);
        Ok(img)
    }
}

/// A plain code with the modules where `on(x, y)`.
fn draw_modules(code: &Code, style: &Style, on: impl Fn(usize, usize) -> bool) -> Image {
    let side = style.side_px(code.size());
    let mut img = Image::new(side, side, style.light);
    let rounded = Rounded::new(code, style, None);
    let (px, qz) = (style.module_px, style.quiet_zone);
    for y in 0..code.size() {
        for x in (0..code.size()).filter(|&x| on(x, y)) {
            if rounded.row(code, x, y, 0).is_some() {
                let (x0, y0) = ((x as u32 + qz) * px, (y as u32 + qz) * px);
                for sy in 0..px {
                    let row = rounded.row(code, x, y, sy as usize).unwrap_or_default();
                    for (sx, &w) in (0..).zip(row) {
                        img.set_pixel(x0 + sx, y0 + sy, mix(style.light, style.dark, w));
                    }
                }
            } else if code.is_dark(x, y) {
                paint_module(&mut img, style, x, y, style.dark);
            }
        }
    }
    img
}

/// Draws the art code onto `out` from a prepared picture `layer`.
/// `out` is `side_px` square with a light quiet zone; every module is
/// overwritten, so the same `out` can be reused frame after frame.
/// QR colours are laid over the picture, as the SVG draws them: an opaque
/// one covers it, a see-through one lets it show.
pub(crate) fn compose_into(
    code: &Code,
    style: &Style,
    art: &ArtOptions,
    layer: &Image,
    out: &mut Image,
) {
    let px = style.module_px as usize;
    let weights = art.dot_weights(style);
    let rounded = Rounded::new(code, style, Some(art));
    // the dot's rows and columns: outside lo..hi every weight is 0 (the dot is centred)
    let lo = ((px as f64 - art.dot_width(style.module_px)) / 2.0).floor() as usize;
    let hi = px - lo;
    let (qz, lw, ow) = (
        style.quiet_zone as usize,
        layer.width() as usize,
        out.width() as usize,
    );
    for y in 0..code.size() {
        for x in 0..code.size() {
            let qr = if code.is_dark(x, y) {
                style.dark
            } else {
                style.light
            };
            let function = code.role(x, y) == ModuleRole::Function;
            let round = function && rounded.row(code, x, y, 0).is_some();
            let aligned = function && rounded.alignment_row(x, y, 0).is_some();
            if function && !round && !aligned && qr[3] == 255 {
                paint_module(out, style, x, y, qr);
                continue;
            }
            let (src, dst) = (layer.pixels(), out.pixels_mut());
            for sy in 0..px {
                let o = (((y + qz) * px + sy) * ow + (x + qz) * px) * 4;
                let l = ((y * px + sy) * lw + x * px) * 4;
                let (row, pic) = (&mut dst[o..o + px * 4], &src[l..l + px * 4]);
                if let Some(dark) = rounded.row(code, x, y, sy).filter(|_| round) {
                    // a light square with the dark shape on it, as in the plain code
                    let pixels = row.as_chunks_mut::<4>().0.iter_mut();
                    for ((d, p), &w) in pixels.zip(pic.as_chunks().0).zip(dark) {
                        *d = mix(mix(*p, style.light, 255), style.dark, w);
                    }
                    continue;
                }
                if let Some((light, dark)) = rounded.alignment_row(x, y, sy).filter(|_| aligned) {
                    let pixels = row.as_chunks_mut::<4>().0.iter_mut();
                    let weights = light.iter().zip(dark);
                    for ((d, p), (&l, &w)) in pixels.zip(pic.as_chunks().0).zip(weights) {
                        *d = mix(mix(*p, style.light, l), style.dark, w);
                    }
                    continue;
                }
                if function {
                    // a see-through function module: the picture shows through it
                    for (d, p) in row.as_chunks_mut::<4>().0.iter_mut().zip(pic.as_chunks().0) {
                        *d = mix(*p, qr, 255);
                    }
                    continue;
                }
                if !(lo..hi).contains(&sy) {
                    row.copy_from_slice(pic);
                    continue;
                }
                row[..lo * 4].copy_from_slice(&pic[..lo * 4]);
                row[hi * 4..].copy_from_slice(&pic[hi * 4..]);
                for sx in lo..hi {
                    let c = match weights[sy * px + sx] {
                        255 if qr[3] == 255 => qr,
                        w => mix(pic[sx * 4..sx * 4 + 4].try_into().unwrap(), qr, w),
                    };
                    row[sx * 4..sx * 4 + 4].copy_from_slice(&c);
                }
            }
        }
    }
}

/// The picture layer for the code area (`size * module_px` square): alpha
/// composited over the light colour, fitted, adjusted, optionally mono.
/// Built in `out`; `spare` is scratch space handed back for reuse.
pub(crate) fn prepare_picture(
    code: &Code,
    style: &Style,
    picture: &Image,
    art: &ArtOptions,
    spare: &mut Vec<u8>,
    out: Vec<u8>,
) -> Image {
    // Transparency and padding show the light colour. Mono splits at mid
    // brightness afterwards, so there they are white until the split turns
    // them light (a light colour below mid-grey would otherwise turn dark).
    let background = match art.color {
        ColorMode::Color => style.light,
        ColorMode::Mono => [255; 4],
    };
    // blended while resizing: the picture is never copied at full size
    let mut layer = fit_into(
        picture,
        code.size() as u32 * style.module_px,
        art.fit,
        background,
        spare,
        out,
    );
    adjust(&mut layer, art.contrast, art.brightness);
    if art.color == ColorMode::Mono {
        to_mono(&mut layer, style.dark, style.light);
    }
    if art.picture_corners == PictureCorners::Rounded {
        let size = (picture.width(), picture.height());
        let place = fitted(size, layer.width(), art.fit);
        let radius = PICTURE_CORNER * style.module_px;
        let crisp = art.color == ColorMode::Mono;
        round_corners(&mut layer, place, radius, style.light, crisp);
    }
    layer
}

/// Radius of a picture's rounded corners, in modules.
const PICTURE_CORNER: u32 = 3;

/// Rounds the corners of the picture at `place` (left, top, width, height) in
/// `layer`, showing `outside` where it no longer covers a pixel.
pub(crate) fn round_corners(
    layer: &mut Image,
    (left, top, w, h): (u32, u32, u32, u32),
    radius: u32,
    outside: Rgba,
    crisp: bool,
) {
    // each corner is a quarter of one circle; a thin picture has room for less
    let r = radius.min(w / 2).min(h / 2);
    let circle = circle_weights(2 * r, 2.0 * r as f64, crisp);
    for cy in 0..2 * r {
        for cx in 0..2 * r {
            let share = circle[(cy * 2 * r + cx) as usize];
            if share == 255 {
                continue;
            }
            let x = left + if cx < r { cx } else { w - 2 * r + cx };
            let y = top + if cy < r { cy } else { h - 2 * r + cy };
            layer.set_pixel(x, y, mix(outside, layer.pixel(x, y), share));
        }
    }
}

/// Fills module (`x`, `y`) with `color`.
pub(crate) fn paint_module(img: &mut Image, style: &Style, x: usize, y: usize, color: Rgba) {
    let px = style.module_px;
    let (x0, y0) = (
        (x as u32 + style.quiet_zone) * px,
        (y as u32 + style.quiet_zone) * px,
    );
    for dy in 0..px {
        for dx in 0..px {
            img.set_pixel(x0 + dx, y0 + dy, color);
        }
    }
}
