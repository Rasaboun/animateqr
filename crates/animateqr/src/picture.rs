use crate::{Error, Image, Limits, Result};
use std::io::Cursor;

/// An input picture (or one video frame), decoded to RGBA8 within limits.
#[derive(Clone, Debug)]
pub struct Picture {
    image: Image,
}

impl Picture {
    /// Decodes PNG, JPEG, GIF (first frame) or WebP bytes, depending on the
    /// enabled features. Declared sizes are checked before pixels are read.
    pub fn decode(bytes: &[u8], limits: &Limits) -> Result<Picture> {
        let mut reader = image::ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| Error::UnreadableImage(e.to_string()))?;
        let mut image_limits = image::Limits::default();
        image_limits.max_image_width = Some(limits.max_width);
        image_limits.max_image_height = Some(limits.max_height);
        reader.limits(image_limits);
        let decoded = reader.decode().map_err(|e| match e {
            image::ImageError::Limits(_) => {
                Error::LimitExceeded("picture is larger than the limits allow")
            }
            other => Error::UnreadableImage(other.to_string()),
        })?;
        let rgba = decoded.into_rgba8();
        let (w, h) = rgba.dimensions();
        limits.check_size(w, h)?;
        Ok(Picture {
            image: Image::from_rgba(w, h, rgba.into_raw())?,
        })
    }

    /// Wraps raw RGBA8 pixels, e.g. a video frame from the host platform.
    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>, limits: &Limits) -> Result<Picture> {
        limits.check_size(width, height)?;
        Ok(Picture {
            image: Image::from_rgba(width, height, pixels)?,
        })
    }

    pub(crate) fn from_image(image: Image) -> Picture {
        Picture { image }
    }

    pub fn width(&self) -> u32 {
        self.image.width()
    }
    pub fn height(&self) -> u32 {
        self.image.height()
    }
    pub fn as_image(&self) -> &Image {
        &self.image
    }
}
