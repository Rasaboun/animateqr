use crate::{Error, Result};

/// An RGBA colour, 8 bits per channel.
pub type Rgba = [u8; 4];

/// An RGBA8 image, row-major.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Image {
    /// An image filled with one colour.
    pub fn new(width: u32, height: u32, fill: Rgba) -> Image {
        Image {
            width,
            height,
            pixels: fill.repeat(width as usize * height as usize),
        }
    }

    /// Wraps RGBA8 pixels; `pixels.len()` must be `width * height * 4`.
    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Result<Image> {
        if width == 0 || height == 0 {
            return Err(Error::InvalidOption("image width and height must be > 0"));
        }
        // checked: u32::MAX * u32::MAX * 4 does not fit in a u64
        if Some(pixels.len() as u64) != (width as u64 * height as u64).checked_mul(4) {
            return Err(Error::InvalidOption(
                "pixel buffer length must be width * height * 4",
            ));
        }
        Ok(Image {
            width,
            height,
            pixels,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    /// Panics if (`x`, `y`) is outside the image, like slice indexing.
    pub fn pixel(&self, x: u32, y: u32) -> Rgba {
        let i = self.index(x, y);
        [
            self.pixels[i],
            self.pixels[i + 1],
            self.pixels[i + 2],
            self.pixels[i + 3],
        ]
    }
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
    pub fn into_pixels(self) -> Vec<u8> {
        self.pixels
    }

    /// Overwrites every pixel with `other`'s; both are the same size.
    pub(crate) fn copy_from(&mut self, other: &Image) {
        self.pixels.copy_from_slice(&other.pixels);
    }

    pub(crate) fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.pixels
    }

    pub(crate) fn set_pixel(&mut self, x: u32, y: u32, c: Rgba) {
        let i = self.index(x, y);
        self.pixels[i..i + 4].copy_from_slice(&c);
    }

    fn index(&self, x: u32, y: u32) -> usize {
        assert!(
            x < self.width && y < self.height,
            "pixel ({x},{y}) out of bounds"
        );
        (y as usize * self.width as usize + x as usize) * 4
    }
}

/// Perceived brightness (BT.601 weights, integer maths).
pub(crate) fn luma(c: Rgba) -> u8 {
    ((77 * c[0] as u32 + 150 * c[1] as u32 + 29 * c[2] as u32 + 128) >> 8) as u8
}
