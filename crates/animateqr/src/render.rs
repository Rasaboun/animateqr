use crate::image::{Image, Rgba};
use crate::style::{ArtOptions, ColorMode};
use crate::transform::{adjust, fit_into, to_mono};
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
        let side = style.side_px(code.size());
        let mut img = Image::new(side, side, style.light);
        for y in 0..code.size() {
            for x in 0..code.size() {
                if code.is_dark(x, y) {
                    paint_module(&mut img, style, x, y, style.dark);
                }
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

/// Draws the art code onto `out` from a prepared picture `layer`.
/// `out` is `side_px` square with a light quiet zone; every module is
/// overwritten, so the same `out` can be reused frame after frame.
pub(crate) fn compose_into(
    code: &Code,
    style: &Style,
    art: &ArtOptions,
    layer: &Image,
    out: &mut Image,
) {
    let px = style.module_px;
    let dot = art.dot_px(px);
    let dot_range = (px - dot) / 2..(px - dot) / 2 + dot;
    for y in 0..code.size() {
        for x in 0..code.size() {
            let qr = if code.is_dark(x, y) {
                style.dark
            } else {
                style.light
            };
            if code.role(x, y) == ModuleRole::Function {
                paint_module(out, style, x, y, qr);
                continue;
            }
            let (x0, y0) = (
                (x as u32 + style.quiet_zone) * px,
                (y as u32 + style.quiet_zone) * px,
            );
            for sy in 0..px {
                for sx in 0..px {
                    let c = if dot_range.contains(&sx) && dot_range.contains(&sy) {
                        qr
                    } else {
                        layer.pixel(x as u32 * px + sx, y as u32 * px + sy)
                    };
                    out.set_pixel(x0 + sx, y0 + sy, c);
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
    layer
}

/// Fills module (`x`, `y`) with `color`. Module shapes plug in here later.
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
