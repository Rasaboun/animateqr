//! Round trip: any text, level, size, colours and output format comes back as
//! the exact text when the output file is decoded by two independent readers.
mod common;
use animateqr::{Code, EcLevel, EncodeOptions, Renderer, Rgba, Style, jpeg, png, svg};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed, TestCaseError};

/// Every kind of text a user may encode. Lengths keep codes at version 10
/// or below so a case stays fast.
fn texts() -> impl Strategy<Value = String> {
    let unicode = prop::collection::vec(
        prop::sample::select(vec![
            'a',
            'Z',
            '7',
            ' ',
            'é',
            'ß',
            'ж',
            'λ',
            '中',
            '文',
            '日',
            '本',
            '語',
            '한',
            '글',
            '🎉',
            '😀',
            '🚀',
            '👍',
            '€',
            '\u{1F3FD}',
            '\u{200D}',
        ]),
        1..30,
    )
    .prop_map(|c| c.into_iter().collect::<String>());
    // unicode weighted up: it is the text most likely to be mangled
    prop_oneof![
        1 => "[ -~]{1,80}",
        4 => unicode,
        1 => "[0-9]{1,200}",
        1 => "[0-9A-Z $%*+./:-]{1,120}",
        1 => "https?://[a-z0-9]{1,12}\\.(com|org|io|fr)(/[a-zA-Z0-9_~.-]{1,8}){0,3}(\\?[a-z]{1,4}=[a-zA-Z0-9%]{1,8})?",
        1 => "[ \t\r\n]{0,3}[a-z]{1,10}([ \t\r\n]{1,4}[a-z]{1,10}){0,4}[ \t\r\n]{0,3}",
        1 => "[ \t\n]{1,10}",
    ]
}

/// Perceived brightness 0..=255 over white, BT.601 weights in plain floats.
fn brightness(c: Rgba) -> f64 {
    let a = c[3] as f64 / 255.0;
    let over_white = |v: u8| v as f64 * a + 255.0 * (1.0 - a);
    0.299 * over_white(c[0]) + 0.587 * over_white(c[1]) + 0.114 * over_white(c[2])
}

/// A dark and a light colour at least 20% of full brightness apart (plus one
/// level for rounding), the README's rule, with the light colour at least
/// `min_ratio` times as bright as the dark one; a third of the light colours
/// are fully transparent, whatever their RGB.
fn colours(min_ratio: f64) -> impl Strategy<Value = (Rgba, Rgba)> {
    (
        any::<[u8; 3]>(),
        any::<[u8; 3]>(),
        prop::sample::select(vec![255u8, 255, 0]),
    )
        .prop_map(|(d, l, alpha)| ([d[0], d[1], d[2], 255], [l[0], l[1], l[2], alpha]))
        .prop_filter("too little contrast", move |&(d, l)| {
            let (d, l) = (brightness(d), brightness(l));
            l - d >= 0.2 * 255.0 + 1.0 && l >= min_ratio * d
        })
}

/// A bright opaque colour on a fully transparent one, whatever its RGB: a
/// light code, which colours() never makes (it filters on the gap over white).
fn light_code_colours() -> impl Strategy<Value = (Rgba, Rgba)> {
    (any::<[u8; 3]>(), any::<[u8; 3]>())
        .prop_map(|(d, l)| ([d[0], d[1], d[2], 255], [l[0], l[1], l[2], 0]))
        .prop_filter("not bright", |&(d, _)| brightness(d) >= 128.0)
}

fn levels() -> impl Strategy<Value = EcLevel> {
    prop::sample::select(vec![EcLevel::L, EcLevel::M, EcLevel::Q, EcLevel::H])
}

#[derive(Clone, Copy, Debug)]
enum Format {
    Png,
    Jpeg(u8),
    Svg,
}

/// Writes the code in `format`, then reads the file back as pixels with an
/// independent library (image for PNG and JPEG, resvg for SVG).
fn write_and_read_back(code: &Code, style: &Style, format: Format) -> image::RgbaImage {
    let raster = || Renderer::cpu().render(code, style).unwrap();
    let image = match format {
        Format::Png => image::load_from_memory(&png(&raster()).unwrap()).unwrap(),
        Format::Jpeg(q) => image::load_from_memory(&jpeg(&raster(), q).unwrap()).unwrap(),
        Format::Svg => {
            let img = common::rasterize_svg(&svg(code, style).unwrap());
            image::RgbaImage::from_raw(img.width(), img.height(), img.into_pixels())
                .unwrap()
                .into()
        }
    };
    image.to_rgba8()
}

/// Grey level of each pixel over white (BT.601), as a scanner sees it.
fn grey(img: &image::RgbaImage) -> Vec<u8> {
    grey_over(img, 255)
}

/// Grey level of each pixel over the grey `backdrop` (BT.601).
fn grey_over(img: &image::RgbaImage, backdrop: u32) -> Vec<u8> {
    img.as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let a = p[3] as u32;
            let c = |v: u8| (v as u32 * a + backdrop * (255 - a) + 127) / 255;
            ((77 * c(p[0]) + 150 * c(p[1]) + 29 * c(p[2]) + 128) >> 8) as u8
        })
        .collect()
}

/// Where a code is meant to be seen: a dark code over white, or a light code
/// (bright on a see-through background) over black, read inverted as a
/// reader that takes light-on-dark codes reads it.
#[derive(Clone, Copy, Debug)]
enum Setting {
    OnWhite,
    LightCode,
}

fn read_rqrr(grey: &[u8], w: usize, h: usize) -> Option<String> {
    let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| grey[y * w + x]);
    prepared
        .detect_grids()
        .iter()
        .find_map(|g| g.decode().ok().map(|(_, text)| text))
}

fn read_rxing(grey: Vec<u8>, w: u32, h: u32) -> Option<String> {
    rxing::helpers::detect_in_luma(grey, w, h, Some(rxing::BarcodeFormat::QR_CODE))
        .ok()
        .map(|r| r.getText().to_string())
}

fn style_for(code: &Code, module_px: u32, quiet_zone: u32, (dark, light): (Rgba, Rgba)) -> Style {
    let mut style = Style::default();
    // shortcut: images are kept to about 1200 px a side so a case stays fast,
    // so module_px above 13 is only drawn for the smaller codes
    style.module_px = module_px.min(1200 / (code.size() as u32 + 2 * quiet_zone));
    style.quiet_zone = quiet_zone;
    style.dark = dark;
    style.light = light;
    style
}

/// `grey` with `by` pixels of `light` around it.
fn framed(grey: &[u8], w: u32, h: u32, by: u32, light: u8) -> (Vec<u8>, u32, u32) {
    let (fw, fh, by) = (w + 2 * by, h + 2 * by, by as usize);
    let mut out = vec![light; (fw * fh) as usize];
    for (y, row) in grey.chunks(w as usize).enumerate() {
        let at = (y + by) * fw as usize + by;
        out[at..at + row.len()].copy_from_slice(row);
    }
    (out, fw, fh)
}

/// Encodes, writes and reads back one case; both decoders must return `text`.
fn round_trip(
    text: &str,
    ec: EcLevel,
    module_px: u32,
    quiet_zone: u32,
    (dark, light): (Rgba, Rgba),
    format: Format,
    setting: Setting,
) -> Result<(), TestCaseError> {
    let mut o = EncodeOptions::default();
    o.ec_level = ec;
    let code = Code::encode(text, &o).unwrap();
    let style = style_for(&code, module_px, quiet_zone, (dark, light));
    let img = write_and_read_back(&code, &style, format);
    let (w, h) = (img.width(), img.height());
    let g = match setting {
        Setting::OnWhite => grey(&img),
        Setting::LightCode => grey_over(&img, 0).iter().map(|v| 255 - v).collect(),
    };
    // A code without a margin is meant for a plain light surface, and rxing
    // needs a module of it when the dark colour is not black (docs/tuning.md).
    let (g, w, h) = match (quiet_zone, setting) {
        (0, Setting::OnWhite) => {
            let light = image::RgbaImage::from_pixel(1, 1, image::Rgba(light));
            framed(&g, w, h, style.module_px, grey(&light)[0])
        }
        (0, Setting::LightCode) => framed(&g, w, h, style.module_px, 255),
        _ => (g, w, h),
    };
    let by_rqrr = read_rqrr(&g, w as usize, h as usize);
    let by_rxing = read_rxing(g, w, h);
    let what = format!("v{} module_px {}", code.version(), style.module_px);
    prop_assert_eq!(by_rqrr.as_deref(), Some(text), "rqrr, {}", what);
    prop_assert_eq!(by_rxing.as_deref(), Some(text), "rxing, {}", what);
    Ok(())
}

fn config() -> Config {
    Config {
        cases: 48,
        rng_seed: RngSeed::Fixed(0x0a11_c0de),
        failure_persistence: None,
        max_shrink_iters: 64,
        ..Config::default()
    }
}

// rxing (the ZXing port) only finds codes whose light colour is about twice
// as bright as the dark one: on greys, dark 96 reads with light 195 but not
// with light 183. On clean files 2.2 times is enough; check() asks for 2.5,
// which also survives the damaged copies (see the tests below).
const MIN_RATIO: f64 = 2.2;

proptest! {
    #![proptest_config(config())]

    // Any text, error-correction level, module size, quiet zone and colour
    // pair whose light colour is at least 2.2 times as bright as the dark one
    // (including a transparent background), written as PNG, as JPEG and as
    // SVG, reads back as exactly the same text with both decoders. Colours
    // are limited to that ratio until the rxing gap below is decided.
    #[test]
    fn every_output_reads_back_as_the_exact_text(
        text in texts(),
        ec in levels(),
        module_px in 4u32..=32,
        quiet_zone in 0u32..=16,
        colours in colours(MIN_RATIO),
        jpeg_quality in 75u8..=100,
    ) {
        for format in [Format::Png, Format::Jpeg(jpeg_quality), Format::Svg] {
            round_trip(&text, ec, module_px, quiet_zone, colours, format, Setting::OnWhite)?;
        }
    }

    // Any colour pair the library draws and check() passes reads back with
    // both decoders, in every format: check() is what tells a user a code
    // scans, so it must not pass a code one of the readers cannot read. A
    // code that passes only as a light code (bright on clear) is read where
    // it is meant to be seen, over black and inverted, and not as JPEG,
    // which lays it over white.
    #[test]
    fn every_colour_pair_that_passes_check_reads_back(
        text in texts(),
        ec in levels(),
        module_px in 4u32..=32,
        quiet_zone in 0u32..=16,
        colours in colours(0.0),
        jpeg_quality in 75u8..=100,
    ) {
        let mut o = EncodeOptions::default();
        o.ec_level = ec;
        let code = Code::encode(&text, &o).unwrap();
        let style = style_for(&code, module_px, quiet_zone, colours);
        let drawn = Renderer::cpu().render(&code, &style).unwrap();
        if animateqr::check(&drawn, &text).passed {
            let on_white = animateqr::Image::from_rgba(
                drawn.width(),
                drawn.height(),
                grey(&image::RgbaImage::from_raw(drawn.width(), drawn.height(), drawn.pixels().to_vec()).unwrap())
                    .iter()
                    .flat_map(|&v| [v, v, v, 255])
                    .collect(),
            )
            .unwrap();
            let (setting, formats) = if animateqr::check(&on_white, &text).passed {
                (Setting::OnWhite, vec![Format::Png, Format::Jpeg(jpeg_quality), Format::Svg])
            } else {
                (Setting::LightCode, vec![Format::Png, Format::Svg])
            };
            for format in formats {
                round_trip(&text, ec, module_px, quiet_zone, colours, format, setting)?;
            }
        }
    }

    // Any bright colour on a fully transparent background that check()
    // passes reads back with both decoders where it is meant to be seen, over
    // black and inverted, as PNG and SVG.
    #[test]
    fn every_light_code_that_passes_check_reads_back(
        text in texts(),
        ec in levels(),
        module_px in 4u32..=32,
        quiet_zone in 0u32..=16,
        colours in light_code_colours(),
    ) {
        let mut o = EncodeOptions::default();
        o.ec_level = ec;
        let code = Code::encode(&text, &o).unwrap();
        let style = style_for(&code, module_px, quiet_zone, colours);
        let drawn = Renderer::cpu().render(&code, &style).unwrap();
        if animateqr::check(&drawn, &text).passed {
            for format in [Format::Png, Format::Svg] {
                round_trip(&text, ec, module_px, quiet_zone, colours, format, Setting::LightCode)?;
            }
        }
    }
}

// The grey pairs from the investigation. rxing cannot read 120 on 231 or 164
// on 255 (rqrr can), so check() must fail them. At 2.5 times (102 on 255, 88
// on 220, 72 on 180) check() passes, and both readers read the original and
// its three damaged copies.
#[test]
fn check_fails_the_grey_pairs_rxing_cannot_read() {
    let text = "https://example.com/abc";
    let code = Code::encode(text, &EncodeOptions::default()).unwrap();
    let cases = [
        ((120, 231), false),
        ((164, 255), false),
        ((102, 255), true),
        ((88, 220), true),
        ((72, 180), true),
    ];
    for ((dark, light), readable) in cases {
        let mut style = Style::default();
        style.dark = [dark, dark, dark, 255];
        style.light = [light, light, light, 255];
        let img = Renderer::cpu().render(&code, &style).unwrap();
        let what = format!("grey {dark} on grey {light}");
        assert_eq!(animateqr::check(&img, text).passed, readable, "{what}");
        if readable {
            assert_eq!(
                common::scan_failures(&img, text),
                Vec::<String>::new(),
                "{what}"
            );
        } else {
            let back =
                image::RgbaImage::from_raw(img.width(), img.height(), img.into_pixels()).unwrap();
            let (g, w, h) = (grey(&back), back.width(), back.height());
            assert_eq!(
                read_rqrr(&g, w as usize, h as usize).as_deref(),
                Some(text),
                "{what}"
            );
            assert_eq!(
                read_rxing(g, w, h),
                None,
                "{what}: the reason check() fails it"
            );
        }
    }
}
