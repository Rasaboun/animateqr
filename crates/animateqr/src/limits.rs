use crate::style::{MAX_MODULE_PX, MAX_QUIET_ZONE};
use crate::{Error, Result};

/// Size limits for untrusted inputs, checked before any large allocation.
#[non_exhaustive]
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Largest picture or frame width, in pixels.
    pub max_width: u32,
    /// Largest picture or frame height, in pixels.
    pub max_height: u32,
    /// Most frames in one animation.
    pub max_frames: u32,
    /// Most input pixels processed in total (all frames together). Each GIF
    /// frame counts its own size plus the whole screen, because it is
    /// decoded and then painted onto a full-screen canvas.
    pub max_total_pixels: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_width: 4096,
            max_height: 4096,
            max_frames: 1000,
            max_total_pixels: 2_000_000_000,
        }
    }
}

impl Limits {
    /// The default limits, but wide and tall enough for the largest code this
    /// library draws (version 40, 32 px modules, 16-module margin: 6688 px).
    /// Use it to decode a finished code before [`crate::check`]; use the
    /// defaults for untrusted pictures.
    pub fn for_check() -> Limits {
        let side = (177 + 2 * MAX_QUIET_ZONE) * MAX_MODULE_PX;
        Limits {
            max_width: side,
            max_height: side,
            ..Limits::default()
        }
    }

    pub(crate) fn check_size(&self, width: u32, height: u32) -> Result<()> {
        if width > self.max_width || height > self.max_height {
            return Err(Error::LimitExceeded(
                "picture is wider or taller than the limits allow",
            ));
        }
        if width as u64 * height as u64 > self.max_total_pixels {
            return Err(Error::LimitExceeded(
                "picture has more pixels than the limits allow",
            ));
        }
        Ok(())
    }
}
