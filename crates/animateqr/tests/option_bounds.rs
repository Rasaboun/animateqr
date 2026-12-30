//! Every option and limit at its exact edge: the last allowed value works,
//! the first refused value gives the documented error variant, and an
//! `InvalidOption` message names the option (as `Error::InvalidOption`
//! documents). Ranges come from docs/design.md (Options and sizes), the doc
//! comments of the public API, and ISO/IEC 18004 for QR capacities.
use animateqr::*;
use image::{ImageFormat, RgbaImage};

fn code() -> Code {
    Code::encode("hello", &EncodeOptions::default()).unwrap()
}

fn picture() -> Picture {
    Picture::from_rgba(16, 16, [200, 80, 40, 255].repeat(256), &Limits::default()).unwrap()
}

fn style(f: impl FnOnce(&mut Style)) -> Style {
    let mut s = Style::default();
    f(&mut s);
    s
}

fn art(f: impl FnOnce(&mut ArtOptions)) -> ArtOptions {
    let mut a = ArtOptions::default();
    f(&mut a);
    a
}

type Outcomes = Vec<(&'static str, Result<()>)>;

/// Every entry point that draws a plain code with `s`.
fn plain(s: &Style) -> Outcomes {
    let c = code();
    vec![
        ("render", Renderer::cpu().render(&c, s).map(drop)),
        ("svg", svg(&c, s).map(drop)),
    ]
}

/// Every entry point that draws an art code with `s` and `a`.
fn artful(s: &Style, a: &ArtOptions) -> Outcomes {
    let (c, p, r) = (code(), picture(), Renderer::cpu());
    vec![
        ("render_art", r.render_art(&c, s, &p, a).map(drop)),
        ("svg_art", svg_art(&c, s, &p, a).map(drop)),
        (
            "gif_writer",
            r.gif_writer(&c, s, a, Vec::new(), &GifOptions::default())
                .map(drop),
        ),
    ]
}

fn all(s: &Style, a: &ArtOptions) -> Outcomes {
    [plain(s), artful(s, a)].concat()
}

#[track_caller]
fn assert_ok(what: &str, outcomes: Outcomes) {
    for (entry, r) in outcomes {
        assert!(r.is_ok(), "{what}: {entry} refused it: {r:?}");
    }
}

#[track_caller]
fn assert_refused(what: &str, option: &str, outcomes: Outcomes) {
    for (entry, r) in outcomes {
        match r {
            Err(Error::InvalidOption(m)) if m.contains(option) => {}
            other => panic!("{what}: {entry} gave {other:?}, want InvalidOption naming {option}"),
        }
    }
}

// ---------------------------------------------------------------------------
// Style

// module_px accepts 4 to 32 pixels and refuses 3 and 33 everywhere, naming module_px.
#[test]
fn module_px_is_4_to_32() {
    let a = ArtOptions::default();
    assert_refused(
        "module_px 3",
        "module_px",
        plain(&style(|s| s.module_px = 3)),
    );
    assert_ok("module_px 4", plain(&style(|s| s.module_px = 4)));
    assert_ok("module_px 32", all(&style(|s| s.module_px = 32), &a));
    assert_refused(
        "module_px 33",
        "module_px",
        all(&style(|s| s.module_px = 33), &a),
    );
}

// Art codes need module_px of at least 8: 7 is refused by every art entry point, 8 works, and plain codes still take 7.
#[test]
fn art_module_px_starts_at_8() {
    let a = ArtOptions::default();
    assert_refused(
        "art module_px 7",
        "module_px",
        artful(&style(|s| s.module_px = 7), &a),
    );
    assert_ok("art module_px 8", artful(&style(|s| s.module_px = 8), &a));
    assert_ok("plain module_px 7", plain(&style(|s| s.module_px = 7)));
}

// The quiet zone (white margin) accepts 0 to 16 modules and refuses 17, naming quiet_zone.
#[test]
fn quiet_zone_is_0_to_16() {
    let a = ArtOptions::default();
    assert_ok("quiet_zone 0", all(&style(|s| s.quiet_zone = 0), &a));
    assert_ok("quiet_zone 16", all(&style(|s| s.quiet_zone = 16), &a));
    assert_refused(
        "quiet_zone 17",
        "quiet_zone",
        all(&style(|s| s.quiet_zone = 17), &a),
    );
    // ISO/IEC 18004 section 6.3.8 asks for a margin of at least 4 modules.
    assert_eq!(Style::default().quiet_zone, 4);
}

// A logo's size is 0.1 to 0.3 of the code; too large a logo for the code's level
// or version is refused too, and so is a minimum version that does not exist.
#[test]
fn logo_size_is_a_tenth_to_three_tenths() {
    let draw = |e: &EncodeOptions, size: f32| {
        let (c, s) = (Code::encode("hello", e).unwrap(), Style::default());
        let mut o = LogoOptions::default();
        o.size = size;
        vec![
            (
                "render_logo",
                Renderer::cpu()
                    .render_logo(&c, &s, &picture(), &o)
                    .map(drop),
            ),
            ("svg_logo", svg_logo(&c, &s, &picture(), &o).map(drop)),
        ]
    };
    let h = EncodeOptions::for_logo();
    assert_ok("size 0.1", draw(&h, 0.1));
    assert_ok("size 0.3", draw(&h, 0.3));
    for size in [0.09, 0.31, f32::NAN] {
        assert_refused("size out of range", "logo size", draw(&h, size));
    }
    let mut m = h.clone();
    m.ec_level = EcLevel::M;
    assert_refused("level M", "logo is too large", draw(&m, 0.3));
    let mut v1 = h.clone();
    v1.version = Some(1);
    assert_refused("version 1", "logo is too large", draw(&v1, 0.3));
    let mut none = h.clone();
    none.min_version = Some(41);
    let refused = Code::encode("hello", &none).map(drop);
    assert_refused("min_version 41", "version", vec![("encode", refused)]);
}

fn grey(g: u8) -> Rgba {
    [g, g, g, 255]
}

// The light colour must be at least 51 of 255 (20%) brighter than the dark one: a gap of 51 works, 50 is refused, and so is a light colour darker than the dark one.
#[test]
fn colours_need_a_gap_of_51() {
    // Greys make the arithmetic exact: BT.601 weights 0.299 + 0.587 + 0.114
    // sum to 1, so the brightness of grey g is g. 20% of 255 is 51
    // (ISO/IEC 15415 lowest passing symbol-contrast grade, per the README).
    let a = ArtOptions::default();
    let pair = |d, l| {
        style(|s| {
            s.dark = grey(d);
            s.light = grey(l);
        })
    };
    assert_ok("gap 51", all(&pair(100, 151), &a));
    assert_ok("gap 51 at the top", all(&pair(204, 255), &a));
    assert_refused("gap 50", "dark", all(&pair(100, 150), &a));
    assert_refused("gap 50 at the bottom", "dark", all(&pair(0, 50), &a));
    assert_refused("swapped", "dark", all(&pair(151, 100), &a));
}

// A see-through dark colour is judged by how it looks over white: black at alpha a looks like grey 255 - a, so alpha 51 works on white and alpha 50 (or 0) is refused.
#[test]
fn see_through_dark_is_judged_over_white() {
    // Over white: v * a/255 + 255 * (255 - a)/255 with v = 0 gives 255 - a,
    // so the gap to white is a.
    let a = ArtOptions::default();
    let dark = |alpha| style(|s| s.dark = [0, 0, 0, alpha]);
    let mut ok = plain(&dark(51));
    ok.extend(artful(&dark(51), &a).into_iter().take(2)); // render_art, svg_art
    assert_ok("dark alpha 51", ok);
    for alpha in [50, 0] {
        assert_refused(
            &format!("dark alpha {alpha}"),
            "dark",
            all(&dark(alpha), &a),
        );
    }
    // GIF has no partial transparency, so it refuses any see-through colour.
    let r = Renderer::cpu().gif_writer(&code(), &dark(51), &a, Vec::new(), &GifOptions::default());
    assert!(matches!(r, Err(Error::InvalidOption(m)) if m.contains("opaque")));
}

// A fully transparent light colour can carry a light code for dark backgrounds: then the dark colour must be at least 51 brighter over black. White at alpha a looks like grey a over black and like white over white, so on clear alpha 51 works and 50 is refused. A light colour that is only nearly transparent keeps the usual order, and so do opaque colours.
#[test]
fn light_codes_are_judged_over_black() {
    let a = ArtOptions::default();
    let pair = |dark, light| {
        style(|s| {
            s.dark = dark;
            s.light = light;
        })
    };
    let clear = [0, 0, 0, 0];
    let mut ok = plain(&pair(grey(255), clear));
    ok.extend(artful(&pair(grey(255), clear), &a).into_iter().take(2)); // render_art, svg_art
    ok.extend(plain(&pair([255, 255, 255, 51], clear)));
    assert_ok("white on clear", ok);
    assert_refused(
        "white at alpha 50 on clear",
        "dark",
        plain(&pair([255, 255, 255, 50], clear)),
    );
    assert_refused(
        "white on black at alpha 1",
        "dark",
        plain(&pair(grey(255), [0, 0, 0, 1])),
    );
    assert_refused(
        "white on opaque black",
        "dark",
        all(&pair(grey(255), grey(0)), &a),
    );
    let on = |light| pair(grey(255), light);
    let r = Renderer::cpu().gif_writer(
        &code(),
        &on([0, 0, 0, 0]),
        &a,
        Vec::new(),
        &GifOptions::default(),
    );
    assert!(matches!(r, Err(Error::InvalidOption(m)) if m.contains("opaque")));
}

// ---------------------------------------------------------------------------
// Art options

/// Values just outside 0..=4 plus the non-numbers a careless caller sends.
const OUTSIDE_0_TO_4: [f32; 5] = [-0.01, 4.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY];

// dot_ratio accepts 0.2 to 1.0 and refuses 0.19, 1.01, NaN and infinities, naming dot_ratio.
#[test]
fn dot_ratio_is_0_2_to_1() {
    let s = Style::default();
    for v in [0.2, 1.0] {
        assert_ok(
            &format!("dot_ratio {v}"),
            artful(&s, &art(|a| a.dot_ratio = v)),
        );
    }
    for v in [0.19, 1.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let what = format!("dot_ratio {v}");
        assert_refused(&what, "dot_ratio", artful(&s, &art(|a| a.dot_ratio = v)));
    }
}

// contrast accepts 0 to 4 and refuses -0.01, 4.01, NaN and infinities, naming contrast.
#[test]
fn contrast_is_0_to_4() {
    let s = Style::default();
    for v in [0.0, 4.0] {
        assert_ok(
            &format!("contrast {v}"),
            artful(&s, &art(|a| a.contrast = v)),
        );
    }
    for v in OUTSIDE_0_TO_4 {
        let what = format!("contrast {v}");
        assert_refused(&what, "contrast", artful(&s, &art(|a| a.contrast = v)));
    }
}

// brightness accepts 0 to 4 and refuses -0.01, 4.01, NaN and infinities, naming brightness.
#[test]
fn brightness_is_0_to_4() {
    let s = Style::default();
    for v in [0.0, 4.0] {
        assert_ok(
            &format!("brightness {v}"),
            artful(&s, &art(|a| a.brightness = v)),
        );
    }
    for v in OUTSIDE_0_TO_4 {
        let what = format!("brightness {v}");
        assert_refused(&what, "brightness", artful(&s, &art(|a| a.brightness = v)));
    }
}

// ---------------------------------------------------------------------------
// JPEG quality

// JPEG quality accepts 1 to 100, refuses 0 and 101 naming quality, and is really used (quality 1 makes a smaller file than 100).
#[test]
fn jpeg_quality_is_1_to_100() {
    let img = Renderer::cpu().render(&code(), &Style::default()).unwrap();
    for q in [0, 101, 255] {
        assert!(
            matches!(jpeg(&img, q), Err(Error::InvalidOption(m)) if m.contains("quality")),
            "quality {q}"
        );
    }
    let low = jpeg(&img, 1).unwrap();
    let high = jpeg(&img, 100).unwrap();
    for bytes in [&low, &high] {
        assert_eq!(image::guess_format(bytes).unwrap(), ImageFormat::Jpeg);
        let back = image::load_from_memory(bytes).unwrap();
        assert_eq!((back.width(), back.height()), (img.width(), img.height()));
    }
    assert!(
        low.len() < high.len(),
        "{} vs {} bytes",
        low.len(),
        high.len()
    );
}

// ---------------------------------------------------------------------------
// Encoding

fn opts(ec: EcLevel, version: Option<u8>) -> EncodeOptions {
    let mut o = EncodeOptions::default();
    o.ec_level = ec;
    o.version = version;
    o
}

/// Reads the code's module grid back with rqrr, an independent decoder.
fn read_back(c: &Code) -> String {
    let grid = rqrr::SimpleGrid::from_func(c.size(), |x, y| c.is_dark(x, y));
    rqrr::Grid::new(grid).decode().unwrap().1
}

// QR version accepts 1 to 40 (21 to 177 modules a side) and refuses 0, 41 and 255, naming version.
#[test]
fn version_is_1_to_40() {
    // ISO/IEC 18004 section 5.3.1: version V is 17 + 4V modules a side.
    for (v, side) in [(1u8, 21usize), (40, 177)] {
        let c = Code::encode("hi", &opts(EcLevel::M, Some(v))).unwrap();
        assert_eq!((c.version(), c.size()), (v, side));
        assert_eq!(read_back(&c), "hi");
    }
    for v in [0u8, 41, 255] {
        assert!(
            matches!(
                Code::encode("hi", &opts(EcLevel::M, Some(v))),
                Err(Error::InvalidOption(m)) if m.contains("version")
            ),
            "version {v}"
        );
    }
}

// Capacities at every version and level: tests/spec_encoding.rs.

// Empty text is refused with InvalidOption naming the text; a single character is fine.
#[test]
fn empty_text_is_refused() {
    assert!(matches!(
        Code::encode("", &EncodeOptions::default()),
        Err(Error::InvalidOption(m)) if m.contains("text")
    ));
    assert_eq!(
        read_back(&Code::encode("a", &EncodeOptions::default()).unwrap()),
        "a"
    );
}

// ---------------------------------------------------------------------------
// Limits

fn png_of(w: u32, h: u32) -> Vec<u8> {
    let img = RgbaImage::from_pixel(w, h, image::Rgba([10, 200, 30, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

/// A GIF with a `w` x `h` screen and `frames` one-pixel frames, written by
/// the `gif` crate.
fn gif_of(w: u16, h: u16, frames: usize) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut e = gif::Encoder::new(&mut out, w, h, &[0, 0, 0, 255, 255, 255]).unwrap();
        for _ in 0..frames {
            e.write_frame(&gif::Frame::from_indexed_pixels(1, 1, vec![1], None))
                .unwrap();
        }
    }
    out
}

/// What each way in says about a `w` x `h` picture under `l`: decoding a PNG,
/// wrapping raw pixels, and reading a GIF screen of that size.
fn intake(w: u32, h: u32, l: &Limits) -> Outcomes {
    let gif = match (u16::try_from(w), u16::try_from(h)) {
        (Ok(gw), Ok(gh)) => {
            GifFrames::new(&gif_of(gw, gh, 1), l).and_then(|mut f| f.next().unwrap().map(drop))
        }
        _ => Ok(()), // GIF cannot express the size
    };
    let decoded = Picture::decode(&png_of(w, h), l).map(|p| {
        assert_eq!((p.width(), p.height()), (w, h));
    });
    vec![
        ("decode PNG", decoded),
        (
            "from_rgba",
            Picture::from_rgba(w, h, vec![0; (w * h * 4) as usize], l).map(drop),
        ),
        ("GIF screen", gif),
    ]
}

#[track_caller]
fn assert_too_large(what: &str, outcomes: Outcomes) {
    for (entry, r) in outcomes {
        assert!(
            matches!(r, Err(Error::LimitExceeded(_))),
            "{what}: {entry} gave {r:?}"
        );
    }
}

// By default a picture may be 4096 pixels wide or tall, and 4097 is refused with LimitExceeded.
#[test]
fn default_side_limit_is_4096() {
    // README "Safety with untrusted input" and docs/design.md (Limits and errors): 4096 x 4096.
    let l = Limits::default();
    assert_ok("4096 wide", intake(4096, 1, &l));
    assert_ok("4096 tall", intake(1, 4096, &l));
    assert_too_large("4097 wide", intake(4097, 1, &l));
    assert_too_large("4097 tall", intake(1, 4097, &l));
}

// Custom width and height limits are each respected exactly, and never mixed up.
#[test]
fn custom_side_limits_are_respected() {
    let mut l = Limits::default();
    l.max_width = 10;
    l.max_height = 20;
    assert_ok("10x20", intake(10, 20, &l));
    assert_too_large("11 wide", intake(11, 1, &l));
    assert_too_large("21 tall", intake(1, 21, &l));
    // 20 is allowed as a height, not as a width.
    assert_too_large("20 wide", intake(20, 1, &l));
}

// A custom total-pixel limit lets a picture of exactly that many pixels through and refuses one pixel more.
#[test]
fn total_pixel_limit_is_inclusive() {
    let mut l = Limits::default();
    l.max_total_pixels = 20;
    // GIF reading also charges each frame on top of the screen, so a GIF
    // is covered by the frame tests below instead.
    let still = |w, h| -> Outcomes {
        intake(w, h, &l)
            .into_iter()
            .filter(|(entry, _)| *entry != "GIF screen")
            .collect()
    };
    assert_ok("5x4 = 20", still(5, 4));
    assert_ok("20x1 = 20", still(20, 1));
    assert_too_large("7x3 = 21", still(7, 3));
    assert_too_large("21x1 = 21", still(21, 1));
}

// Limits::for_check() accepts the largest code the library can draw, 6688 pixels a side, and nothing bigger.
#[test]
fn check_limits_fit_the_largest_code() {
    // Version 40 is 17 + 4 * 40 = 177 modules (ISO/IEC 18004 5.3.1); the
    // largest margin is 16 modules a side and the largest module 32 px
    // (docs/design.md, Options and sizes): (177 + 2 * 16) * 32 = 6688.
    let big = Code::encode("a", &opts(EcLevel::L, Some(40))).unwrap();
    let s = style(|s| {
        s.module_px = 32;
        s.quiet_zone = 16;
    });
    let drawn = svg(&big, &s).unwrap();
    let tree = resvg::usvg::Tree::from_str(&drawn, &Default::default()).unwrap();
    let size = tree.size().to_int_size();
    assert_eq!((size.width(), size.height()), (6688, 6688));

    let l = Limits::for_check();
    for (w, h) in [(6688, 1), (1, 6688)] {
        assert_eq!(
            Picture::decode(&png_of(w, h), &l).map(|p| (p.width(), p.height())),
            Ok((w, h))
        );
    }
    for (w, h) in [(6689, 1), (1, 6689)] {
        assert!(matches!(
            Picture::decode(&png_of(w, h), &l),
            Err(Error::LimitExceeded(_))
        ));
    }
    assert!(matches!(
        Picture::decode(&png_of(6688, 1), &Limits::default()),
        Err(Error::LimitExceeded(_))
    ));
}

// A GIF may have 1000 frames by default: all 1000 are read, and a 1001st frame gives LimitExceeded and ends the reading.
#[test]
fn default_frame_limit_is_1000() {
    assert_eq!(Limits::default().max_frames, 1000); // docs/design.md, Limits and errors
    let read = |n| -> Vec<_> {
        GifFrames::new(&gif_of(1, 1, n), &Limits::default())
            .unwrap()
            .take(1005)
            .collect()
    };
    let at = read(1000);
    assert_eq!(at.len(), 1000);
    assert!(at.iter().all(|f| f.is_ok()));
    let over = read(1001);
    assert_eq!(over.len(), 1001, "reading must stop after the error");
    assert!(over[..1000].iter().all(|f| f.is_ok()));
    assert!(matches!(over[1000], Err(Error::LimitExceeded(_))));
}

fn writer(l: Limits) -> GifWriter<Vec<u8>> {
    let mut o = GifOptions::default();
    o.limits = l;
    let a = art(|a| a.color = ColorMode::Mono);
    Renderer::cpu()
        .gif_writer(&code(), &Style::default(), &a, Vec::new(), &o)
        .unwrap()
}

fn count_frames(gif: &[u8]) -> usize {
    let mut d = gif::DecodeOptions::new().read_info(gif).unwrap();
    let mut n = 0;
    while d.read_next_frame().unwrap().is_some() {
        n += 1;
    }
    n
}

// Pushing frames into a GIF stops at the frame limit: the frame that reaches it is kept, the next is refused with LimitExceeded.
#[test]
fn gif_writer_frame_limit_is_inclusive() {
    let mut l = Limits::default();
    l.max_frames = 2;
    let mut w = writer(l);
    let p = picture();
    w.push_frame(&p, 100).unwrap();
    w.push_frame(&p, 100).unwrap();
    assert!(matches!(
        w.push_frame(&p, 100),
        Err(Error::LimitExceeded(_))
    ));
    assert_eq!(count_frames(&w.finish().unwrap()), 2);
}

// Pushing frames into a GIF stops at the pixel limit: frames adding up to exactly the limit are kept, one more frame is refused.
#[test]
fn gif_writer_pixel_limit_is_inclusive() {
    // Limits doc: "Most input pixels processed in total (all frames together)".
    // Each 16 x 16 picture is 256 input pixels.
    let mut l = Limits::default();
    l.max_total_pixels = 512;
    let mut w = writer(l);
    let p = picture();
    w.push_frame(&p, 100).unwrap();
    w.push_frame(&p, 100).unwrap();
    assert!(matches!(
        w.push_frame(&p, 100),
        Err(Error::LimitExceeded(_))
    ));
    assert_eq!(count_frames(&w.finish().unwrap()), 2);
}

// Reading a GIF whose frames hold more pixels in total than the limit ends in LimitExceeded before the last frame.
#[test]
fn gif_reader_pixel_limit_is_enforced() {
    // Three 4 x 4 frames hold 48 pixels. The reader may also charge the
    // screen it redraws, so only the safe direction is a promise: 47 must
    // stop it, a generous limit must not.
    let g = {
        let mut out = Vec::new();
        {
            let mut e = gif::Encoder::new(&mut out, 4, 4, &[0, 0, 0, 255, 255, 255]).unwrap();
            for _ in 0..3 {
                e.write_frame(&gif::Frame::from_indexed_pixels(4, 4, vec![1; 16], None))
                    .unwrap();
            }
        }
        out
    };
    let mut l = Limits::default();
    l.max_total_pixels = 47;
    let r: Vec<_> = GifFrames::new(&g, &l).unwrap().collect();
    assert!(
        matches!(r.last(), Some(Err(Error::LimitExceeded(_)))),
        "{r:?}"
    );
    assert!(r.iter().filter(|f| f.is_ok()).count() < 3);
    l.max_total_pixels = 1_000;
    assert!(GifFrames::new(&g, &l).unwrap().all(|f| f.is_ok()));
}
