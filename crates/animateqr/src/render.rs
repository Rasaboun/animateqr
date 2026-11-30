use crate::image::{Image, Rgba};
use crate::{Code, Result, Style};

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
