#![cfg(not(target_arch = "wasm32"))]
//! Native half of the "same output everywhere" check. This test hashes core
//! outputs for fixed inputs and compares them with tests/cross_platform_hashes.txt;
//! tests/node.rs makes the same outputs through the npm API in WebAssembly
//! and compares them with the same file. The file only pins the values: the
//! proof is that both platforms match it. Case names must match node.rs.
use animateqr::{
    ArtOptions, Code, ColorMode, EncodeOptions, FinderShape, Fit, GifOptions, Image, Limits,
    LogoOptions, ModuleShape, Picture, PictureCorners, Renderer, Style, gif_from_gif, jpeg, png,
    svg, svg_art, svg_logo,
};
use sha2::{Digest, Sha256};

const HASHES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/cross_platform_hashes.txt"
);
const HEADER: &str = "\
# SHA-256 of animateqr outputs for fixed inputs, one `case hash` per line.
# crates/animateqr-wasm/tests/cross_platform.rs checks the native build
# against this file and every other platform's tests check theirs, so all
# passing means all platforms write the same bytes. Inputs that cannot be
# rebuilt through a public API are in tests/fixtures/. After an intended
# output change run
# ANIMATEQR_BLESS=1 cargo test -p animateqr-wasm --test cross_platform
";

/// 48 x 32 RGBA gradient, the same formula as in node.rs.
fn picture_png() -> Vec<u8> {
    let px = (0..32u32)
        .flat_map(|y| {
            (0..48u32).flat_map(move |x| [(x * 5) as u8, (y * 7) as u8, (40 + x + y) as u8, 255])
        })
        .collect();
    png(&Image::from_rgba(48, 32, px).unwrap()).unwrap()
}

/// Frame `k` of a 40 x 30 RGBA gradient, the same formula as in node.rs.
fn frame(k: u32) -> Picture {
    let px = (0..30u32)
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
        .collect();
    Picture::from_rgba(40, 30, px, &Limits::default()).unwrap()
}

fn outputs() -> Vec<(&'static str, Vec<u8>)> {
    let r = Renderer::cpu();
    let code = |set: fn(&mut EncodeOptions)| {
        let mut e = EncodeOptions::default();
        set(&mut e);
        Code::encode("hello", &e).unwrap()
    };
    let style = |set: fn(&mut Style)| {
        let mut s = Style::default();
        set(&mut s);
        s
    };
    let art = |set: fn(&mut ArtOptions)| {
        let mut a = ArtOptions::default();
        set(&mut a);
        a
    };
    let (c, s) = (code(|_| {}), Style::default());
    let picture_bytes = picture_png();
    let pic = Picture::decode(&picture_bytes, &Limits::default()).unwrap();
    let basic = |c: &Code, s: &Style| png(&r.render(c, s).unwrap()).unwrap();
    let art_png = |a: &ArtOptions| png(&r.render_art(&c, &s, &pic, a).unwrap()).unwrap();
    let art_styled = |s: &Style| {
        let img = r.render_art(&c, s, &pic, &ArtOptions::default());
        png(&img.unwrap()).unwrap()
    };
    let gif = |repeat: Option<u16>| {
        let mut o = GifOptions::default();
        o.repeat = repeat;
        let mut w = r
            .gif_writer(&c, &s, &ArtOptions::default(), Vec::new(), &o)
            .unwrap();
        w.push_frame(&frame(0), 30).unwrap();
        w.push_frame(&frame(1), 120).unwrap();
        w.finish().unwrap()
    };
    let built = gif(None);
    let logo_code = Code::encode("hello", &EncodeOptions::for_logo()).unwrap();
    let mut logo = LogoOptions::default();
    (logo.size, logo.corners) = (0.3, PictureCorners::Rounded);
    let from_gif =
        |a: &ArtOptions| gif_from_gif(&r, &c, &s, a, &built, &GifOptions::default()).unwrap();
    vec![
        ("picture_input", picture_bytes.clone()),
        ("png_default", basic(&c, &s)),
        (
            "jpeg_default",
            jpeg(&r.render(&c, &s).unwrap(), 90).unwrap(),
        ),
        (
            "jpeg_quality_40",
            jpeg(&r.render(&c, &s).unwrap(), 40).unwrap(),
        ),
        ("svg_default", svg(&c, &s).unwrap().into_bytes()),
        (
            "ec_level_l",
            basic(&code(|e| e.ec_level = animateqr::EcLevel::L), &s),
        ),
        (
            "ec_level_q",
            basic(&code(|e| e.ec_level = animateqr::EcLevel::Q), &s),
        ),
        (
            "ec_level_h",
            basic(&code(|e| e.ec_level = animateqr::EcLevel::H), &s),
        ),
        ("version_3", basic(&code(|e| e.version = Some(3)), &s)),
        ("module_px_5", basic(&c, &style(|s| s.module_px = 5))),
        ("quiet_zone_9", basic(&c, &style(|s| s.quiet_zone = 9))),
        ("quiet_zone_0", basic(&c, &style(|s| s.quiet_zone = 0))),
        ("dark", basic(&c, &style(|s| s.dark = [32, 48, 64, 255]))),
        ("light", basic(&c, &style(|s| s.light = [255, 255, 255, 0]))),
        (
            "module_shape",
            basic(&c, &style(|s| s.module_shape = ModuleShape::Round)),
        ),
        (
            "finder_shape",
            basic(&c, &style(|s| s.finder_shape = FinderShape::Round)),
        ),
        ("art_png", art_png(&ArtOptions::default())),
        ("art_fit_cover", art_png(&art(|a| a.fit = Fit::Cover))),
        ("art_contrast", art_png(&art(|a| a.contrast = 1.8))),
        ("art_brightness", art_png(&art(|a| a.brightness = 0.6))),
        (
            "art_color_mono",
            art_png(&art(|a| a.color = ColorMode::Mono)),
        ),
        ("art_dot_ratio", art_png(&art(|a| a.dot_ratio = 0.25))),
        (
            "art_module_shape",
            art_styled(&style(|s| s.module_shape = ModuleShape::Round)),
        ),
        // version 3 has an alignment pattern
        ("art_finder_shape_rounded", {
            let s = style(|s| s.finder_shape = FinderShape::Rounded);
            let c = code(|e| e.version = Some(3));
            png(&r.render_art(&c, &s, &pic, &ArtOptions::default()).unwrap()).unwrap()
        }),
        (
            "art_picture_corners",
            art_png(&art(|a| {
                (a.fit, a.picture_corners) = (Fit::Cover, PictureCorners::Rounded)
            })),
        ),
        (
            "art_jpeg",
            jpeg(
                &r.render_art(&c, &s, &pic, &ArtOptions::default()).unwrap(),
                75,
            )
            .unwrap(),
        ),
        (
            "art_svg",
            svg_art(&c, &s, &pic, &ArtOptions::default())
                .unwrap()
                .into_bytes(),
        ),
        (
            "logo_png",
            png(&r.render_logo(&logo_code, &s, &pic, &logo).unwrap()).unwrap(),
        ),
        (
            "logo_svg",
            svg_logo(&logo_code, &s, &pic, &LogoOptions::default())
                .unwrap()
                .into_bytes(),
        ),
        ("gif_builder", built.clone()),
        ("gif_builder_repeat", gif(Some(3))),
        ("gif_from_gif", from_gif(&ArtOptions::default())),
        (
            "gif_from_gif_mono",
            from_gif(&art(|a| a.color = ColorMode::Mono)),
        ),
    ]
}

/// Inputs Swift and Kotlin load as files, since they cannot rebuild them
/// through the public API.
const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/");

// The committed fixtures are exactly what the formulas produce, so Swift and Kotlin, which load the files, use the same inputs as this test.
#[test]
fn fixtures_match_their_formulas() {
    let files = [
        ("picture.png", picture_png()),
        ("frame0.rgba", frame(0).as_image().pixels().to_vec()),
        ("frame1.rgba", frame(1).as_image().pixels().to_vec()),
    ];
    for (name, bytes) in files {
        let path = format!("{FIXTURES}{name}");
        if std::env::var_os("ANIMATEQR_BLESS").is_some() {
            std::fs::create_dir_all(FIXTURES).unwrap();
            std::fs::write(&path, &bytes).unwrap();
        }
        assert!(
            std::fs::read(&path).unwrap() == bytes,
            "{name} differs from its formula"
        );
    }
}

// The native build writes exactly the bytes whose hashes are pinned in the shared file that the WebAssembly test also checks.
#[test]
fn native_outputs_match_the_shared_hash_file() {
    let mut text = HEADER.to_owned();
    for (name, bytes) in outputs() {
        text += &format!("{name} {:x}\n", Sha256::digest(&bytes));
    }
    // same switches as the core's golden files (tests/common/mod.rs)
    if std::env::var_os("ANIMATEQR_BLESS").is_some() {
        std::fs::write(HASHES, &text).unwrap();
    }
    if std::env::var_os("ANIMATEQR_SKIP_GOLDEN").is_some() {
        return;
    }
    assert_eq!(std::fs::read_to_string(HASHES).unwrap(), text);
}
