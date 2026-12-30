//! Swift and Kotlin bindings for animateqr. UniFFI generates every line of
//! the boundary code from the plain Rust API below, so nothing here touches
//! raw memory.
//!
//! Every option is optional: leaving it out (`nil` / `null`) means the core
//! library's own default, so the defaults have one source of truth.

use animateqr::{Code, EncodeOptions, Error, LogoOptions, Picture, Renderer, Style};
use std::fmt;
use std::sync::{Arc, Mutex};

uniffi::setup_scaffolding!("animateqr");

/// An RGBA colour; `a` defaults to 255 (opaque).
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    #[uniffi(default = 255)]
    pub a: u8,
}

/// Error-correction level: how much of the code can be damaged and still
/// scan (about 7 %, 15 %, 25 % and 30 %).
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq)]
pub enum EcLevel {
    L,
    M,
    Q,
    H,
}

/// How a picture is fitted into the square code area.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    /// Whole picture visible, padded with the light colour.
    Contain,
    /// Picture fills the square, edges cropped.
    Cover,
}

/// Whether an art code keeps the picture's colours.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq)]
pub enum ColorMode {
    Color,
    /// The picture in the code's two colours.
    Mono,
}

/// Shape of a code's modules.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq)]
pub enum ModuleShape {
    Square,
    Round,
}

/// Shape of a code's three finder patterns.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq)]
pub enum FinderShape {
    Square,
    /// A frame with round corners around a disc.
    Round,
    /// The same frame around a square with round corners. In art codes the
    /// alignment patterns are drawn the same way.
    Rounded,
}

/// Shape of the corners of an art code's picture, or of a logo.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq)]
pub enum PictureCorners {
    Square,
    Rounded,
}

/// Output format of [`generate`].
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Png,
    /// JPEG with `quality` 1..=100.
    Jpeg {
        quality: u8,
    },
}

/// How a picture is blended into an art code. Every field left out uses the
/// library default.
#[derive(uniffi::Record, Clone, Debug, Default, PartialEq)]
pub struct ArtOptions {
    /// An encoded picture (PNG, JPEG, GIF or WebP). `generate` draws an art
    /// code only when it is set; the GIF calls ignore it.
    #[uniffi(default = None)]
    pub picture: Option<Vec<u8>>,
    #[uniffi(default = None)]
    pub fit: Option<Fit>,
    #[uniffi(default = None)]
    pub color: Option<ColorMode>,
    /// 0.0..=4.0; 1.0 leaves the picture alone.
    #[uniffi(default = None)]
    pub contrast: Option<f32>,
    /// 0.0..=4.0; 1.0 leaves the picture alone.
    #[uniffi(default = None)]
    pub brightness: Option<f32>,
    /// Width of the dot of true QR colour in each data module, as a share of
    /// the module: 0.2..=1.0, default 0.55. Always centred; in colour its edge
    /// pixels blend with the picture, in mono it rounds to the nearest whole
    /// pixels. Smaller dots show more of the picture; larger dots scan when the
    /// code is small or blurred.
    #[uniffi(default = None)]
    pub dot_ratio: Option<f32>,
    /// Shape of the picture's corners; square by default. Rounded ones show the
    /// light colour outside, and the dots there stay.
    #[uniffi(default = None)]
    pub picture_corners: Option<PictureCorners>,
}

/// A logo in the middle of a plain code, whole and unblended.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Logo {
    /// An encoded picture (PNG, JPEG, GIF or WebP).
    pub picture: Vec<u8>,
    /// Side of the square it is fitted into, as a share of the code's:
    /// 0.1..=0.3, default 0.25.
    #[uniffi(default = None)]
    pub size: Option<f32>,
    /// Shape of its corners; square by default.
    #[uniffi(default = None)]
    pub corners: Option<PictureCorners>,
}

/// Size limits for untrusted pictures and GIFs.
#[derive(uniffi::Record, Clone, Copy, Debug, Default, PartialEq)]
pub struct Limits {
    #[uniffi(default = None)]
    pub max_width: Option<u32>,
    #[uniffi(default = None)]
    pub max_height: Option<u32>,
    #[uniffi(default = None)]
    pub max_frames: Option<u32>,
    #[uniffi(default = None)]
    pub max_total_pixels: Option<u64>,
}

/// Options for every call. Every field left out uses the library default.
#[derive(uniffi::Record, Clone, Debug, Default, PartialEq)]
pub struct Options {
    #[uniffi(default = None)]
    pub ec_level: Option<EcLevel>,
    /// QR version 1..=40; left out, the smallest that fits.
    #[uniffi(default = None)]
    pub version: Option<u8>,
    /// Pixels per module, 4..=32 (art codes need at least 8).
    #[uniffi(default = None)]
    pub module_px: Option<u32>,
    /// Margin in modules, 0..=16, default 4. With less than 4, put the code on a
    /// plain light background.
    #[uniffi(default = None)]
    pub quiet_zone: Option<u32>,
    #[uniffi(default = None)]
    pub dark: Option<Color>,
    #[uniffi(default = None)]
    pub light: Option<Color>,
    #[uniffi(default = None)]
    pub art: Option<ArtOptions>,
    #[uniffi(default = None)]
    pub limits: Option<Limits>,
    /// How many times a GIF repeats; left out, it loops forever.
    #[uniffi(default = None)]
    pub repeat: Option<u16>,
    /// Shape of the modules, or of an art code's dots; square by default. A
    /// round dot covers less than a square one of the same width, so give it a
    /// larger `dot_ratio`: 0.62 covers what a square dot does at 0.55.
    #[uniffi(default = None)]
    pub module_shape: Option<ModuleShape>,
    /// Shape of the three finder patterns in the corners; square by default.
    #[uniffi(default = None)]
    pub finder_shape: Option<FinderShape>,
    /// Draws a logo in the middle. The code then has error-correction level H
    /// unless `ec_level` is set. Not for GIFs, nor with `art.picture`.
    #[uniffi(default = None)]
    pub logo: Option<Logo>,
}

/// The result of [`check`].
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ScanReport {
    /// The image decoded to exactly the expected text.
    pub passed: bool,
    /// The first text a QR code in the image decoded to, if any.
    pub decoded_text: Option<String>,
    /// The check failed on a code whose colours are too close in brightness.
    pub low_contrast: bool,
}

/// Everything that can go wrong, one case per core error. Swift and Kotlin
/// see each case with one `message`: the core's own wording (a "flat" error,
/// because a field named `message` would clash with Kotlin's
/// `Throwable.message`).
#[derive(uniffi::Error, Clone, Debug, PartialEq)]
#[uniffi(flat_error)]
pub enum AnimateqrError {
    /// An option is out of range; the message names it.
    InvalidOption { message: String },
    /// The text does not fit in any allowed QR version.
    DataTooLong,
    /// An input is larger than the limits allow.
    LimitExceeded { message: String },
    /// A picture or GIF could not be decoded.
    UnreadableImage { message: String },
    /// Writing the output failed.
    EncodeFailed { message: String },
}

impl From<Error> for AnimateqrError {
    fn from(e: Error) -> Self {
        match e {
            Error::InvalidOption(m) => Self::InvalidOption { message: m.into() },
            Error::DataTooLong => Self::DataTooLong,
            Error::LimitExceeded(m) => Self::LimitExceeded { message: m.into() },
            Error::UnreadableImage(message) => Self::UnreadableImage { message },
            Error::Encode(message) => Self::EncodeFailed { message },
            // the core may add kinds later; until mapped, they surface here
            other => Self::EncodeFailed {
                message: other.to_string(),
            },
        }
    }
}

/// The core's own wording, so every platform prints the same message.
impl fmt::Display for AnimateqrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let core = match self.clone() {
            Self::InvalidOption { message } => return write!(f, "invalid option: {message}"),
            // the core keeps these two messages as static strings, so its
            // wording is repeated here; a test compares it with the core's
            Self::LimitExceeded { message } => return write!(f, "input too large: {message}"),
            Self::DataTooLong => Error::DataTooLong,
            Self::UnreadableImage { message } => Error::UnreadableImage(message),
            Self::EncodeFailed { message } => Error::Encode(message),
        };
        core.fmt(f)
    }
}

type Result<T> = std::result::Result<T, AnimateqrError>;

/// The core values an [`Options`] stands for.
struct Parsed {
    code: Code,
    style: Style,
    art: animateqr::ArtOptions,
    limits: animateqr::Limits,
    picture: Option<Vec<u8>>,
    logo: Option<(Vec<u8>, LogoOptions)>,
    repeat: Option<u16>,
}

fn invalid(message: &str) -> AnimateqrError {
    AnimateqrError::InvalidOption {
        message: message.into(),
    }
}

fn parse(text: &str, o: Options) -> Result<Parsed> {
    let mut encode = match o.logo {
        Some(_) => EncodeOptions::for_logo(),
        None => EncodeOptions::default(),
    };
    if let Some(ec) = o.ec_level {
        encode.ec_level = match ec {
            EcLevel::L => animateqr::EcLevel::L,
            EcLevel::M => animateqr::EcLevel::M,
            EcLevel::Q => animateqr::EcLevel::Q,
            EcLevel::H => animateqr::EcLevel::H,
        };
    }
    encode.version = o.version;
    let mut style = Style::default();
    style.module_px = o.module_px.unwrap_or(style.module_px);
    style.quiet_zone = o.quiet_zone.unwrap_or(style.quiet_zone);
    let rgba = |c: Color| [c.r, c.g, c.b, c.a];
    style.dark = o.dark.map_or(style.dark, rgba);
    style.light = o.light.map_or(style.light, rgba);
    if let Some(shape) = o.module_shape {
        style.module_shape = match shape {
            ModuleShape::Square => animateqr::ModuleShape::Square,
            ModuleShape::Round => animateqr::ModuleShape::Round,
        };
    }
    if let Some(shape) = o.finder_shape {
        style.finder_shape = match shape {
            FinderShape::Square => animateqr::FinderShape::Square,
            FinderShape::Round => animateqr::FinderShape::Round,
            FinderShape::Rounded => animateqr::FinderShape::Rounded,
        };
    }
    let oa = o.art.unwrap_or_default();
    let mut art = animateqr::ArtOptions::default();
    if let Some(fit) = oa.fit {
        art.fit = match fit {
            Fit::Contain => animateqr::Fit::Contain,
            Fit::Cover => animateqr::Fit::Cover,
        };
    }
    if let Some(color) = oa.color {
        art.color = match color {
            ColorMode::Color => animateqr::ColorMode::Color,
            ColorMode::Mono => animateqr::ColorMode::Mono,
        };
    }
    art.contrast = oa.contrast.unwrap_or(art.contrast);
    art.brightness = oa.brightness.unwrap_or(art.brightness);
    art.dot_ratio = oa.dot_ratio.unwrap_or(art.dot_ratio);
    let corners = |c: PictureCorners| match c {
        PictureCorners::Square => animateqr::PictureCorners::Square,
        PictureCorners::Rounded => animateqr::PictureCorners::Rounded,
    };
    art.picture_corners = oa.picture_corners.map_or(art.picture_corners, corners);
    if o.logo.is_some() && oa.picture.is_some() {
        return Err(invalid("logo and art.picture can't be used together"));
    }
    let logo = o.logo.map(|l| {
        let mut options = LogoOptions::default();
        options.size = l.size.unwrap_or(options.size);
        options.corners = l.corners.map_or(options.corners, corners);
        (l.picture, options)
    });
    let ol = o.limits.unwrap_or_default();
    let mut limits = animateqr::Limits::default();
    limits.max_width = ol.max_width.unwrap_or(limits.max_width);
    limits.max_height = ol.max_height.unwrap_or(limits.max_height);
    limits.max_frames = ol.max_frames.unwrap_or(limits.max_frames);
    limits.max_total_pixels = ol.max_total_pixels.unwrap_or(limits.max_total_pixels);
    Ok(Parsed {
        code: Code::encode(text, &encode)?,
        style,
        art,
        limits,
        picture: oa.picture,
        logo,
        repeat: o.repeat,
    })
}

impl Parsed {
    fn decode(&self, bytes: &[u8]) -> Result<Picture> {
        Ok(Picture::decode(bytes, &self.limits)?)
    }

    /// Refuses a logo, which a GIF's moving picture leaves no place for.
    fn without_logo(self) -> Result<Self> {
        match self.logo {
            Some(_) => Err(invalid("logo can't be used for a GIF")),
            None => Ok(self),
        }
    }

    fn gif_options(&self) -> animateqr::GifOptions {
        let mut g = animateqr::GifOptions::default();
        g.repeat = self.repeat;
        g.limits = self.limits;
        g
    }
}

/// Draws `text` as a PNG or JPEG: an art code when `options.art.picture` is
/// set, a code with a logo when `options.logo` is, otherwise a basic code.
#[uniffi::export]
pub fn generate(text: String, options: Options, format: Format) -> Result<Vec<u8>> {
    let p = parse(&text, options)?;
    let renderer = Renderer::cpu();
    let image = match (&p.logo, &p.picture) {
        (Some((logo, o)), _) => renderer.render_logo(&p.code, &p.style, &p.decode(logo)?, o)?,
        (_, Some(pic)) => renderer.render_art(&p.code, &p.style, &p.decode(pic)?, &p.art)?,
        _ => renderer.render(&p.code, &p.style)?,
    };
    Ok(match format {
        Format::Png => animateqr::png(&image)?,
        Format::Jpeg { quality } => animateqr::jpeg(&image, quality)?,
    })
}

/// Draws `text` as an SVG document: an art code when `options.art.picture`
/// is set, a code with a logo when `options.logo` is, otherwise a basic code.
#[uniffi::export]
pub fn generate_svg(text: String, options: Options) -> Result<String> {
    let p = parse(&text, options)?;
    Ok(match (&p.logo, &p.picture) {
        (Some((logo, o)), _) => animateqr::svg_logo(&p.code, &p.style, &p.decode(logo)?, o)?,
        (_, Some(pic)) => animateqr::svg_art(&p.code, &p.style, &p.decode(pic)?, &p.art)?,
        _ => animateqr::svg(&p.code, &p.style)?,
    })
}

/// Blends every frame of `gif` into an art code of `text` and returns the
/// animated GIF. `options.art.picture` is ignored.
#[uniffi::export]
pub fn generate_gif(text: String, options: Options, gif: Vec<u8>) -> Result<Vec<u8>> {
    let p = parse(&text, options)?.without_logo()?;
    Ok(animateqr::gif_from_gif(
        &Renderer::cpu(),
        &p.code,
        &p.style,
        &p.art,
        &gif,
        &p.gif_options(),
    )?)
}

/// Decodes `image` (PNG, JPEG, GIF or WebP) and reports whether a QR code in
/// it reads back as `expected_text`. Accepts the library's own largest codes.
#[uniffi::export]
pub fn check(image: Vec<u8>, expected_text: String) -> Result<ScanReport> {
    let picture = Picture::decode(&image, &animateqr::Limits::for_check())?;
    let r = animateqr::check(picture.as_image(), &expected_text);
    Ok(ScanReport {
        passed: r.passed,
        decoded_text: r.decoded_text,
        low_contrast: r.low_contrast,
    })
}

/// An animated GIF built from pushed frames; each frame becomes the picture
/// of an art code. Calls are serialised, so it can be shared across threads.
#[derive(uniffi::Object)]
pub struct GifWriter {
    /// `None` once finished (or after a failed finish).
    state: Mutex<Option<Writer>>,
}

struct Writer {
    gif: animateqr::GifWriter<Vec<u8>>,
    limits: animateqr::Limits,
}

fn finished() -> AnimateqrError {
    AnimateqrError::InvalidOption {
        message: "GIF writer is already finished".into(),
    }
}

#[uniffi::export]
impl GifWriter {
    /// Starts a GIF of `text`; `options.art.picture` is ignored.
    #[uniffi::constructor]
    pub fn new(text: String, options: Options) -> Result<Arc<Self>> {
        let p = parse(&text, options)?.without_logo()?;
        let gif =
            Renderer::cpu().gif_writer(&p.code, &p.style, &p.art, Vec::new(), &p.gif_options())?;
        Ok(Arc::new(Self {
            state: Mutex::new(Some(Writer {
                gif,
                limits: p.limits,
            })),
        }))
    }

    /// Adds a `width` x `height` RGBA frame (row-major, 4 bytes per pixel)
    /// shown for `delay_ms`.
    pub fn push_frame(&self, rgba: Vec<u8>, width: u32, height: u32, delay_ms: u32) -> Result<()> {
        let mut state = self.state.lock().map_err(|_| finished())?;
        let w = state.as_mut().ok_or_else(finished)?;
        let frame = Picture::from_rgba(width, height, rgba, &w.limits)?;
        Ok(w.gif.push_frame(&frame, delay_ms)?)
    }

    /// Finishes and returns the GIF. The writer cannot be used afterwards,
    /// even if this fails.
    pub fn finish(&self) -> Result<Vec<u8>> {
        let w = self
            .state
            .lock()
            .map_err(|_| finished())?
            .take()
            .ok_or_else(finished)?;
        Ok(w.gif.finish()?)
    }
}
