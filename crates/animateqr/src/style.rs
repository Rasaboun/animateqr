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

impl Style {
    pub(crate) fn validate(&self) -> Result<()> {
        if !(4..=32).contains(&self.module_px) {
            return Err(Error::InvalidOption("module_px must be 4..=32"));
        }
        if !(4..=16).contains(&self.quiet_zone) {
            return Err(Error::InvalidOption("quiet_zone must be 4..=16"));
        }
        if luma(self.light) <= luma(self.dark) {
            return Err(Error::InvalidOption(
                "light colour must be lighter than dark colour",
            ));
        }
        Ok(())
    }

    /// Output side in pixels for a code of `modules` per side.
    pub(crate) fn side_px(&self, modules: usize) -> u32 {
        (modules as u32 + 2 * self.quiet_zone) * self.module_px
    }
}

/// How a picture is fitted into the square code area.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Fit {
    /// Whole picture visible, padded with the light colour.
    #[default]
    Contain,
    /// Picture fills the square, edges cropped.
    Cover,
}
