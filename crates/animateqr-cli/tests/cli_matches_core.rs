//! The CLI must write exactly the bytes the core library returns for the same
//! options, and every flag must reach the core.
//!
//! Expected bytes come from calling the core API directly with option structs
//! filled in by hand (hex colours decoded by hand in the comments), never by
//! parsing the strings the CLI receives.
use animateqr::{
    ArtOptions, Code, ColorMode, EcLevel, EncodeOptions, FinderShape, Fit, GifOptions, Limits,
    LogoOptions, ModuleShape, Picture, PictureCorners, Renderer, Style, gif_from_gif, jpeg, png,
    svg, svg_art, svg_logo,
};
use assert_cmd::Command;
use std::collections::HashMap;
use std::sync::OnceLock;

const TEXT: &str = "hello";

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Basic,
    Logo,
    Art,
    Video,
}

/// The core options one CLI invocation stands for.
struct Expect {
    enc: EncodeOptions,
    style: Style,
    art: ArtOptions,
    logo: LogoOptions,
    /// The CLI's documented default (`--help` shows `[default: 90]`).
    jpeg_quality: u8,
}

struct Case {
    name: &'static str,
    mode: Mode,
    ext: &'static str,
    args: &'static [&'static str],
    /// A case without the flag(s) under test; the outputs must differ.
    base: Option<&'static str>,
    expect: Expect,
}

fn case(
    name: &'static str,
    mode: Mode,
    ext: &'static str,
    args: &'static [&'static str],
    base: Option<&'static str>,
    set: impl FnOnce(&mut Expect),
) -> Case {
    let mut expect = Expect {
        enc: match mode {
            Mode::Logo => EncodeOptions::for_logo(),
            _ => EncodeOptions::default(),
        },
        style: Style::default(),
        art: ArtOptions::default(),
        logo: LogoOptions::default(),
        jpeg_quality: 90,
    };
    set(&mut expect);
    Case {
        name,
        mode,
        ext,
        args,
        base,
        expect,
    }
}

fn cases() -> Vec<Case> {
    use Mode::*;
    let none = |_: &mut Expect| {};
    vec![
        case("basic_png", Basic, "png", &[], None, none),
        case("basic_jpg", Basic, "jpg", &[], None, none),
        case("basic_jpeg_ext", Basic, "jpeg", &[], None, none),
        case("basic_svg", Basic, "svg", &[], None, none),
        case(
            "ec_l",
            Basic,
            "png",
            &["--ec", "L"],
            Some("basic_png"),
            |e| e.enc.ec_level = EcLevel::L,
        ),
        case("ec_m", Basic, "png", &["--ec", "M"], None, |e| {
            e.enc.ec_level = EcLevel::M
        }),
        // lower case is accepted too
        case(
            "ec_q",
            Basic,
            "png",
            &["--ec", "q"],
            Some("basic_png"),
            |e| e.enc.ec_level = EcLevel::Q,
        ),
        case(
            "ec_h",
            Basic,
            "png",
            &["--ec", "H"],
            Some("basic_png"),
            |e| e.enc.ec_level = EcLevel::H,
        ),
        // "hello" fits version 1, so 3 is a real change
        case(
            "qr_version",
            Basic,
            "png",
            &["--qr-version", "3"],
            Some("basic_png"),
            |e| e.enc.version = Some(3),
        ),
        case(
            "module_px",
            Basic,
            "png",
            &["--module-px", "5"],
            Some("basic_png"),
            |e| e.style.module_px = 5,
        ),
        case(
            "quiet_zone",
            Basic,
            "png",
            &["--quiet-zone", "9"],
            Some("basic_png"),
            |e| e.style.quiet_zone = 9,
        ),
        case(
            "no_margin",
            Basic,
            "png",
            &["--quiet-zone", "0"],
            Some("basic_png"),
            |e| e.style.quiet_zone = 0,
        ),
        case("logo_png", Logo, "png", &[], Some("basic_png"), none),
        case("logo_svg", Logo, "svg", &[], Some("basic_svg"), none),
        case("logo_jpg", Logo, "jpg", &[], Some("basic_jpg"), none),
        case(
            "logo_size",
            Logo,
            "png",
            &["--size", "0.18"],
            Some("logo_png"),
            |e| e.logo.size = 0.18,
        ),
        case(
            "logo_corners",
            Logo,
            "svg",
            &["--corners", "rounded"],
            Some("logo_svg"),
            |e| e.logo.corners = PictureCorners::Rounded,
        ),
        case(
            "logo_style",
            Logo,
            "png",
            &[
                "--size",
                "0.2",
                "--ec",
                "Q",
                "--qr-version",
                "5",
                "--module-shape",
                "round",
                "--finder-shape",
                "rounded",
            ],
            Some("logo_png"),
            |e| {
                (e.enc.ec_level, e.enc.version) = (EcLevel::Q, Some(5));
                e.logo.size = 0.2;
                (e.style.module_shape, e.style.finder_shape) =
                    (ModuleShape::Round, FinderShape::Rounded);
            },
        ),
        // 0x20 = 32, 0x30 = 48, 0x40 = 64; six digits mean opaque
        case(
            "dark",
            Basic,
            "png",
            &["--dark", "203040"],
            Some("basic_png"),
            |e| e.style.dark = [32, 48, 64, 255],
        ),
        // same colour as "dark", alpha 0xc0 = 192
        case(
            "dark_alpha",
            Basic,
            "png",
            &["--dark", "203040c0"],
            Some("dark"),
            |e| e.style.dark = [32, 48, 64, 192],
        ),
        // 0xf0 = 240, 0xe8 = 232, 0xd0 = 208
        case(
            "light",
            Basic,
            "png",
            &["--light", "f0e8d0"],
            Some("basic_png"),
            |e| e.style.light = [240, 232, 208, 255],
        ),
        // fully transparent background
        case(
            "light_alpha",
            Basic,
            "png",
            &["--light", "ffffff00"],
            Some("basic_png"),
            |e| e.style.light = [255, 255, 255, 0],
        ),
        case(
            "jpeg_quality",
            Basic,
            "jpg",
            &["--jpeg-quality", "40"],
            Some("basic_jpg"),
            |e| e.jpeg_quality = 40,
        ),
        case(
            "svg_options",
            Basic,
            "svg",
            &["--dark", "203040", "--module-px", "6", "--quiet-zone", "5"],
            Some("basic_svg"),
            |e| {
                e.style.dark = [32, 48, 64, 255];
                e.style.module_px = 6;
                e.style.quiet_zone = 5;
            },
        ),
        case("art_png", Art, "png", &[], Some("basic_png"), none),
        // naming the default explicitly gives the default
        case(
            "art_fit_contain",
            Art,
            "png",
            &["--fit", "contain"],
            None,
            |e| e.art.fit = Fit::Contain,
        ),
        case(
            "art_fit",
            Art,
            "png",
            &["--fit", "cover"],
            Some("art_png"),
            |e| e.art.fit = Fit::Cover,
        ),
        case(
            "art_contrast",
            Art,
            "png",
            &["--contrast", "1.8"],
            Some("art_png"),
            |e| e.art.contrast = 1.8,
        ),
        case(
            "art_brightness",
            Art,
            "png",
            &["--brightness", "0.6"],
            Some("art_png"),
            |e| e.art.brightness = 0.6,
        ),
        case("art_mono", Art, "png", &["--mono"], Some("art_png"), |e| {
            e.art.color = ColorMode::Mono
        }),
        // 0.25 x 8 px = 2 px dots instead of the default 0.55 x 8 = 4.4 px
        case(
            "art_dot_ratio",
            Art,
            "png",
            &["--dot-ratio", "0.25"],
            Some("art_png"),
            |e| e.art.dot_ratio = 0.25,
        ),
        case(
            "module_shape",
            Basic,
            "png",
            &["--module-shape", "round"],
            Some("basic_png"),
            |e| e.style.module_shape = ModuleShape::Round,
        ),
        case(
            "finder_shape",
            Basic,
            "png",
            &["--finder-shape", "round"],
            Some("basic_png"),
            |e| e.style.finder_shape = FinderShape::Round,
        ),
        case(
            "art_finder_shape_rounded",
            Art,
            "png",
            &["--finder-shape", "rounded"],
            Some("art_png"),
            |e| e.style.finder_shape = FinderShape::Rounded,
        ),
        case(
            "art_picture_corners",
            Art,
            "png",
            &["--fit", "cover", "--picture-corners", "rounded"],
            Some("art_fit"),
            |e| {
                e.art.fit = Fit::Cover;
                e.art.picture_corners = PictureCorners::Rounded;
            },
        ),
        case(
            "art_module_shape",
            Art,
            "png",
            &["--module-shape", "round"],
            Some("art_png"),
            |e| e.style.module_shape = ModuleShape::Round,
        ),
        case(
            "art_jpg",
            Art,
            "jpg",
            &["--jpeg-quality", "75", "--light", "f0e8d0"],
            None,
            |e| {
                e.jpeg_quality = 75;
                e.style.light = [240, 232, 208, 255];
            },
        ),
        case(
            "art_svg",
            Art,
            "svg",
            &["--fit", "cover", "--mono", "--dot-ratio", "1.0"],
            None,
            |e| {
                e.art.fit = Fit::Cover;
                e.art.color = ColorMode::Mono;
                e.art.dot_ratio = 1.0;
            },
        ),
        case("video", Video, "gif", &[], None, none),
        case(
            "video_art",
            Video,
            "gif",
            &[
                "--fit",
                "cover",
                "--contrast",
                "1.5",
                "--brightness",
                "0.8",
                "--dot-ratio",
                "0.75",
            ],
            Some("video"),
            |e| {
                e.art.fit = Fit::Cover;
                e.art.contrast = 1.5;
                e.art.brightness = 0.8;
                e.art.dot_ratio = 0.75;
            },
        ),
        case(
            "video_style",
            Video,
            "gif",
            &[
                "--mono",
                "--dark",
                "301010",
                "--ec",
                "H",
                "--module-px",
                "9",
                "--quiet-zone",
                "5",
            ],
            Some("video"),
            |e| {
                e.art.color = ColorMode::Mono;
                // 0x30 = 48, 0x10 = 16
                e.style.dark = [48, 16, 16, 255];
                e.enc.ec_level = EcLevel::H;
                e.style.module_px = 9;
                e.style.quiet_zone = 5;
            },
        ),
    ]
}

/// A 64 x 48 colour gradient: not square (so contain and cover differ) and
/// full of mid-tones (so contrast and brightness change it).
fn picture_png() -> Vec<u8> {
    let img = image::RgbaImage::from_fn(64, 48, |x, y| {
        image::Rgba([(x * 4) as u8, (y * 5) as u8, (60 + x + y) as u8, 255])
    });
    let mut out = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

/// A 40 x 30 two-frame GIF with a 256-colour gradient palette.
fn input_gif() -> Vec<u8> {
    let palette: Vec<u8> = (0..=255u8).flat_map(|i| [i, 255 - i, i / 2]).collect();
    let mut out = Vec::new();
    let mut e = gif::Encoder::new(&mut out, 40, 30, &palette).unwrap();
    for k in 0..2u32 {
        let px: Vec<u8> = (0..30u32)
            .flat_map(|y| (0..40u32).map(move |x| ((x * 6 + y * 4 + k * 70) % 256) as u8))
            .collect();
        let mut f = gif::Frame::from_indexed_pixels(40, 30, px, None);
        f.delay = 10;
        e.write_frame(&f).unwrap();
    }
    drop(e);
    out
}

/// What the core returns for `c`, built straight from its option structs.
fn core_bytes(c: &Case, picture: &[u8], gif: &[u8]) -> Vec<u8> {
    let e = &c.expect;
    let code = Code::encode(TEXT, &e.enc).unwrap();
    let r = Renderer::cpu();
    if c.mode == Mode::Video {
        return gif_from_gif(&r, &code, &e.style, &e.art, gif, &GifOptions::default()).unwrap();
    }
    let pic =
        (c.mode != Mode::Basic).then(|| Picture::decode(picture, &Limits::default()).unwrap());
    if c.ext == "svg" {
        return match &pic {
            Some(p) if c.mode == Mode::Logo => svg_logo(&code, &e.style, p, &e.logo),
            Some(p) => svg_art(&code, &e.style, p, &e.art),
            None => svg(&code, &e.style),
        }
        .unwrap()
        .into_bytes();
    }
    let img = match &pic {
        Some(p) if c.mode == Mode::Logo => r.render_logo(&code, &e.style, p, &e.logo),
        Some(p) => r.render_art(&code, &e.style, p, &e.art),
        None => r.render(&code, &e.style),
    }
    .unwrap();
    if c.ext == "png" {
        png(&img).unwrap()
    } else {
        jpeg(&img, e.jpeg_quality).unwrap()
    }
}

/// Runs the CLI once per case (in parallel) and keeps the written files.
fn cli_outputs() -> &'static HashMap<&'static str, Vec<u8>> {
    static OUT: OnceLock<HashMap<&'static str, Vec<u8>>> = OnceLock::new();
    OUT.get_or_init(|| {
        let d = tempfile::tempdir().unwrap();
        let (picture, gif) = (d.path().join("p.png"), d.path().join("in.gif"));
        std::fs::write(&picture, picture_png()).unwrap();
        std::fs::write(&gif, input_gif()).unwrap();
        let cases = cases();
        std::thread::scope(|s| {
            let runs: Vec<_> = cases
                .iter()
                .map(|c| {
                    let out = d.path().join(format!("{}.{}", c.name, c.ext));
                    let mut cmd = Command::cargo_bin("animateqr").unwrap();
                    match c.mode {
                        Mode::Basic => cmd.arg("basic"),
                        Mode::Logo => cmd.arg("logo").arg("--picture").arg(&picture),
                        Mode::Art => cmd.arg("art").arg("--picture").arg(&picture),
                        Mode::Video => cmd.arg("video").arg("--gif").arg(&gif),
                    };
                    cmd.arg(TEXT)
                        .args(c.args)
                        .arg("--no-check")
                        .arg("-o")
                        .arg(&out);
                    (
                        c.name,
                        s.spawn(move || {
                            cmd.assert().success();
                            std::fs::read(&out).unwrap()
                        }),
                    )
                })
                .collect();
            runs.into_iter()
                .map(|(name, h)| (name, h.join().unwrap()))
                .collect()
        })
    })
}

// For every flag combination tested, the file the CLI writes is byte for byte the file the core library makes.
#[test]
fn cli_output_is_byte_identical_to_core() {
    let (picture, gif) = (picture_png(), input_gif());
    let outputs = cli_outputs();
    let mismatched: Vec<_> = cases()
        .iter()
        .filter(|c| outputs[c.name] != core_bytes(c, &picture, &gif))
        .map(|c| c.name)
        .collect();
    assert!(
        mismatched.is_empty(),
        "CLI differs from core: {mismatched:?}"
    );
}

// Every flag changes the CLI's output compared with leaving it out, so a flag the CLI silently ignores is caught.
#[test]
fn every_flag_changes_the_output() {
    let outputs = cli_outputs();
    let ignored: Vec<_> = cases()
        .iter()
        .filter_map(|c| Some((c.name, c.base?)))
        .filter(|(name, base)| outputs[name] == outputs[base])
        .collect();
    assert!(ignored.is_empty(), "flag had no effect: {ignored:?}");
}
