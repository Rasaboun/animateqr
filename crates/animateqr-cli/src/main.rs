//! `animateqr`: write basic, art and animated QR codes, then check they scan.
use animateqr::{
    ArtOptions, Code, ColorMode, EcLevel, EncodeOptions, Error, FinderShape, Fit, GifFrames,
    GifOptions, Limits, LogoOptions, ModuleShape, Picture, PictureCorners, Renderer, Rgba,
    ScanReport, Style, check, gif_from_gif, jpeg, png, svg, svg_art, svg_logo,
};
use clap::{Args, Parser, Subcommand};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// QR codes that scan: basic, with a logo, art (a picture blended in) and animated.
/// Every written code is checked: exit 2 means the file was written but does not scan.
#[derive(Parser)]
#[command(name = "animateqr", version)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// A plain QR code (.png, .jpg, .jpeg or .svg).
    Basic(Common),
    /// A QR code with a logo in the middle, whole and unblended (.png, .jpg, .jpeg or .svg). Its
    /// error-correction level is H unless --ec is given.
    Logo {
        #[command(flatten)]
        common: Common,
        /// Picture to put in the middle (PNG, JPEG, GIF or WebP).
        #[arg(long)]
        picture: PathBuf,
        #[command(flatten)]
        logo: LogoArgs,
    },
    /// A QR code with a picture blended in (.png, .jpg, .jpeg or .svg).
    Art {
        #[command(flatten)]
        common: Common,
        /// Picture to blend in (PNG, JPEG, GIF or WebP).
        #[arg(long)]
        picture: PathBuf,
        #[command(flatten)]
        art: ArtArgs,
    },
    /// An animated art QR code made from every frame of a GIF (.gif).
    Video {
        #[command(flatten)]
        common: Common,
        /// Animated GIF whose frames are blended in.
        #[arg(long)]
        gif: PathBuf,
        #[command(flatten)]
        art: ArtArgs,
    },
    /// Checks that an image (every frame of a GIF) scans as TEXT.
    Check {
        /// PNG, JPEG, GIF or WebP file.
        image: PathBuf,
        /// Text the code must read as.
        text: String,
    },
}

#[derive(Args)]
struct Common {
    /// Text to encode.
    text: String,
    /// Output file; its extension picks the format.
    #[arg(short, long)]
    output: PathBuf,
    /// Error-correction level: L, M, Q or H.
    #[arg(long, value_parser = parse_ec)]
    ec: Option<EcLevel>,
    /// QR version 1-40 (default: the smallest that fits).
    #[arg(long)]
    qr_version: Option<u8>,
    /// Pixels per module, 4-32.
    #[arg(long)]
    module_px: Option<u32>,
    /// Margin in modules, 0-16 (default 4). With less than 4, put the code on a plain light
    /// background
    #[arg(long)]
    quiet_zone: Option<u32>,
    /// Dark colour, RRGGBB or RRGGBBAA.
    #[arg(long, value_parser = parse_color)]
    dark: Option<Rgba>,
    /// Light colour, RRGGBB or RRGGBBAA.
    #[arg(long, value_parser = parse_color)]
    light: Option<Rgba>,
    /// Shape of the modules, or of an art code's dots: square (the default) or round. Round dots
    /// cover less, so give them a larger --dot-ratio: 0.62 covers what a square dot does at 0.55
    #[arg(long, value_parser = parse_shape)]
    module_shape: Option<ModuleShape>,
    /// Shape of the three corner patterns: square (the default), round (a disc in the middle) or
    /// rounded (a square with round corners in the middle; also rounds an art code's small ones)
    #[arg(long, value_parser = parse_finder_shape)]
    finder_shape: Option<FinderShape>,
    /// JPEG quality, 1-100.
    #[arg(long, default_value_t = 90)]
    jpeg_quality: u8,
    /// Skip the scan check.
    #[arg(long)]
    no_check: bool,
}

#[derive(Args)]
struct LogoArgs {
    /// Side of the square the logo is fitted into, as a share of the code's, 0.1-0.3 (default 0.25)
    #[arg(long)]
    size: Option<f32>,
    /// Shape of the logo's corners: square (the default) or rounded
    #[arg(long, value_parser = parse_corners)]
    corners: Option<PictureCorners>,
}

#[derive(Args, Default)]
struct ArtArgs {
    /// How the picture fills the code: contain or cover.
    #[arg(long, value_parser = parse_fit)]
    fit: Option<Fit>,
    /// 1.0 = unchanged, 0.0-4.0.
    #[arg(long)]
    contrast: Option<f32>,
    /// 1.0 = unchanged, 0.0-4.0.
    #[arg(long)]
    brightness: Option<f32>,
    /// Turn the picture into the code's two colours.
    #[arg(long)]
    mono: bool,
    /// Dot width as a share of the module, 0.2-1.0 (default 0.55). Centred; in colour its edge
    /// pixels blend with the picture, in mono it rounds to whole pixels. Smaller shows more
    /// picture; larger scans when small or blurred
    #[arg(long)]
    dot_ratio: Option<f32>,
    /// Shape of the picture's corners: square (the default) or rounded
    #[arg(long, value_parser = parse_corners)]
    picture_corners: Option<PictureCorners>,
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            let _ = e.print();
            // Usage errors exit 1 (clap's own code is 2, which here means "does not scan").
            return ExitCode::from(if e.use_stderr() { 1 } else { 0 });
        }
    };
    match run(cli.cmd) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}

fn run(cmd: Cmd) -> Result<ExitCode, String> {
    let mut logo = None;
    let (common, picture, gif, art) = match cmd {
        Cmd::Check { image, text } => {
            let failed = scan_failures(&read(&image)?, &text, &code_limits())?;
            return Ok(verdict(&image, &failed));
        }
        Cmd::Basic(common) => (common, None, None, ArtArgs::default()),
        Cmd::Logo {
            common,
            picture,
            logo: args,
        } => {
            let mut o = LogoOptions::default();
            o.size = args.size.unwrap_or(o.size);
            o.corners = args.corners.unwrap_or(o.corners);
            logo = Some(o);
            (common, Some(picture), None, ArtArgs::default())
        }
        Cmd::Art {
            common,
            picture,
            art,
        } => (common, Some(picture), None, art),
        Cmd::Video { common, gif, art } => (common, None, Some(gif), art),
    };
    let ext = common
        .output
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match (ext.as_str(), gif.is_some()) {
        ("png" | "jpg" | "jpeg" | "svg", false) | ("gif", true) => {}
        (_, false) => return Err("output must end in .png, .jpg, .jpeg or .svg".into()),
        (_, true) => return Err("video output must end in .gif".into()),
    }

    let mut enc = match logo {
        Some(_) => EncodeOptions::for_logo(),
        None => EncodeOptions::default(),
    };
    enc.ec_level = common.ec.unwrap_or(enc.ec_level);
    enc.version = common.qr_version;
    let code = Code::encode(&common.text, &enc).map_err(msg)?;
    let mut style = Style::default();
    style.dark = common.dark.unwrap_or(style.dark);
    style.light = common.light.unwrap_or(style.light);
    style.module_px = common.module_px.unwrap_or(style.module_px);
    style.quiet_zone = common.quiet_zone.unwrap_or(style.quiet_zone);
    style.module_shape = common.module_shape.unwrap_or(style.module_shape);
    style.finder_shape = common.finder_shape.unwrap_or(style.finder_shape);
    let mut opts = ArtOptions::default();
    opts.fit = art.fit.unwrap_or(opts.fit);
    opts.contrast = art.contrast.unwrap_or(opts.contrast);
    opts.brightness = art.brightness.unwrap_or(opts.brightness);
    opts.dot_ratio = art.dot_ratio.unwrap_or(opts.dot_ratio);
    opts.picture_corners = art.picture_corners.unwrap_or(opts.picture_corners);
    if art.mono {
        opts.color = ColorMode::Mono;
    }

    let renderer = Renderer::cpu();
    let picture = match &picture {
        Some(p) => Some(Picture::decode(&read(p)?, &Limits::default()).map_err(msg)?),
        None => None,
    };
    let raster = || match (&picture, &logo) {
        (Some(p), Some(o)) => renderer.render_logo(&code, &style, p, o),
        (Some(p), None) => renderer.render_art(&code, &style, p, &opts),
        (None, _) => renderer.render(&code, &style),
    };
    // An SVG cannot be read back without a rasteriser, so the raster render
    // made with the same options is checked instead.
    let mut svg_raster = None;
    let bytes = match (ext.as_str(), &gif) {
        (_, Some(g)) => gif_from_gif(
            &renderer,
            &code,
            &style,
            &opts,
            &read(g)?,
            &GifOptions::default(),
        ),
        ("svg", _) => {
            svg_raster = Some(raster().map_err(msg)?);
            match (&picture, &logo) {
                (Some(p), Some(o)) => svg_logo(&code, &style, p, o),
                (Some(p), None) => svg_art(&code, &style, p, &opts),
                (None, _) => svg(&code, &style),
            }
            .map(String::into_bytes)
        }
        ("png", _) => raster().and_then(|i| png(&i)),
        _ => raster().and_then(|i| jpeg(&i, common.jpeg_quality)),
    }
    .map_err(msg)?;
    std::fs::write(&common.output, &bytes)
        .map_err(|e| format!("cannot write {}: {e}", common.output.display()))?;

    if common.no_check {
        return Ok(ExitCode::SUCCESS);
    }
    let failed = match svg_raster {
        Some(img) => Vec::from_iter(failure(
            check(&img, &common.text),
            "raster render of the SVG",
        )),
        None => scan_failures(&bytes, &common.text, &own_output_limits())?,
    };
    Ok(verdict(&common.output, &failed))
}

/// Exit 0 when nothing failed, else a warning naming what failed and exit 2.
fn verdict(path: &Path, failed: &[String]) -> ExitCode {
    if failed.is_empty() {
        return ExitCode::SUCCESS;
    }
    let path = path.display();
    eprintln!(
        "warning: {path} does not scan as the given text: {}",
        failed.join("; ")
    );
    ExitCode::from(2)
}

/// What in `bytes` (an image file; every frame of a GIF) does not scan as `text`.
fn scan_failures(bytes: &[u8], text: &str, limits: &Limits) -> Result<Vec<String>, String> {
    if bytes.starts_with(b"GIF8") {
        let mut failed = Vec::new();
        for (i, frame) in GifFrames::new(bytes, limits).map_err(msg)?.enumerate() {
            let (picture, _) = frame.map_err(msg)?;
            let label = format!("frame {}", i + 1);
            failed.extend(failure(check(picture.as_image(), text), &label));
        }
        return Ok(failed);
    }
    let picture = Picture::decode(bytes, limits).map_err(msg)?;
    Ok(Vec::from_iter(failure(
        check(picture.as_image(), text),
        "image",
    )))
}

fn failure(report: ScanReport, what: &str) -> Option<String> {
    match (report.passed, report.decoded_text) {
        (true, _) => None,
        (false, Some(t)) => Some(format!("{what} reads as {t:?}")),
        (false, None) if report.low_contrast => Some(format!(
            "{what} has a code, but its colours are too close in brightness for many \
             scanners: move the dark and light colours further apart in brightness"
        )),
        (false, None) => Some(format!("{what} has no readable code")),
    }
}

/// Default input limits, widened to the largest code this tool writes:
/// version 40 (177 modules) with 16-module margins at 32 px per module.
fn code_limits() -> Limits {
    Limits::for_check()
}

/// Limits for reading back our own output: a long animation can pass the
/// default frame and total-pixel caps even when its input did not.
fn own_output_limits() -> Limits {
    let mut l = code_limits();
    l.max_frames = u32::MAX;
    l.max_total_pixels = u64::MAX;
    l
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

fn msg(e: Error) -> String {
    e.to_string()
}

fn parse_ec(s: &str) -> Result<EcLevel, String> {
    match s.to_ascii_uppercase().as_str() {
        "L" => Ok(EcLevel::L),
        "M" => Ok(EcLevel::M),
        "Q" => Ok(EcLevel::Q),
        "H" => Ok(EcLevel::H),
        _ => Err("expected L, M, Q or H".into()),
    }
}

fn parse_fit(s: &str) -> Result<Fit, String> {
    match s {
        "contain" => Ok(Fit::Contain),
        "cover" => Ok(Fit::Cover),
        _ => Err("expected contain or cover".into()),
    }
}

fn parse_shape(s: &str) -> Result<ModuleShape, String> {
    match s {
        "square" => Ok(ModuleShape::Square),
        "round" => Ok(ModuleShape::Round),
        _ => Err("expected square or round".into()),
    }
}

fn parse_finder_shape(s: &str) -> Result<FinderShape, String> {
    match s {
        "square" => Ok(FinderShape::Square),
        "round" => Ok(FinderShape::Round),
        "rounded" => Ok(FinderShape::Rounded),
        _ => Err("expected square, round or rounded".into()),
    }
}

fn parse_corners(s: &str) -> Result<PictureCorners, String> {
    match s {
        "square" => Ok(PictureCorners::Square),
        "rounded" => Ok(PictureCorners::Rounded),
        _ => Err("expected square or rounded".into()),
    }
}

fn parse_color(s: &str) -> Result<Rgba, String> {
    if !matches!(s.len(), 6 | 8) || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("expected RRGGBB or RRGGBBAA in hex, got {s:?}"));
    }
    let mut c = [255; 4];
    for (i, v) in c.iter_mut().take(s.len() / 2).enumerate() {
        // Infallible: every byte was checked to be a hex digit.
        *v = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap_or(0);
    }
    Ok(c)
}
