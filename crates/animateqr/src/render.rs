use crate::image::{Image, Rgba};
use crate::style::{ArtOptions, ColorMode};
use crate::transform::{adjust, composite_over, fit, to_mono};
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
        let layer = prepare_picture(code, style, picture, art);
        let side = style.side_px(code.size());
        let mut img = Image::new(side, side, style.light);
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
                    paint_module(&mut img, style, x, y, qr);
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
                        img.set_pixel(x0 + sx, y0 + sy, c);
                    }
                }
            }
        }
        Ok(img)
    }
}

/// The picture layer for the code area (`size * module_px` square): alpha
/// composited over the light colour, fitted, adjusted, optionally mono.
pub(crate) fn prepare_picture(
    code: &Code,
    style: &Style,
    picture: &Picture,
    art: &ArtOptions,
) -> Image {
    // Transparency and padding show the light colour. Mono splits at mid
    // brightness afterwards, so there they are white until the split turns
    // them light (a light colour below mid-grey would otherwise turn dark).
    let background = match art.color {
        ColorMode::Color => style.light,
        ColorMode::Mono => [255; 4],
    };
    let mut src = picture.as_image().clone();
    composite_over(&mut src, background);
    let mut layer = fit(
        &src,
        code.size() as u32 * style.module_px,
        art.fit,
        background,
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
