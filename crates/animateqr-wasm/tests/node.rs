#![cfg(target_arch = "wasm32")]
use animateqr_wasm::*;
use sha2::{Digest, Sha256};
use wasm_bindgen_test::*;
fn opts(json: &str) -> wasm_bindgen::JsValue {
    js_sys::JSON::parse(json).unwrap()
}
#[wasm_bindgen_test]
async fn generate_png_scans() {
    let png = generate("hello".into(), opts("{}"), "png".into(), None)
        .await
        .unwrap();
    let r = check(png.into(), "hello".into()).await.unwrap();
    assert_eq!(js_sys::Reflect::get(&r, &"passed".into()).unwrap(), true);
}
// check() reports low contrast for a mid-tone blue on white, as every other platform does.
#[wasm_bindgen_test]
async fn check_reports_low_contrast() {
    let field = |r: &wasm_bindgen::JsValue, k: &str| js_sys::Reflect::get(r, &k.into()).unwrap();
    for (json, passed, low) in [
        (r#"{"dark":[59,130,246,255]}"#, false, true),
        ("{}", true, false),
    ] {
        let png = generate("hello".into(), opts(json), "png".into(), None)
            .await
            .unwrap();
        let r = check(png.into(), "hello".into()).await.unwrap();
        assert_eq!(field(&r, "passed"), passed, "{json}");
        assert_eq!(field(&r, "lowContrast"), low, "{json}");
    }
}

#[wasm_bindgen_test]
async fn same_bytes_as_native() {
    let png = generate("hello".into(), opts("{}"), "png".into(), None)
        .await
        .unwrap();
    let hex = format!("{:x}", Sha256::digest(png.to_vec()));
    assert_eq!(
        hex,
        include_str!("../../animateqr/tests/golden/basic_png.sha256").trim()
    );
}
#[wasm_bindgen_test]
async fn gif_builder_round_trip() {
    let b = GifBuilder::create("hello".into(), opts("{}"))
        .await
        .unwrap();
    let frame = js_sys::Uint8Array::from(&vec![128u8; 64 * 64 * 4][..]);
    b.push_frame(frame.clone().into(), 64, 64, 100)
        .await
        .unwrap();
    b.push_frame(frame.into(), 64, 64, 100).await.unwrap();
    assert!(b.finish().await.unwrap().length() > 0);
}
#[wasm_bindgen_test]
async fn bad_options_reject() {
    let e = generate(
        "hello".into(),
        opts(r#"{"modulePx":2}"#),
        "png".into(),
        None,
    )
    .await
    .unwrap_err();
    assert!(e.as_string().unwrap().contains("module_px"));
}

// WebAssembly half of the "same output everywhere" check: the npm API must
// write the bytes whose hashes tests/cross_platform.rs pins natively.
const HASHES: &str = include_str!("../../../tests/cross_platform_hashes.txt");

/// The shared 48 x 32 test picture (tests/fixtures, checked against its
/// formula by cross_platform.rs).
fn picture_png() -> Vec<u8> {
    include_bytes!("../../../tests/fixtures/picture.png").to_vec()
}

/// Frame `k` of the shared 40 x 30 RGBA test frames.
fn frame(k: u32) -> js_sys::Uint8Array {
    let px: &[u8] = match k {
        0 => include_bytes!("../../../tests/fixtures/frame0.rgba"),
        1 => include_bytes!("../../../tests/fixtures/frame1.rgba"),
        _ => panic!("no frame {k}"),
    };
    js_sys::Uint8Array::from(px)
}

/// `json` with `art.picture` set to the test picture (JSON has no byte arrays).
fn art_opts(json: &str) -> wasm_bindgen::JsValue {
    let o = opts(json);
    let art = js_sys::Reflect::get(&o, &"art".into()).unwrap();
    let picture = js_sys::Uint8Array::from(&picture_png()[..]);
    js_sys::Reflect::set(&art, &"picture".into(), &picture).unwrap();
    o
}

/// Options with `logo` set to `json` and its picture to the test picture.
fn logo_opts(json: &str) -> wasm_bindgen::JsValue {
    let (o, logo) = (opts("{}"), opts(json));
    let picture = js_sys::Uint8Array::from(&picture_png()[..]);
    js_sys::Reflect::set(&logo, &"picture".into(), &picture).unwrap();
    js_sys::Reflect::set(&o, &"logo".into(), &logo).unwrap();
    o
}

async fn png(o: wasm_bindgen::JsValue) -> Vec<u8> {
    generate("hello".into(), o, "png".into(), None)
        .await
        .unwrap()
        .to_vec()
}

async fn jpeg(o: wasm_bindgen::JsValue, quality: Option<u32>) -> Vec<u8> {
    generate("hello".into(), o, "jpeg".into(), quality)
        .await
        .unwrap()
        .to_vec()
}

async fn svg(o: wasm_bindgen::JsValue) -> Vec<u8> {
    generate_svg("hello".into(), o).await.unwrap().into_bytes()
}

async fn built_gif(o: wasm_bindgen::JsValue) -> Vec<u8> {
    let b = GifBuilder::create("hello".into(), o).await.unwrap();
    b.push_frame(frame(0).into(), 40, 30, 30).await.unwrap();
    b.push_frame(frame(1).into(), 40, 30, 120).await.unwrap();
    b.finish().await.unwrap().to_vec()
}

async fn from_gif(o: wasm_bindgen::JsValue, gif: &[u8]) -> Vec<u8> {
    let gif = js_sys::Uint8Array::from(gif);
    generate_gif("hello".into(), o, gif.into())
        .await
        .unwrap()
        .to_vec()
}

/// Every case of cross_platform.rs, made through the JS API with its
/// camelCase option names.
async fn wasm_outputs() -> Vec<(&'static str, Vec<u8>)> {
    let built = built_gif(opts("{}")).await;
    vec![
        ("picture_input", picture_png()),
        ("png_default", png(opts("{}")).await),
        ("jpeg_default", jpeg(opts("{}"), None).await),
        ("jpeg_quality_40", jpeg(opts("{}"), Some(40)).await),
        ("svg_default", svg(opts("{}")).await),
        ("ec_level_l", png(opts(r#"{"ecLevel":"L"}"#)).await),
        ("ec_level_q", png(opts(r#"{"ecLevel":"Q"}"#)).await),
        ("ec_level_h", png(opts(r#"{"ecLevel":"H"}"#)).await),
        ("version_3", png(opts(r#"{"version":3}"#)).await),
        ("module_px_5", png(opts(r#"{"modulePx":5}"#)).await),
        ("quiet_zone_9", png(opts(r#"{"quietZone":9}"#)).await),
        ("quiet_zone_0", png(opts(r#"{"quietZone":0}"#)).await),
        ("dark", png(opts(r#"{"dark":[32,48,64,255]}"#)).await),
        ("light", png(opts(r#"{"light":[255,255,255,0]}"#)).await),
        (
            "module_shape",
            png(opts(r#"{"moduleShape":"round"}"#)).await,
        ),
        (
            "finder_shape",
            png(opts(r#"{"finderShape":"round"}"#)).await,
        ),
        ("art_png", png(art_opts(r#"{"art":{}}"#)).await),
        (
            "art_fit_cover",
            png(art_opts(r#"{"art":{"fit":"cover"}}"#)).await,
        ),
        (
            "art_contrast",
            png(art_opts(r#"{"art":{"contrast":1.8}}"#)).await,
        ),
        (
            "art_brightness",
            png(art_opts(r#"{"art":{"brightness":0.6}}"#)).await,
        ),
        (
            "art_color_mono",
            png(art_opts(r#"{"art":{"color":"mono"}}"#)).await,
        ),
        (
            "art_dot_ratio",
            png(art_opts(r#"{"art":{"dotRatio":0.25}}"#)).await,
        ),
        (
            "art_module_shape",
            png(art_opts(r#"{"moduleShape":"round","art":{}}"#)).await,
        ),
        (
            "art_finder_shape_rounded",
            png(art_opts(
                r#"{"finderShape":"rounded","version":3,"art":{}}"#,
            ))
            .await,
        ),
        (
            "art_picture_corners",
            png(art_opts(
                r#"{"art":{"fit":"cover","pictureCorners":"rounded"}}"#,
            ))
            .await,
        ),
        ("art_jpeg", jpeg(art_opts(r#"{"art":{}}"#), Some(75)).await),
        ("art_svg", svg(art_opts(r#"{"art":{}}"#)).await),
        (
            "logo_png",
            png(logo_opts(r#"{"size":0.3,"corners":"rounded"}"#)).await,
        ),
        ("logo_svg", svg(logo_opts("{}")).await),
        ("gif_builder", built.clone()),
        (
            "gif_builder_repeat",
            built_gif(opts(r#"{"repeat":3}"#)).await,
        ),
        ("gif_from_gif", from_gif(opts("{}"), &built).await),
        (
            "gif_from_gif_mono",
            from_gif(opts(r#"{"art":{"color":"mono"}}"#), &built).await,
        ),
    ]
}

// For every case in the shared hash file (basic, art, JPEG, SVG, GIF), the WebAssembly build writes the same bytes as the native build.
#[wasm_bindgen_test]
async fn same_bytes_as_native_for_every_case() {
    let pinned: Vec<(&str, &str)> = HASHES
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split_once(' ').unwrap())
        .collect();
    let got: Vec<(&str, String)> = wasm_outputs()
        .await
        .into_iter()
        .map(|(name, bytes)| (name, format!("{:x}", Sha256::digest(&bytes))))
        .collect();
    let pinned_names: Vec<&str> = pinned.iter().map(|p| p.0).collect();
    let got_names: Vec<&str> = got.iter().map(|g| g.0).collect();
    assert_eq!(got_names, pinned_names, "case lists differ");
    let differ: Vec<&str> = got
        .iter()
        .zip(&pinned)
        .filter(|(g, p)| g.1 != p.1)
        .map(|(g, _)| g.0)
        .collect();
    assert!(
        differ.is_empty(),
        "wasm output differs from native: {differ:?}"
    );
}

// Every JS option name (ecLevel, version, modulePx, quietZone, dark, light, art.picture, art.fit, art.contrast, art.brightness, art.color, art.dotRatio, art.pictureCorners, logo, moduleShape, finderShape, repeat, jpegQuality) changes the output, so a misspelt or ignored name is caught.
#[wasm_bindgen_test]
async fn every_js_option_changes_the_output() {
    let out: std::collections::HashMap<_, _> = wasm_outputs().await.into_iter().collect();
    let pairs = [
        ("jpeg_quality_40", "jpeg_default"),
        ("ec_level_l", "png_default"),
        ("ec_level_q", "png_default"),
        ("ec_level_h", "png_default"),
        ("version_3", "png_default"),
        ("module_px_5", "png_default"),
        ("quiet_zone_9", "png_default"),
        ("dark", "png_default"),
        ("light", "png_default"),
        ("module_shape", "png_default"),
        ("finder_shape", "png_default"),
        ("art_png", "png_default"),
        ("art_fit_cover", "art_png"),
        ("art_contrast", "art_png"),
        ("art_brightness", "art_png"),
        ("art_color_mono", "art_png"),
        ("art_dot_ratio", "art_png"),
        ("art_module_shape", "art_png"),
        ("art_finder_shape_rounded", "art_png"),
        ("art_picture_corners", "art_fit_cover"),
        ("logo_png", "ec_level_h"),
        ("logo_svg", "svg_default"),
        ("gif_builder_repeat", "gif_builder"),
        ("gif_from_gif_mono", "gif_from_gif"),
    ];
    let ignored: Vec<_> = pairs.iter().filter(|(a, b)| out[a] == out[b]).collect();
    assert!(ignored.is_empty(), "option had no effect: {ignored:?}");
}

// Each limits option (maxWidth, maxHeight, maxTotalPixels, maxFrames) reaches the core: an input exactly at the limit is accepted, one pixel or frame over it is rejected as too large.
#[wasm_bindgen_test]
async fn every_limit_option_reaches_the_core() {
    // the picture is 48 x 32 = 1536 pixels; the GIF has 2 frames
    let built = js_sys::Uint8Array::from(&built_gif(opts("{}")).await[..]);
    for (name, at, over) in [
        ("maxWidth", 48, 47),
        ("maxHeight", 32, 31),
        ("maxTotalPixels", 1536, 1535),
        ("maxFrames", 2, 1),
    ] {
        for (value, ok) in [(at, true), (over, false)] {
            let json = format!(r#"{{"art":{{}},"limits":{{"{name}":{value}}}}}"#);
            let result = if name == "maxFrames" {
                generate_gif("hello".into(), opts(&json), built.clone().into())
                    .await
                    .map(|_| ())
            } else {
                generate("hello".into(), art_opts(&json), "png".into(), None)
                    .await
                    .map(|_| ())
            };
            match result {
                Ok(()) => assert!(ok, "{name} {value} accepted"),
                Err(e) => {
                    let e = e.as_string().unwrap();
                    assert!(!ok && e.contains("input too large"), "{name} {value}: {e}");
                }
            }
        }
    }
}

// A logo needs a still, plain code: with a blended picture or for a GIF the call rejects, saying so.
#[wasm_bindgen_test]
async fn a_logo_is_refused_where_it_has_no_place() {
    let both = logo_opts("{}");
    let art = js_sys::Reflect::get(&art_opts(r#"{"art":{}}"#), &"art".into()).unwrap();
    js_sys::Reflect::set(&both, &"art".into(), &art).unwrap();
    let gif = js_sys::Uint8Array::from(&built_gif(opts("{}")).await[..]);
    let errors = [
        generate("hello".into(), both, "png".into(), None)
            .await
            .map(drop)
            .unwrap_err(),
        generate_gif("hello".into(), logo_opts("{}"), gif.into())
            .await
            .map(drop)
            .unwrap_err(),
        GifBuilder::create("hello".into(), logo_opts("{}"))
            .await
            .map(drop)
            .unwrap_err(),
    ];
    for e in errors {
        let e = e.as_string().unwrap();
        assert!(e.starts_with("invalid option: logo "), "{e}");
    }
}
