//! WebAssembly bindings for animateqr (npm package `animateqr`). Every call
//! returns a Promise; errors reject with a message string.
use animateqr::{
    ArtOptions, Code, ColorMode, EcLevel, EncodeOptions, FinderShape, Fit, GifOptions, GifWriter,
    Limits, LogoOptions, ModuleShape, Picture, PictureCorners, Renderer, Style,
};
use js_sys::Uint8Array;
use serde::Deserialize;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TS_TYPES: &str = r#"
export type Rgba = [number, number, number, number];
export type Options = {
  ecLevel?: "L" | "M" | "Q" | "H"; version?: number; modulePx?: number;
  /** Margin in modules, 0 to 16 (default 4). With less than 4, put the code on a plain light
   * background. */
  quietZone?: number;
  dark?: Rgba; light?: Rgba;
  /** Shape of the modules, or of an art code's dots (default "square"). A round dot covers less than
   * a square one of the same width, so give it a larger dotRatio: 0.62 covers what a square dot
   * does at 0.55. */
  moduleShape?: "square" | "round";
  /** Shape of the three finder patterns in the corners (default "square"): "round" has a disc in the
   * middle, "rounded" a square with round corners. "rounded" also shapes an art code's small
   * alignment patterns. */
  finderShape?: "square" | "round" | "rounded";
  art?: { picture?: Uint8Array; fit?: "contain" | "cover"; contrast?: number; brightness?: number;
    color?: "color" | "mono";
    /** Dot width as a share of the module, 0.2 to 1.0 (default 0.55). Centred; in colour its edge
     * pixels blend with the picture, in mono it rounds to whole pixels. Smaller shows more of the
     * picture; larger scans when small or blurred. */
    dotRatio?: number;
    /** Shape of the picture's corners (default "square"). */
    pictureCorners?: "square" | "rounded" };
  /** A logo in the middle, whole and unblended. The code then has ecLevel "H" unless you set another.
   * Not for GIFs, nor with art.picture. */
  logo?: { picture: Uint8Array;
    /** Side of the square it is fitted into, as a share of the code's: 0.1 to 0.3 (default 0.25). */
    size?: number;
    /** Shape of its corners (default "square"). */
    corners?: "square" | "rounded" };
  limits?: { maxWidth?: number; maxHeight?: number; maxFrames?: number; maxTotalPixels?: number };
  repeat?: number;
  /** Use a smaller palette for GIF output. QR colours stay exact. */
  compactGif?: boolean;
};
export type ScanReport = { passed: boolean; decodedText: string | null; lowContrast: boolean };
export type PreviewScanReport = ScanReport & { failedAtHalfSize: boolean };
export type GifScanReport = PreviewScanReport & { checkedFrames: number };
"#;

/// The JS options object; absent fields keep the core defaults.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Options {
    ec_level: Option<Ec>,
    version: Option<u8>,
    module_px: Option<u32>,
    quiet_zone: Option<u32>,
    dark: Option<[u8; 4]>,
    light: Option<[u8; 4]>,
    module_shape: Option<ShapeOption>,
    finder_shape: Option<FinderOption>,
    // Option so an explicit `undefined`/`null` means "defaults" too
    art: Option<Art>,
    logo: Option<Logo>,
    limits: Option<LimitOptions>,
    repeat: Option<u16>,
    compact_gif: Option<bool>,
}

#[derive(Deserialize)]
enum Ec {
    L,
    M,
    Q,
    H,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Art {
    #[serde(with = "serde_bytes")]
    picture: Option<Vec<u8>>,
    fit: Option<FitOption>,
    contrast: Option<f32>,
    brightness: Option<f32>,
    color: Option<ColorOption>,
    dot_ratio: Option<f32>,
    picture_corners: Option<CornersOption>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Logo {
    #[serde(with = "serde_bytes")]
    picture: Vec<u8>,
    size: Option<f32>,
    corners: Option<CornersOption>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum FitOption {
    Contain,
    Cover,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ColorOption {
    Color,
    Mono,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ShapeOption {
    Square,
    Round,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum FinderOption {
    Square,
    Round,
    Rounded,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum CornersOption {
    Square,
    Rounded,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct LimitOptions {
    max_width: Option<u32>,
    max_height: Option<u32>,
    max_frames: Option<u32>,
    max_total_pixels: Option<u64>,
}

/// Everything a call needs, built from the JS options.
struct Parsed {
    code: Code,
    style: Style,
    art: ArtOptions,
    limits: Limits,
    repeat: Option<u16>,
    compact_gif: bool,
    picture: Option<Vec<u8>>,
    logo: Option<(Vec<u8>, LogoOptions)>,
}

fn err(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}

// Arguments arrive as JsValue and are checked here, inside the async body,
// so a wrong type rejects the Promise. Typed parameters would be converted
// by the generated glue, which throws or never settles on bad input.
fn string_arg(v: &JsValue, name: &str) -> Result<String, JsValue> {
    v.as_string()
        .ok_or_else(|| err(format!("invalid argument: {name} must be a string")))
}

/// Bytes from a Uint8Array, or a Uint8ClampedArray such as `ImageData.data`.
fn bytes_arg(v: &JsValue, name: &str) -> Result<Vec<u8>, JsValue> {
    if let Some(a) = v.dyn_ref::<Uint8Array>() {
        return Ok(a.to_vec());
    }
    if let Some(a) = v.dyn_ref::<js_sys::Uint8ClampedArray>() {
        return Ok(a.to_vec());
    }
    Err(err(format!(
        "invalid argument: {name} must be a Uint8Array"
    )))
}

fn parse(text: &str, options: JsValue) -> Result<Parsed, JsValue> {
    let o: Options = if options.is_undefined() || options.is_null() {
        Options::default()
    } else {
        serde_path_to_error::deserialize(serde_wasm_bindgen::Deserializer::from(options)).map_err(
            |e| {
                // the inner message is a JS Error rendered as "Error: ..."
                let msg = e.inner().to_string();
                let msg = msg.trim_start_matches("Error: ");
                err(format!("invalid option: {}: {msg}", e.path()))
            },
        )?
    };
    let mut encode = match o.logo {
        Some(_) => EncodeOptions::for_logo(),
        None => EncodeOptions::default(),
    };
    if let Some(ec) = o.ec_level {
        encode.ec_level = match ec {
            Ec::L => EcLevel::L,
            Ec::M => EcLevel::M,
            Ec::Q => EcLevel::Q,
            Ec::H => EcLevel::H,
        };
    }
    encode.version = o.version;
    let mut style = Style::default();
    style.module_px = o.module_px.unwrap_or(style.module_px);
    style.quiet_zone = o.quiet_zone.unwrap_or(style.quiet_zone);
    style.dark = o.dark.unwrap_or(style.dark);
    style.light = o.light.unwrap_or(style.light);
    if let Some(shape) = o.module_shape {
        style.module_shape = match shape {
            ShapeOption::Square => ModuleShape::Square,
            ShapeOption::Round => ModuleShape::Round,
        };
    }
    if let Some(shape) = o.finder_shape {
        style.finder_shape = match shape {
            FinderOption::Square => FinderShape::Square,
            FinderOption::Round => FinderShape::Round,
            FinderOption::Rounded => FinderShape::Rounded,
        };
    }
    let (oa, ol) = (o.art.unwrap_or_default(), o.limits.unwrap_or_default());
    let mut art = ArtOptions::default();
    if let Some(fit) = oa.fit {
        art.fit = match fit {
            FitOption::Contain => Fit::Contain,
            FitOption::Cover => Fit::Cover,
        };
    }
    if let Some(color) = oa.color {
        art.color = match color {
            ColorOption::Color => ColorMode::Color,
            ColorOption::Mono => ColorMode::Mono,
        };
    }
    art.contrast = oa.contrast.unwrap_or(art.contrast);
    art.brightness = oa.brightness.unwrap_or(art.brightness);
    art.dot_ratio = oa.dot_ratio.unwrap_or(art.dot_ratio);
    let corners = |c: CornersOption| match c {
        CornersOption::Square => PictureCorners::Square,
        CornersOption::Rounded => PictureCorners::Rounded,
    };
    art.picture_corners = oa.picture_corners.map_or(art.picture_corners, corners);
    if o.logo.is_some() && oa.picture.is_some() {
        return Err(err(
            "invalid option: logo and art.picture can't be used together",
        ));
    }
    let logo = o.logo.map(|l| {
        let mut options = LogoOptions::default();
        options.size = l.size.unwrap_or(options.size);
        options.corners = l.corners.map_or(options.corners, corners);
        (l.picture, options)
    });
    let mut limits = Limits::default();
    limits.max_width = ol.max_width.unwrap_or(limits.max_width);
    limits.max_height = ol.max_height.unwrap_or(limits.max_height);
    limits.max_frames = ol.max_frames.unwrap_or(limits.max_frames);
    limits.max_total_pixels = ol.max_total_pixels.unwrap_or(limits.max_total_pixels);
    Ok(Parsed {
        code: Code::encode(text, &encode).map_err(err)?,
        style,
        art,
        limits,
        repeat: o.repeat,
        compact_gif: o.compact_gif.unwrap_or_default(),
        picture: oa.picture,
        logo,
    })
}

impl Parsed {
    fn decode(&self, bytes: &[u8]) -> Result<Picture, JsValue> {
        Picture::decode(bytes, &self.limits).map_err(err)
    }

    /// Refuses a logo, which a GIF's moving picture leaves no place for.
    fn without_logo(self) -> Result<Self, JsValue> {
        match self.logo {
            Some(_) => Err(err("invalid option: logo can't be used for a GIF")),
            None => Ok(self),
        }
    }

    fn gif_options(&self) -> GifOptions {
        let mut g = GifOptions::default();
        g.repeat = self.repeat;
        g.compact = self.compact_gif;
        g.limits = self.limits;
        g
    }
}

/// Renders a PNG or JPEG (an art code if `options.art.picture` is set, one with a
/// logo if `options.logo` is).
/// `jpegQuality` is 1..=100, default 90.
#[wasm_bindgen]
pub async fn generate(
    #[wasm_bindgen(unchecked_param_type = "string")] text: JsValue,
    #[wasm_bindgen(unchecked_param_type = "Options")] options: JsValue,
    #[wasm_bindgen(unchecked_param_type = "\"png\" | \"jpeg\"")] format: JsValue,
    #[wasm_bindgen(js_name = "jpegQuality")] jpeg_quality: Option<u32>,
) -> Result<Uint8Array, JsValue> {
    let (text, format) = (string_arg(&text, "text")?, string_arg(&format, "format")?);
    let p = parse(&text, options)?;
    let renderer = Renderer::cpu();
    let image = match (&p.logo, &p.picture) {
        (Some((logo, o)), _) => renderer.render_logo(&p.code, &p.style, &p.decode(logo)?, o),
        (_, Some(pic)) => renderer.render_art(&p.code, &p.style, &p.decode(pic)?, &p.art),
        _ => renderer.render(&p.code, &p.style),
    }
    .map_err(err)?;
    let bytes = match format.as_str() {
        "png" => animateqr::png(&image),
        // out-of-range values become 0, which the core rejects by name
        "jpeg" => animateqr::jpeg(
            &image,
            u8::try_from(jpeg_quality.unwrap_or(90)).unwrap_or(0),
        ),
        _ => return Err(err(r#"invalid option: format must be "png" or "jpeg""#)),
    }
    .map_err(err)?;
    Ok(bytes.as_slice().into())
}

/// Renders an SVG (an art code if `options.art.picture` is set, one with a logo if
/// `options.logo` is).
#[wasm_bindgen(js_name = "generateSvg")]
pub async fn generate_svg(
    #[wasm_bindgen(unchecked_param_type = "string")] text: JsValue,
    #[wasm_bindgen(unchecked_param_type = "Options")] options: JsValue,
) -> Result<String, JsValue> {
    let p = parse(&string_arg(&text, "text")?, options)?;
    match (&p.logo, &p.picture) {
        (Some((logo, o)), _) => animateqr::svg_logo(&p.code, &p.style, &p.decode(logo)?, o),
        (_, Some(pic)) => animateqr::svg_art(&p.code, &p.style, &p.decode(pic)?, &p.art),
        _ => animateqr::svg(&p.code, &p.style),
    }
    .map_err(err)
}

/// Blends every frame of `gif` into an art code and returns the new GIF.
#[wasm_bindgen(js_name = "generateGif")]
pub async fn generate_gif(
    #[wasm_bindgen(unchecked_param_type = "string")] text: JsValue,
    #[wasm_bindgen(unchecked_param_type = "Options")] options: JsValue,
    #[wasm_bindgen(unchecked_param_type = "Uint8Array")] gif: JsValue,
) -> Result<Uint8Array, JsValue> {
    let gif = bytes_arg(&gif, "gif")?;
    let p = parse(&string_arg(&text, "text")?, options)?.without_logo()?;
    let out = animateqr::gif_from_gif(
        &Renderer::cpu(),
        &p.code,
        &p.style,
        &p.art,
        &gif,
        &p.gif_options(),
    )
    .map_err(err)?;
    Ok(out.as_slice().into())
}

/// Fit a generated animation to a byte budget while keeping its duration.
#[wasm_bindgen(js_name = "fitGif")]
pub async fn fit_gif(
    #[wasm_bindgen(unchecked_param_type = "Uint8Array")] gif: JsValue,
    #[wasm_bindgen(js_name = "maxBytes")] max_bytes: u32,
) -> Result<Uint8Array, JsValue> {
    let bytes = bytes_arg(&gif, "gif")?;
    let out = animateqr::fit_gif(&bytes, max_bytes as usize).map_err(err)?;
    Ok(out.as_slice().into())
}

/// Builds an animated art code from frames pushed one at a time (e.g. from
/// a video). `options.art.picture` is ignored: each frame is the picture.
#[wasm_bindgen]
pub struct GifBuilder {
    // async exports can only borrow &self, so the writer sits in a RefCell;
    // `finish` takes it out, after which every call rejects.
    writer: RefCell<Option<GifWriter<Vec<u8>>>>,
    limits: Limits,
}

#[wasm_bindgen]
impl GifBuilder {
    pub async fn create(
        #[wasm_bindgen(unchecked_param_type = "string")] text: JsValue,
        #[wasm_bindgen(unchecked_param_type = "Options")] options: JsValue,
    ) -> Result<GifBuilder, JsValue> {
        let p = parse(&string_arg(&text, "text")?, options)?.without_logo()?;
        let writer = Renderer::cpu()
            .gif_writer(&p.code, &p.style, &p.art, Vec::new(), &p.gif_options())
            .map_err(err)?;
        Ok(GifBuilder {
            writer: RefCell::new(Some(writer)),
            limits: p.limits,
        })
    }

    /// Adds one RGBA frame (same layout as `ImageData.data`).
    #[wasm_bindgen(js_name = "pushFrame")]
    pub async fn push_frame(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Uint8Array | Uint8ClampedArray")] rgba: JsValue,
        width: u32,
        height: u32,
        #[wasm_bindgen(js_name = "delayMs")] delay_ms: u32,
    ) -> Result<(), JsValue> {
        let picture = Picture::from_rgba(width, height, bytes_arg(&rgba, "rgba")?, &self.limits)
            .map_err(err)?;
        self.writer
            .borrow_mut()
            .as_mut()
            .ok_or_else(finished)?
            .push_frame(&picture, delay_ms)
            .map_err(err)
    }

    /// Writes the GIF trailer and returns the file.
    pub async fn finish(&self) -> Result<Uint8Array, JsValue> {
        let writer = self.writer.borrow_mut().take().ok_or_else(finished)?;
        Ok(writer.finish().map_err(err)?.as_slice().into())
    }
}

fn finished() -> JsValue {
    err("GifBuilder is already finished")
}

/// Decodes a PNG/JPEG/WebP image or a GIF's first frame and reports whether its QR code reads
/// back as `expectedText`: `{ passed, decodedText, lowContrast }`, where
/// `decodedText` is null when nothing decoded and `lowContrast` says the check
/// failed on a code whose colours are too close in brightness.
#[cfg(feature = "scan-check")]
#[wasm_bindgen(unchecked_return_type = "ScanReport")]
pub async fn check(
    #[wasm_bindgen(unchecked_param_type = "Uint8Array")] image: JsValue,
    #[wasm_bindgen(js_name = "expectedText", unchecked_param_type = "string")]
    expected_text: JsValue,
) -> Result<JsValue, JsValue> {
    let image = bytes_arg(&image, "image")?;
    let expected_text = string_arg(&expected_text, "expectedText")?;
    // our own codes can be larger than the default picture limits
    let picture = Picture::decode(&image, &Limits::for_check()).map_err(err)?;
    let report = animateqr::check(picture.as_image(), &expected_text);
    Ok(scan_report(report)?.into())
}

/// Test the current preview before the entire animation is ready.
#[cfg(feature = "scan-check")]
#[wasm_bindgen(js_name = "checkPreview", unchecked_return_type = "PreviewScanReport")]
pub async fn check_preview(
    #[wasm_bindgen(unchecked_param_type = "Uint8Array")] image: JsValue,
    #[wasm_bindgen(js_name = "expectedText", unchecked_param_type = "string")]
    expected_text: JsValue,
) -> Result<JsValue, JsValue> {
    let bytes = bytes_arg(&image, "image")?;
    let text = string_arg(&expected_text, "expectedText")?;
    let frame = Picture::decode(&bytes, &Limits::for_check()).map_err(err)?;
    let (scan, half) = animateqr::check_preview(frame.as_image(), &text);
    let out = scan_report(scan)?;
    js_sys::Reflect::set(&out, &"failedAtHalfSize".into(), &half.into())?;
    Ok(out.into())
}

/// Checks a GIF at full and half size. `checkedFrames` is the frame count
/// on success or the first failing frame number (starting at 1).
#[cfg(feature = "scan-check")]
#[wasm_bindgen(js_name = "checkGif", unchecked_return_type = "GifScanReport")]
pub async fn check_gif(
    #[wasm_bindgen(unchecked_param_type = "Uint8Array")] gif: JsValue,
    #[wasm_bindgen(js_name = "expectedText", unchecked_param_type = "string")]
    expected_text: JsValue,
) -> Result<JsValue, JsValue> {
    let bytes = bytes_arg(&gif, "gif")?;
    let text = string_arg(&expected_text, "expectedText")?;
    let report = animateqr::check_gif(&bytes, &text).map_err(err)?;
    let out = scan_report(report.scan)?;
    js_sys::Reflect::set(&out, &"checkedFrames".into(), &report.checked_frames.into())?;
    js_sys::Reflect::set(
        &out,
        &"failedAtHalfSize".into(),
        &report.failed_at_half_size.into(),
    )?;
    Ok(out.into())
}

#[cfg(feature = "scan-check")]
fn scan_report(report: animateqr::ScanReport) -> Result<js_sys::Object, JsValue> {
    let out = js_sys::Object::new();
    js_sys::Reflect::set(&out, &"passed".into(), &report.passed.into())?;
    let text = report.decoded_text.map_or(JsValue::NULL, JsValue::from);
    js_sys::Reflect::set(&out, &"decodedText".into(), &text)?;
    js_sys::Reflect::set(&out, &"lowContrast".into(), &report.low_contrast.into())?;
    Ok(out)
}
