use crate::image::{Rgba, luma};
use crate::shape::circle_weights;
use crate::{Error, Result};

/// Shape of a code's modules.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ModuleShape {
    #[default]
    Square,
    /// Modules are circles as wide as the square would be, so they cover about
    /// a fifth less.
    Round,
}

/// Shape of a code's three finder patterns.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FinderShape {
    #[default]
    Square,
    /// A frame with round corners around a disc.
    Round,
    /// The same frame around a square with round corners. In art codes the
    /// alignment patterns are drawn the same way.
    Rounded,
}

/// How a code is drawn: colours, shapes, module size in pixels, white margin.
///
/// The light colour may be see-through. With a fully transparent light colour
/// and a bright dark one (white, say), the code is a light code for dark
/// backgrounds: the modules that are dark in the QR standard are drawn
/// bright and everything else shows the backdrop. iPhones read light codes;
/// many ZXing-based Android scanner apps don't.
#[non_exhaustive]
#[derive(Clone, Debug)]
pub struct Style {
    pub dark: Rgba,
    pub light: Rgba,
    /// Pixels per module side, 4..=32.
    pub module_px: u32,
    /// Margin in modules, 0..=16, default 4, which is what the QR standard asks
    /// for. With less, whatever is around the code must be as plain and light
    /// as the margin would be, or readers miss it.
    pub quiet_zone: u32,
    /// Shape of the modules: every one outside the finder patterns in a plain
    /// code, and the dots of an art code, whose timing patterns stay square.
    ///
    /// A round dot is [`ArtOptions::dot_ratio`] of the module across. It covers
    /// less than a square one of the same width, so give it a larger ratio:
    /// 0.62 covers what a square one does at 0.55. Round dots pass the scan
    /// stress tests at every module size from 0.6 in colour and 0.7 in mono;
    /// the default 0.55 fails them at 9 to 11 px.
    pub module_shape: ModuleShape,
    /// Shape of the three finder patterns in the corners. Phone readers and
    /// ZXing find them by their centre; a few decoders need the square corners
    /// of the frame, which only [`FinderShape::Square`] has.
    pub finder_shape: FinderShape,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            dark: [0, 0, 0, 255],
            light: [255, 255, 255, 255],
            module_px: 8,
            quiet_zone: 4,
            module_shape: ModuleShape::Square,
            finder_shape: FinderShape::Square,
        }
    }
}

/// Largest allowed `Style::module_px`.
pub(crate) const MAX_MODULE_PX: u32 = 32;
/// Smallest `Style::module_px` for art codes: below it, art codes fail the
/// scan tests at every dot size (docs/tuning.md).
pub(crate) const MIN_ART_MODULE_PX: u32 = 8;
/// Largest allowed `Style::quiet_zone`.
pub(crate) const MAX_QUIET_ZONE: u32 = 16;
/// Smallest brightness gap between the light and dark colours: 20% of 255,
/// the lowest passing symbol-contrast grade in ISO/IEC 15415.
pub(crate) const MIN_CONTRAST: u8 = 51;

impl Style {
    pub(crate) fn validate(&self) -> Result<()> {
        if !(4..=MAX_MODULE_PX).contains(&self.module_px) {
            return Err(Error::InvalidOption("module_px must be 4..=32"));
        }
        if self.quiet_zone > MAX_QUIET_ZONE {
            return Err(Error::InvalidOption("quiet_zone must be 0..=16"));
        }
        // compare the colours as they look over white, so a see-through
        // dark colour is refused while a transparent background is fine
        let gap = |over: u8, bright: Rgba, dim: Rgba| {
            luma(over_grey(bright, over)).saturating_sub(luma(over_grey(dim, over)))
        };
        // a transparent light colour can also carry a light code for dark
        // backgrounds: then the dark colour is the brighter one over black.
        // Only a fully transparent one, so near-opaque swapped colours (a
        // plain light-on-dark code, which many readers miss) stay refused.
        let light_code = self.light[3] == 0 && gap(0, self.dark, self.light) >= MIN_CONTRAST;
        if gap(255, self.light, self.dark) < MIN_CONTRAST && !light_code {
            return Err(Error::InvalidOption(
                "light colour must be at least 20% brighter than dark colour",
            ));
        }
        Ok(())
    }

    /// Output side in pixels for a code of `modules` per side.
    pub(crate) fn side_px(&self, modules: usize) -> u32 {
        (modules as u32 + 2 * self.quiet_zone) * self.module_px
    }
}

/// `c` laid over the opaque grey `g`.
fn over_grey(c: Rgba, g: u8) -> Rgba {
    let a = c[3] as u32;
    let f = |v: u8| ((v as u32 * a + g as u32 * (255 - a) + 127) / 255) as u8;
    [f(c[0]), f(c[1]), f(c[2]), 255]
}

/// How a picture is fitted into the square code area.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Fit {
    /// Whole picture visible, padded with the light colour.
    #[default]
    Contain,
    /// Picture fills the square, edges cropped.
    Cover,
}

/// Whether an art code keeps the picture's colours.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ColorMode {
    /// Keep the picture's colours.
    #[default]
    Color,
    /// Turn the picture into the code's two colours.
    Mono,
}

/// Shape of the corners of an art code's picture, or of a logo.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PictureCorners {
    #[default]
    Square,
    /// Rounded, showing the light colour outside: by 3 modules in an art code,
    /// whose dots stay there.
    Rounded,
}

/// How a logo is placed in the middle of a plain code.
#[non_exhaustive]
#[derive(Clone, Debug)]
pub struct LogoOptions {
    /// Side of the square the logo is fitted into, whole, as a share of the
    /// code's: 0.1..=0.3, default 0.25. It is rounded down to an odd number of
    /// modules, so that the logo is centred on the code's grid.
    ///
    /// The logo and a margin of one module cover data that error correction must
    /// make up for. A logo that covers too much for the code's level is refused
    /// (docs/tuning.md); level H takes every size from version 3 up.
    pub size: f32,
    /// Shape of the logo's corners. Rounded ones have a radius of a fifth of its
    /// shorter side.
    pub corners: PictureCorners,
}

impl Default for LogoOptions {
    fn default() -> Self {
        LogoOptions {
            size: 0.25,
            corners: PictureCorners::Square,
        }
    }
}

impl LogoOptions {
    pub(crate) fn validate(&self) -> Result<()> {
        if !(0.1..=0.3).contains(&self.size) {
            return Err(Error::InvalidOption("logo size must be 0.1..=0.3"));
        }
        Ok(())
    }
}

/// How a picture is blended into an art code.
#[non_exhaustive]
#[derive(Clone, Debug)]
pub struct ArtOptions {
    pub fit: Fit,
    /// 1.0 = unchanged, 0.0..=4.0.
    pub contrast: f32,
    /// 1.0 = unchanged, 0.0..=4.0.
    pub brightness: f32,
    pub color: ColorMode,
    /// Width of the dot of true QR colour in the middle of each data module,
    /// as a share of the module width: 0.2..=1.0, default 0.55.
    ///
    /// Smaller dots show more of the picture; larger dots still scan when the
    /// code is small, far away or blurred. The dot is always centred.
    ///
    /// In colour it is exactly `module_px × dot_ratio` wide: pixels on its
    /// edge that it only partly covers mix the QR colour and the picture by the
    /// share covered, so every ratio draws a different code (4.4 px in an 8 px
    /// module at the default). In mono the code keeps its two colours, so the
    /// dot is whole pixels: the centred size nearest to `module_px ×
    /// dot_ratio`, ties going to the larger dot (2, 4, 6 or 8 px in an 8 px
    /// module).
    ///
    /// The default passes the scan stress tests at every module size; smaller
    /// ratios fail them at some sizes (0.5 at 9 and 10 px), so run `check()` on
    /// codes drawn with less than 0.55 (see `docs/tuning.md`).
    pub dot_ratio: f32,
    /// Shape of the picture's corners. Under [`Fit::Cover`], or with a square
    /// picture, only the one without a finder pattern shows.
    pub picture_corners: PictureCorners,
}

impl Default for ArtOptions {
    fn default() -> Self {
        ArtOptions {
            fit: Fit::Contain,
            contrast: 1.0,
            brightness: 1.0,
            color: ColorMode::Color,
            dot_ratio: 0.55,
            picture_corners: PictureCorners::Square,
        }
    }
}

impl ArtOptions {
    pub(crate) fn validate(&self, style: &Style) -> Result<()> {
        if style.module_px < MIN_ART_MODULE_PX {
            return Err(Error::InvalidOption("art codes need module_px >= 8"));
        }
        if !(0.0..=4.0).contains(&self.contrast) {
            return Err(Error::InvalidOption("contrast must be 0.0..=4.0"));
        }
        if !(0.0..=4.0).contains(&self.brightness) {
            return Err(Error::InvalidOption("brightness must be 0.0..=4.0"));
        }
        if !(0.2..=1.0).contains(&self.dot_ratio) {
            return Err(Error::InvalidOption("dot_ratio must be 0.2..=1.0"));
        }
        Ok(())
    }

    /// Mono dot side in pixels for modules of `module_px`: the whole-pixel
    /// size with equal margins nearest to `module_px × dot_ratio`, ties going
    /// to the larger dot. A margin within a thousandth of a pixel of a half
    /// counts as the half (0.7 is 0.69999999 in f32).
    fn dot_px(&self, module_px: u32) -> u32 {
        let margin = (module_px as f64 * (1.0 - self.dot_ratio as f64)) / 2.0;
        module_px - 2 * ((margin - 0.5 - 1e-3).ceil().max(0.0) as u32)
    }

    /// Dot width in pixels, centred in modules of `module_px`: exactly
    /// `module_px × dot_ratio` in colour; whole pixels in mono, so a mono
    /// code keeps its two colours.
    pub(crate) fn dot_width(&self, module_px: u32) -> f64 {
        match self.color {
            ColorMode::Color => module_px as f64 * self.dot_ratio as f64,
            ColorMode::Mono => self.dot_px(module_px) as f64,
        }
    }

    /// Weight of the QR colour in each pixel of a data module, row by row,
    /// out of 255: 255 inside the dot, 0 where the picture shows, and the
    /// share covered for pixels on the dot's edge.
    pub(crate) fn dot_weights(&self, style: &Style) -> Vec<u8> {
        let module_px = style.module_px;
        if style.module_shape == ModuleShape::Round {
            let crisp = self.color == ColorMode::Mono;
            return circle_weights(module_px, self.dot_width(module_px), crisp);
        }
        let w = self.dot_width(module_px);
        let lo = (module_px as f64 - w) / 2.0;
        let cover: Vec<f64> = (0..module_px)
            .map(|s| ((s as f64 + 1.0).min(lo + w) - (s as f64).max(lo)).clamp(0.0, 1.0))
            .collect();
        cover
            .iter()
            .flat_map(|cy| cover.iter().map(move |cx| (cx * cy * 255.0).round() as u8))
            .collect()
    }
}
