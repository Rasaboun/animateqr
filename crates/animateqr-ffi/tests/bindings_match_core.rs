//! The generated API must give the same bytes as the core library, pass every
//! option and limit through, and report each core error as its matching
//! `AnimateqrError` variant.
//!
//! Expected bytes come from calling the core API directly, with each option
//! set by hand from what the field means.
use animateqr::{
    ArtOptions as CoreArt, Code, ColorMode as CoreColor, EcLevel as CoreEc, EncodeOptions,
    FinderShape as CoreFinder, Fit as CoreFit, GifOptions, Image, Limits as CoreLimits,
    ModuleShape as CoreShape, Picture, PictureCorners as CoreCorners, Renderer, Style,
};
use animateqr_ffi::*;

const TEXT: &str = "hello";
const DELAYS: [u32; 2] = [30, 120];

/// A 64 x 48 colour gradient as PNG: not square (so contain and cover
/// differ) and full of mid-tones (so contrast and brightness change it).
fn picture_png() -> Vec<u8> {
    let px = (0..48u32)
        .flat_map(|y| {
            (0..64u32).flat_map(move |x| [(x * 4) as u8, (y * 5) as u8, (60 + x + y) as u8, 255])
        })
        .collect();
    animateqr::png(&Image::from_rgba(64, 48, px).unwrap()).unwrap()
}

/// Frame `k` of a 40 x 30 RGBA colour gradient.
fn frame(k: u32) -> Vec<u8> {
    (0..30u32)
        .flat_map(|y| {
            (0..40u32).flat_map(move |x| {
                [
                    (x * 6) as u8,
                    (y * 8) as u8,
                    ((x + y + k * 40) % 256) as u8,
                    255,
                ]
            })
        })
        .collect()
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

/// The core options one API call stands for.
struct Expect {
    enc: EncodeOptions,
    style: Style,
    art: CoreArt,
    repeat: Option<u16>,
}

#[derive(Clone, Copy)]
enum Call {
    Png,
    Jpeg(u8),
    Svg,
    /// `generate` / `generate_svg` with `options.art.picture` set.
    ArtPng,
    ArtJpeg(u8),
    ArtSvg,
    /// `generate_gif` on the input GIF.
    GifInput,
    /// `GifWriter` with two pushed frames.
    GifWriter,
}

struct Case {
    name: &'static str,
    call: Call,
    /// A case without the field(s) under test; the outputs must differ.
    base: Option<&'static str>,
    api: fn(&mut Options),
    core: fn(&mut Expect),
}

fn art(o: &mut Options) -> &mut ArtOptions {
    o.art.get_or_insert_with(ArtOptions::default)
}

fn cases() -> Vec<Case> {
    use Call::*;
    let c = |name, call, base, api, core| Case {
        name,
        call,
        base,
        api,
        core,
    };
    vec![
        c("png", Png, None, |_| {}, |_| {}),
        c("jpeg", Jpeg(90), None, |_| {}, |_| {}),
        c("jpeg_quality", Jpeg(40), Some("jpeg"), |_| {}, |_| {}),
        c("svg", Svg, None, |_| {}, |_| {}),
        c(
            "ec_l",
            Png,
            Some("png"),
            |o| o.ec_level = Some(EcLevel::L),
            |e| e.enc.ec_level = CoreEc::L,
        ),
        c(
            "ec_m",
            Png,
            None,
            |o| o.ec_level = Some(EcLevel::M),
            |e| e.enc.ec_level = CoreEc::M,
        ),
        c(
            "ec_q",
            Png,
            Some("png"),
            |o| o.ec_level = Some(EcLevel::Q),
            |e| e.enc.ec_level = CoreEc::Q,
        ),
        c(
            "ec_h",
            Png,
            Some("png"),
            |o| o.ec_level = Some(EcLevel::H),
            |e| e.enc.ec_level = CoreEc::H,
        ),
        // "hello" fits version 1, so 3 is a real change
        c(
            "version",
            Png,
            Some("png"),
            |o| o.version = Some(3),
            |e| e.enc.version = Some(3),
        ),
        c(
            "module_px",
            Png,
            Some("png"),
            |o| o.module_px = Some(5),
            |e| e.style.module_px = 5,
        ),
        c(
            "quiet_zone",
            Png,
            Some("png"),
            |o| o.quiet_zone = Some(9),
            |e| e.style.quiet_zone = 9,
        ),
        c(
            "dark",
            Png,
            Some("png"),
            |o| {
                o.dark = Some(Color {
                    r: 32,
                    g: 48,
                    b: 64,
                    a: 255,
                })
            },
            |e| e.style.dark = [32, 48, 64, 255],
        ),
        c(
            "dark_alpha",
            Png,
            Some("dark"),
            |o| {
                o.dark = Some(Color {
                    r: 32,
                    g: 48,
                    b: 64,
                    a: 192,
                })
            },
            |e| e.style.dark = [32, 48, 64, 192],
        ),
        c(
            "light",
            Png,
            Some("png"),
            |o| {
                o.light = Some(Color {
                    r: 240,
                    g: 232,
                    b: 208,
                    a: 255,
                })
            },
            |e| e.style.light = [240, 232, 208, 255],
        ),
        c(
            "light_alpha",
            Png,
            Some("png"),
            |o| {
                o.light = Some(Color {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 0,
                })
            },
            |e| e.style.light = [255, 255, 255, 0],
        ),
        c(
            "svg_style",
            Svg,
            Some("svg"),
            |o| o.module_px = Some(6),
            |e| e.style.module_px = 6,
        ),
        c("art", ArtPng, Some("png"), |_| {}, |_| {}),
        c(
            "art_fit",
            ArtPng,
            Some("art"),
            |o| art(o).fit = Some(Fit::Cover),
            |e| e.art.fit = CoreFit::Cover,
        ),
        c(
            "art_contrast",
            ArtPng,
            Some("art"),
            |o| art(o).contrast = Some(1.8),
            |e| e.art.contrast = 1.8,
        ),
        c(
            "art_brightness",
            ArtPng,
            Some("art"),
            |o| art(o).brightness = Some(0.6),
            |e| e.art.brightness = 0.6,
        ),
        c(
            "art_mono",
            ArtPng,
            Some("art"),
            |o| art(o).color = Some(ColorMode::Mono),
            |e| e.art.color = CoreColor::Mono,
        ),
        // 0.25 x 8 px = 2 px dots instead of the default 0.55 x 8 = 4.4 px
        c(
            "art_dot_ratio",
            ArtPng,
            Some("art"),
            |o| art(o).dot_ratio = Some(0.25),
            |e| e.art.dot_ratio = 0.25,
        ),
        c(
            "art_finder_shape",
            ArtPng,
            Some("art"),
            |o| o.finder_shape = Some(FinderShape::Round),
            |e| e.style.finder_shape = CoreFinder::Round,
        ),
        c(
            "art_finder_shape_rounded",
            ArtPng,
            Some("art_finder_shape"),
            |o| o.finder_shape = Some(FinderShape::Rounded),
            |e| e.style.finder_shape = CoreFinder::Rounded,
        ),
        c(
            "art_picture_corners",
            ArtPng,
            Some("art"),
            |o| {
                let a = art(o);
                (a.fit, a.picture_corners) = (Some(Fit::Cover), Some(PictureCorners::Rounded));
            },
            |e| {
                e.art.fit = CoreFit::Cover;
                e.art.picture_corners = CoreCorners::Rounded;
            },
        ),
        c(
            "art_module_shape",
            ArtPng,
            Some("art"),
            |o| o.module_shape = Some(ModuleShape::Round),
            |e| e.style.module_shape = CoreShape::Round,
        ),
        c(
            "art_jpeg",
            ArtJpeg(75),
            None,
            |o| {
                o.light = Some(Color {
                    r: 240,
                    g: 232,
                    b: 208,
                    a: 255,
                })
            },
            |e| e.style.light = [240, 232, 208, 255],
        ),
        c(
            "art_svg",
            ArtSvg,
            Some("svg"),
            |o| art(o).fit = Some(Fit::Cover),
            |e| e.art.fit = CoreFit::Cover,
        ),
        c("gif_input", GifInput, None, |_| {}, |_| {}),
        c(
            "gif_input_art",
            GifInput,
            Some("gif_input"),
            |o| {
                let a = art(o);
                (a.fit, a.contrast, a.brightness, a.dot_ratio) =
                    (Some(Fit::Cover), Some(1.5), Some(0.8), Some(0.75));
            },
            |e| {
                e.art.fit = CoreFit::Cover;
                e.art.contrast = 1.5;
                e.art.brightness = 0.8;
                e.art.dot_ratio = 0.75;
            },
        ),
        c(
            "gif_input_style",
            GifInput,
            Some("gif_input"),
            |o| {
                art(o).color = Some(ColorMode::Mono);
                o.dark = Some(Color {
                    r: 48,
                    g: 16,
                    b: 16,
                    a: 255,
                });
                (o.ec_level, o.module_px, o.quiet_zone) = (Some(EcLevel::H), Some(9), Some(5));
            },
            |e| {
                e.art.color = CoreColor::Mono;
                e.style.dark = [48, 16, 16, 255];
                e.enc.ec_level = CoreEc::H;
                e.style.module_px = 9;
                e.style.quiet_zone = 5;
            },
        ),
        c(
            "gif_input_repeat",
            GifInput,
            Some("gif_input"),
            |o| o.repeat = Some(3),
            |e| e.repeat = Some(3),
        ),
        c("gif_writer", GifWriter, None, |_| {}, |_| {}),
        c(
            "gif_writer_style",
            GifWriter,
            Some("gif_writer"),
            |o| {
                art(o).color = Some(ColorMode::Mono);
                art(o).dot_ratio = Some(0.75);
                o.light = Some(Color {
                    r: 250,
                    g: 240,
                    b: 200,
                    a: 255,
                });
            },
            |e| {
                e.art.color = CoreColor::Mono;
                e.art.dot_ratio = 0.75;
                e.style.light = [250, 240, 200, 255];
            },
        ),
        c(
            "gif_writer_repeat",
            GifWriter,
            Some("gif_writer"),
            |o| o.repeat = Some(3),
            |e| e.repeat = Some(3),
        ),
    ]
}

/// What the generated API writes for case `c`.
fn api_bytes(c: &Case, picture: &[u8], gif: &[u8]) -> Result<Vec<u8>, AnimateqrError> {
    let mut o = Options::default();
    (c.api)(&mut o);
    let with_picture = |mut o: Options| {
        art(&mut o).picture = Some(picture.to_vec());
        o
    };
    let text = || TEXT.to_owned();
    match c.call {
        Call::Png => generate(text(), o, Format::Png),
        Call::Jpeg(quality) => generate(text(), o, Format::Jpeg { quality }),
        Call::Svg => generate_svg(text(), o).map(String::into_bytes),
        Call::ArtPng => generate(text(), with_picture(o), Format::Png),
        Call::ArtJpeg(quality) => generate(text(), with_picture(o), Format::Jpeg { quality }),
        Call::ArtSvg => generate_svg(text(), with_picture(o)).map(String::into_bytes),
        Call::GifInput => generate_gif(text(), o, gif.to_vec()),
        Call::GifWriter => {
            let w = GifWriter::new(text(), o)?;
            for (k, delay) in DELAYS.into_iter().enumerate() {
                w.push_frame(frame(k as u32), 40, 30, delay)?;
            }
            w.finish()
        }
    }
}

/// What the core writes for case `c`, called directly.
fn core_bytes(c: &Case, picture: &[u8], gif: &[u8]) -> Vec<u8> {
    let mut e = Expect {
        enc: EncodeOptions::default(),
        style: Style::default(),
        art: CoreArt::default(),
        repeat: None,
    };
    (c.core)(&mut e);
    let code = Code::encode(TEXT, &e.enc).unwrap();
    let r = Renderer::cpu();
    let mut gif_options = GifOptions::default();
    gif_options.repeat = e.repeat;
    let pic = || Picture::decode(picture, &CoreLimits::default()).unwrap();
    let raster = |art: bool| match art {
        true => r.render_art(&code, &e.style, &pic(), &e.art).unwrap(),
        false => r.render(&code, &e.style).unwrap(),
    };
    match c.call {
        Call::Png => animateqr::png(&raster(false)).unwrap(),
        Call::Jpeg(q) => animateqr::jpeg(&raster(false), q).unwrap(),
        Call::Svg => animateqr::svg(&code, &e.style).unwrap().into_bytes(),
        Call::ArtPng => animateqr::png(&raster(true)).unwrap(),
        Call::ArtJpeg(q) => animateqr::jpeg(&raster(true), q).unwrap(),
        Call::ArtSvg => animateqr::svg_art(&code, &e.style, &pic(), &e.art)
            .unwrap()
            .into_bytes(),
        Call::GifInput => {
            animateqr::gif_from_gif(&r, &code, &e.style, &e.art, gif, &gif_options).unwrap()
        }
        Call::GifWriter => {
            let mut w = r
                .gif_writer(&code, &e.style, &e.art, Vec::new(), &gif_options)
                .unwrap();
            for (k, delay) in DELAYS.into_iter().enumerate() {
                let p =
                    Picture::from_rgba(40, 30, frame(k as u32), &CoreLimits::default()).unwrap();
                w.push_frame(&p, delay).unwrap();
            }
            w.finish().unwrap()
        }
    }
}

// Every option combination gives exactly the bytes the core gives for the same options.
#[test]
fn api_output_is_byte_identical_to_core() {
    let (picture, gif) = (picture_png(), input_gif());
    let mismatched: Vec<_> = cases()
        .iter()
        .filter(|c| api_bytes(c, &picture, &gif).unwrap() != core_bytes(c, &picture, &gif))
        .map(|c| c.name)
        .collect();
    assert!(
        mismatched.is_empty(),
        "API differs from core: {mismatched:?}"
    );
}

// Every option field changes the output compared with leaving it out, so a field the API silently ignores is caught.
#[test]
fn every_option_field_changes_the_output() {
    let (picture, gif) = (picture_png(), input_gif());
    let cases = cases();
    let out: std::collections::HashMap<_, _> = cases
        .iter()
        .map(|c| (c.name, api_bytes(c, &picture, &gif).unwrap()))
        .collect();
    let ignored: Vec<_> = cases
        .iter()
        .filter_map(|c| Some((c.name, c.base?)))
        .filter(|(name, base)| out[name] == out[base])
        .collect();
    assert!(ignored.is_empty(), "field had no effect: {ignored:?}");
}

// Each limit field is accepted exactly at the input's size and refused one step below it.
#[test]
fn every_limit_field_reaches_the_core() {
    let (picture, gif) = (picture_png(), input_gif());
    // the picture is 64 x 48 = 3072 pixels; the GIF has 2 frames
    type SetLimit = fn(&mut Limits, bool);
    let rows: [(&str, SetLimit); 4] = [
        ("max_width", |l, over| {
            l.max_width = Some(if over { 63 } else { 64 })
        }),
        ("max_height", |l, over| {
            l.max_height = Some(if over { 47 } else { 48 })
        }),
        ("max_total_pixels", |l, over| {
            l.max_total_pixels = Some(if over { 3071 } else { 3072 })
        }),
        ("max_frames", |l, over| {
            l.max_frames = Some(if over { 1 } else { 2 })
        }),
    ];
    for (field, set) in rows {
        for over in [false, true] {
            let mut limits = Limits::default();
            set(&mut limits, over);
            let o = Options {
                limits: Some(limits),
                ..Options::default()
            };
            let got = if field == "max_frames" {
                generate_gif(TEXT.into(), o, gif.clone())
            } else {
                let mut o = o;
                art(&mut o).picture = Some(picture.clone());
                generate(TEXT.into(), o, Format::Png)
            };
            match (over, got) {
                (false, Ok(_)) | (true, Err(AnimateqrError::LimitExceeded { .. })) => {}
                (_, got) => panic!("{field} over={over}: {:?}", got.map(|b| b.len())),
            }
        }
    }
    // pushed frames are held to the writer's limits too
    let o = Options {
        limits: Some(Limits {
            max_frames: Some(1),
            ..Limits::default()
        }),
        ..Options::default()
    };
    let w = GifWriter::new(TEXT.into(), o).unwrap();
    w.push_frame(frame(0), 40, 30, 50).unwrap();
    assert!(matches!(
        w.push_frame(frame(0), 40, 30, 50),
        Err(AnimateqrError::LimitExceeded { .. })
    ));
}

/// The variant name and inner message a core error must arrive as.
fn expected(e: &animateqr::Error) -> (&'static str, Option<String>) {
    use animateqr::Error as E;
    match e {
        E::InvalidOption(m) => ("InvalidOption", Some(m.to_string())),
        E::DataTooLong => ("DataTooLong", None),
        E::LimitExceeded(m) => ("LimitExceeded", Some(m.to_string())),
        E::UnreadableImage(m) => ("UnreadableImage", Some(m.clone())),
        E::Encode(m) => ("EncodeFailed", Some(m.clone())),
        other => panic!("no binding variant for {other:?}"),
    }
}

fn actual(e: &AnimateqrError) -> (&'static str, Option<String>) {
    use AnimateqrError as A;
    match e {
        A::InvalidOption { message } => ("InvalidOption", Some(message.clone())),
        A::DataTooLong => ("DataTooLong", None),
        A::LimitExceeded { message } => ("LimitExceeded", Some(message.clone())),
        A::UnreadableImage { message } => ("UnreadableImage", Some(message.clone())),
        A::EncodeFailed { message } => ("EncodeFailed", Some(message.clone())),
    }
}

/// (what, the core's own error for it, what the API returned)
type ErrorRow = (
    &'static str,
    animateqr::Error,
    Result<Vec<u8>, AnimateqrError>,
);

// Each kind of core error arrives as its matching variant, with the core's own message and the core's Display text.
#[test]
fn errors_map_to_matching_variants() {
    let picture = picture_png();
    let mut narrow = CoreLimits::default();
    narrow.max_width = 63;
    let small_px = {
        let mut s = Style::default();
        s.module_px = 2;
        Renderer::cpu()
            .render(&Code::encode(TEXT, &EncodeOptions::default()).unwrap(), &s)
            .unwrap_err()
    };
    let mut v1 = EncodeOptions::default();
    v1.version = Some(1);
    // ISO/IEC 18004:2015 Table 7: version 1-M holds 14 bytes; this is 20
    let text20 = "twenty bytes of text";
    let rows: Vec<ErrorRow> = vec![
        (
            "module_px 2",
            small_px,
            generate(
                TEXT.into(),
                Options {
                    module_px: Some(2),
                    ..Options::default()
                },
                Format::Png,
            ),
        ),
        (
            "data too long",
            Code::encode(text20, &v1).unwrap_err(),
            generate(
                text20.into(),
                Options {
                    version: Some(1),
                    ..Options::default()
                },
                Format::Png,
            ),
        ),
        (
            "picture wider than the limit",
            Picture::decode(&picture, &narrow).unwrap_err(),
            generate(
                TEXT.into(),
                Options {
                    art: Some(ArtOptions {
                        picture: Some(picture.clone()),
                        ..ArtOptions::default()
                    }),
                    limits: Some(Limits {
                        max_width: Some(63),
                        ..Limits::default()
                    }),
                    ..Options::default()
                },
                Format::Png,
            ),
        ),
        (
            "picture that is not an image",
            Picture::decode(b"not an image", &CoreLimits::default()).unwrap_err(),
            generate(
                TEXT.into(),
                Options {
                    art: Some(ArtOptions {
                        picture: Some(b"not an image".to_vec()),
                        ..ArtOptions::default()
                    }),
                    ..Options::default()
                },
                Format::Png,
            ),
        ),
        (
            "jpeg quality 0",
            animateqr::jpeg(&Image::new(1, 1, [0; 4]), 0).unwrap_err(),
            generate(TEXT.into(), Options::default(), Format::Jpeg { quality: 0 }),
        ),
    ];
    for (what, core, got) in rows {
        let got = got.expect_err(what);
        assert_eq!(actual(&got), expected(&core), "{what}");
        assert_eq!(got.to_string(), core.to_string(), "{what}");
    }
}

/// `options.logo` with every field set, and the core's options for it.
fn with_logo(picture: &[u8]) -> (Options, animateqr::LogoOptions) {
    let options = Options {
        logo: Some(Logo {
            picture: picture.to_vec(),
            size: Some(0.2),
            corners: Some(PictureCorners::Rounded),
        }),
        ..Default::default()
    };
    let mut core = animateqr::LogoOptions::default();
    (core.size, core.corners) = (0.2, CoreCorners::Rounded);
    (options, core)
}

// A logo code is the core's, at level H unless another is asked for, and every
// field of `logo` reaches it.
#[test]
fn logo_codes_are_byte_identical_to_core() {
    let picture = picture_png();
    let (options, core) = with_logo(&picture);
    let pic = Picture::decode(&picture, &CoreLimits::default()).unwrap();
    let expect = |e: &EncodeOptions, o: &animateqr::LogoOptions| {
        let code = Code::encode(TEXT, e).unwrap();
        let img = Renderer::cpu().render_logo(&code, &Style::default(), &pic, o);
        animateqr::png(&img.unwrap()).unwrap()
    };
    let png = |o: &Options| generate(TEXT.into(), o.clone(), Format::Png).unwrap();
    let h = EncodeOptions::for_logo();
    assert_eq!(png(&options), expect(&h, &core));
    let code = Code::encode(TEXT, &h).unwrap();
    let svg = animateqr::svg_logo(&code, &Style::default(), &pic, &core).unwrap();
    assert_eq!(generate_svg(TEXT.into(), options.clone()).unwrap(), svg);

    let mut bare = options.clone();
    let l = bare.logo.as_mut().unwrap();
    (l.size, l.corners) = (None, None);
    assert_eq!(png(&bare), expect(&h, &animateqr::LogoOptions::default()));
    assert_ne!(png(&bare), png(&options));

    let mut q = options.clone();
    (q.ec_level, q.version) = (Some(EcLevel::Q), Some(7));
    let mut e = h.clone();
    (e.ec_level, e.version) = (CoreEc::Q, Some(7));
    assert_eq!(png(&q), expect(&e, &core));
}

// A logo can't go with a blended picture or into a GIF: both say so.
#[test]
fn a_logo_is_refused_where_it_has_no_place() {
    let (picture, gif) = (picture_png(), input_gif());
    let (options, _) = with_logo(&picture);
    let mut both = options.clone();
    art(&mut both).picture = Some(picture.clone());
    let errors = [
        generate(TEXT.into(), both, Format::Png).unwrap_err(),
        generate_gif(TEXT.into(), options.clone(), gif).unwrap_err(),
        GifWriter::new(TEXT.into(), options).map(drop).unwrap_err(),
    ];
    for e in errors {
        let AnimateqrError::InvalidOption { message } = &e else {
            panic!("{e:?}");
        };
        assert!(message.starts_with("logo "), "{message}");
    }
}
