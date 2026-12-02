use crate::image::{Rgba, luma};
use crate::{Error, Result};

/// How a code is drawn: colours, module size in pixels, white margin.
#[non_exhaustive]
#[derive(Clone, Debug)]
pub struct Style {
    pub dark: Rgba,
    pub light: Rgba,
    /// Pixels per module side, 4..=32.
    pub module_px: u32,
    /// Margin in modules, 4..=16 (the QR standard asks for at least 4).
    pub quiet_zone: u32,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            dark: [0, 0, 0, 255],
            light: [255, 255, 255, 255],
            module_px: 8,
            quiet_zone: 4,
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
        if !(4..=MAX_QUIET_ZONE).contains(&self.quiet_zone) {
            return Err(Error::InvalidOption("quiet_zone must be 4..=16"));
        }
        // compare the colours as they look over white, so a see-through
        // dark colour is refused while a transparent background is fine
        if luma(over_white(self.light)).saturating_sub(luma(over_white(self.dark))) < MIN_CONTRAST {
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

fn over_white(c: Rgba) -> Rgba {
    let a = c[3] as u32;
    let f = |v: u8| ((v as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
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
    /// as a share of the module width: 0.2..=1.0, default 0.5.
    ///
    /// Smaller dots show more of the picture; larger dots still scan when the
    /// code is small, far away or blurred. The dot is a whole number of
    /// pixels: the smallest size at least `module_px × dot_ratio` wide (within
    /// a thousandth of a pixel) that leaves equal margins on every side, so it can be up to 2 px wider than
    /// that product. With the default it is exactly half the module when
    /// `module_px` is a multiple of 4 (4 px in 8, 6 px in 12, 8 px in 16) and
    /// rounds up to about 0.52 to 0.64 of it otherwise (6 px in 10, 7 px in 11).
    ///
    /// The default passes the scan stress tests at every module size; smaller
    /// ratios fail them at some sizes, so run `check()` on codes drawn with
    /// less than 0.5 (see `docs/tuning.md`).
    pub dot_ratio: f32,
}

impl Default for ArtOptions {
    fn default() -> Self {
        ArtOptions {
            fit: Fit::Contain,
            contrast: 1.0,
            brightness: 1.0,
            color: ColorMode::Color,
            dot_ratio: 0.5,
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

    /// Dot side in pixels for modules of `module_px`: the smallest side of at
    /// least `module_px × dot_ratio` whose margins are equal. The thousandth
    /// of a pixel absorbs float error (25 × 0.6 is 15.000001 in f32).
    pub(crate) fn dot_px(&self, module_px: u32) -> u32 {
        let at_least =
            ((module_px as f32 * self.dot_ratio - 1e-3).ceil() as u32).clamp(1, module_px);
        at_least + (module_px - at_least) % 2
    }
}
