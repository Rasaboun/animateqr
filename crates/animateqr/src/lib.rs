//! animateqr: QR codes that scan, look good, and come out the same on every
//! platform. Basic codes, art codes (a picture blended in) and animated codes.
#![forbid(unsafe_code)]

#[cfg(feature = "scan-check")]
mod check;
mod code;
mod error;
#[cfg(feature = "scan-check")]
mod finders;
#[cfg(feature = "gif")]
mod gif_frames;
#[cfg(feature = "gif")]
mod gif_writer;
mod image;
mod limits;
mod logo;
#[cfg(any(feature = "png", feature = "jpeg"))]
mod output;
mod picture;
mod render;
mod shape;
mod style;
#[cfg(feature = "svg")]
mod svg;
mod transform;

#[cfg(all(feature = "gif", feature = "scan-check"))]
pub use check::{GifScanReport, check_gif};
#[cfg(feature = "scan-check")]
pub use check::{ScanReport, check, check_preview};
pub use code::{Code, EcLevel, EncodeOptions, ModuleRole};
pub use error::{Error, Result};
#[cfg(feature = "gif")]
pub use gif_frames::{GifFrames, fit_gif, gif_from_gif};
#[cfg(feature = "gif")]
pub use gif_writer::{GifOptions, GifWriter};
pub use image::{Image, Rgba};
pub use limits::Limits;
#[cfg(feature = "jpeg")]
pub use output::jpeg;
#[cfg(feature = "png")]
pub use output::png;
pub use picture::Picture;
pub use render::Renderer;
pub use style::{
    ArtOptions, ColorMode, FinderShape, Fit, LogoOptions, ModuleShape, PictureCorners, Style,
};
#[cfg(feature = "svg")]
pub use svg::{svg, svg_art, svg_logo};
