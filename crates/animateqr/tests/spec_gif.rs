//! Spec tests for GIF output (`GifWriter`), GIF input (`GifFrames`),
//! `gif_from_gif` and the GIF input limits.
//!
//! Every expected value comes from outside the library: the QR standard
//! (ISO/IEC 18004), the design (docs/design.md), hand
//! arithmetic written next to it, or an independent decoder (the `gif`
//! crate read directly, the `image` crate's GIF decoder, rqrr and rxing).
mod common;
use animateqr::*;
use gif::DisposalMethod::{Any, Background, Keep, Previous};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed};

const TEXT: &str = "hello";
// ISO/IEC 18004 data capacity table: version 1-M holds 14 bytes in byte mode, so
// the 5-byte "hello" is version 1 at the default level M; a version-V symbol is
// 17 + 4 × V modules wide (ISO/IEC 18004 "Symbol versions and sizes"): 21.
const MODULES: u32 = 21;
// Non-default QR colours with three distinct channels each, so a swapped
// channel, a swapped dark/light or a nearest-colour mapping shows up.
const DARK: Rgba = [30, 20, 90, 255];
const LIGHT: Rgba = [250, 240, 200, 255];

fn style() -> Style {
    let mut s = Style::default();
    s.dark = DARK;
    s.light = LIGHT;
    s
}

fn code() -> Code {
    Code::encode(TEXT, &EncodeOptions::default()).unwrap()
}

fn fixture(name: &str) -> Picture {
    common::pictures::fixture_pictures()
        .into_iter()
        .find(|(n, _)| *n == name)
        .unwrap()
        .1
}

fn solid(w: u32, h: u32, c: Rgba) -> Picture {
    Picture::from_rgba(w, h, c.repeat((w * h) as usize), &Limits::default()).unwrap()
}

fn write_gif(style: &Style, opts: &GifOptions, frames: &[(Picture, u32)]) -> Vec<u8> {
    let mut w = Renderer::cpu()
        .gif_writer(&code(), style, &ArtOptions::default(), Vec::new(), opts)
        .unwrap();
    for (p, ms) in frames {
        w.push_frame(p, *ms).unwrap();
    }
    w.finish().unwrap()
}

/// One frame as the `gif` crate reads it (not the library's own reader).
struct OutFrame {
    left: u16,
    top: u16,
    width: u16,
    height: u16,
    delay: u16,
    palette: Option<Vec<u8>>,
    indices: Vec<u8>,
    rgba: Vec<u8>,
}

struct Decoded {
    width: u16,
    height: u16,
    repeat: gif::Repeat,
    frames: Vec<OutFrame>,
}

/// Decodes `bytes` twice with the `gif` crate: once as palette indices,
/// once as RGBA colours.
fn read_gif(bytes: &[u8]) -> Decoded {
    let open = |output| {
        let mut o = gif::DecodeOptions::new();
        o.set_color_output(output);
        o.read_info(bytes).unwrap()
    };
    let mut indexed = open(gif::ColorOutput::Indexed);
    let mut coloured = open(gif::ColorOutput::RGBA);
    let mut frames = Vec::new();
    while let Some(f) = indexed.read_next_frame().unwrap() {
        let mut out = OutFrame {
            left: f.left,
            top: f.top,
            width: f.width,
            height: f.height,
            delay: f.delay,
            palette: f.palette.clone(),
            indices: f.buffer.to_vec(),
            rgba: Vec::new(),
        };
        out.rgba = coloured.read_next_frame().unwrap().unwrap().buffer.to_vec();
        frames.push(out);
    }
    assert!(coloured.read_next_frame().unwrap().is_none());
    Decoded {
        width: indexed.width(),
        height: indexed.height(),
        // the NETSCAPE block sits before the first frame, so it is read by now
        repeat: indexed.repeat(),
        frames,
    }
}

fn frame_image(d: &Decoded, i: usize) -> Image {
    Image::from_rgba(d.width as u32, d.height as u32, d.frames[i].rgba.clone()).unwrap()
}

/// The three frames most GIF-writer tests use.
fn three_frames() -> Vec<(Picture, u32)> {
    ["dark_photo", "detailed", "flat_logo"]
        .into_iter()
        .map(|n| (fixture(n), 100))
        .collect()
}

// ---------------------------------------------------------------- GIF writer

// Each pushed frame becomes exactly one GIF frame covering the whole code.
#[test]
fn writer_writes_one_full_size_frame_per_push() {
    let mut s = style();
    s.module_px = 10;
    s.quiet_zone = 5;
    // docs/design.md (Options and sizes): side = (modules + 2 × quiet_zone) × module_px = (21 + 10) × 10
    let side = 310u16;
    let pictures = [
        solid(50, 20, [200, 30, 30, 255]),
        fixture("light_photo"),
        solid(7, 90, [20, 200, 30, 255]),
        fixture("transparent"),
    ];
    let frames: Vec<_> = pictures.into_iter().map(|p| (p, 50)).collect();
    let d = read_gif(&write_gif(&s, &GifOptions::default(), &frames));
    assert_eq!((d.width, d.height), (side, side));
    assert_eq!(d.frames.len(), 4);
    for f in &d.frames {
        assert_eq!((f.left, f.top, f.width, f.height), (0, 0, side, side));
    }
}

// Frame delays become hundredths of a second, rounded half up, kept within 2..=65535.
#[test]
fn writer_delays_round_and_clamp() {
    // docs/design.md (Animated GIFs): cs = ((ms + 5) / 10) clamped to 2..=65535
    let table: [(u32, u16); 13] = [
        (0, 2),             // (0 + 5) / 10 = 0, clamped up to 2
        (1, 2),             // 6 / 10 = 0 -> 2
        (14, 2),            // 19 / 10 = 1 -> 2
        (15, 2),            // 20 / 10 = 2
        (19, 2),            // 24 / 10 = 2
        (20, 2),            // 25 / 10 = 2
        (24, 2),            // 29 / 10 = 2
        (25, 3),            // 30 / 10 = 3: rounds half up
        (34, 3),            // 39 / 10 = 3
        (35, 4),            // 40 / 10 = 4
        (655_350, 65_535),  // 655 355 / 10 = 65 535, the largest GIF delay
        (655_355, 65_535),  // 655 360 / 10 = 65 536, clamped down
        (u32::MAX, 65_535), // ~429 496 730, clamped down; must not overflow
    ];
    let pic = solid(4, 4, [120, 120, 120, 255]);
    let frames: Vec<_> = table.iter().map(|&(ms, _)| (pic.clone(), ms)).collect();
    let d = read_gif(&write_gif(&style(), &GifOptions::default(), &frames));
    let got: Vec<u16> = d.frames.iter().map(|f| f.delay).collect();
    let want: Vec<u16> = table.iter().map(|&(_, cs)| cs).collect();
    assert_eq!(got, want);
}

// The animation loops forever by default; `repeat: Some(n)` repeats it n times.
#[test]
fn writer_loop_setting_is_written_as_documented() {
    let netscape = |bytes: &[u8]| {
        // GIF89a NETSCAPE2.0 application block: sub-block [3, 1, count lo, count hi]
        let at = bytes.windows(11).position(|w| w == b"NETSCAPE2.0")?;
        let b = &bytes[at + 11..at + 15];
        assert_eq!(&b[..2], &[3, 1]);
        Some(u16::from_le_bytes([b[2], b[3]]))
    };
    let pic = solid(4, 4, [120, 120, 120, 255]);
    let cases = [
        (None, gif::Repeat::Infinite, Some(0)), // count 0 means "forever" in the block
        (Some(0), gif::Repeat::Finite(0), None), // no block at all: play once
        (Some(3), gif::Repeat::Finite(3), Some(3)),
        (Some(65_535), gif::Repeat::Finite(65_535), Some(65_535)),
    ];
    for (repeat, want, block) in cases {
        let mut o = GifOptions::default();
        o.repeat = repeat;
        let bytes = write_gif(&style(), &o, &[(pic.clone(), 100)]);
        assert_eq!(read_gif(&bytes).repeat, want, "repeat {repeat:?}");
        assert_eq!(netscape(&bytes), block, "repeat {repeat:?}");
    }
}

// Every frame's own palette holds the exact QR dark and light colours in slots 254 and 255.
#[test]
fn writer_palette_reserves_exact_qr_colours() {
    let d = read_gif(&write_gif(
        &style(),
        &GifOptions::default(),
        &three_frames(),
    ));
    assert_eq!(d.frames.len(), 3);
    for (i, f) in d.frames.iter().enumerate() {
        let p = f.palette.as_ref().expect("each frame has a local palette");
        assert_eq!(p.len(), 256 * 3, "frame {i}");
        assert_eq!(&p[254 * 3..255 * 3], &DARK[..3], "frame {i} slot 254");
        assert_eq!(&p[255 * 3..256 * 3], &LIGHT[..3], "frame {i} slot 255");
    }
}

// ISO/IEC 18004 "Finder pattern": a finder pattern is a 7×7 dark square, a 5×5 light
// square and a 3×3 dark square, at the top-left, top-right and bottom-left.
fn finder_is_dark(mx: u32, my: u32) -> bool {
    mx.abs_diff(3).max(my.abs_diff(3)) != 2
}

// The three finder patterns keep the exact QR colours in every frame, whatever the picture.
#[test]
fn writer_finder_patterns_keep_exact_qr_colours_in_every_frame() {
    let (qz, mp) = (4, 8); // Style::default quiet zone and module size (docs/design.md, Options and sizes)
    let d = read_gif(&write_gif(
        &style(),
        &GifOptions::default(),
        &three_frames(),
    ));
    assert_eq!(d.frames.len(), 3);
    for i in 0..d.frames.len() {
        let img = frame_image(&d, i);
        let idx = &d.frames[i].indices;
        for (ox, oy) in [(0, 0), (MODULES - 7, 0), (0, MODULES - 7)] {
            for my in 0..7 {
                for mx in 0..7 {
                    let (want, slot) = if finder_is_dark(mx, my) {
                        (DARK, 254)
                    } else {
                        (LIGHT, 255)
                    };
                    for sy in 0..mp {
                        for sx in 0..mp {
                            let x = (qz + ox + mx) * mp + sx;
                            let y = (qz + oy + my) * mp + sy;
                            assert_eq!(img.pixel(x, y), want, "frame {i} pixel ({x},{y})");
                            let k = (y * img.width() + x) as usize;
                            assert_eq!(idx[k], slot, "frame {i} pixel ({x},{y}) index");
                        }
                    }
                }
            }
        }
    }
}

// Different pictures give different frames; the same picture again gives the same frame.
#[test]
fn writer_frames_follow_their_own_picture() {
    let frames = [
        (fixture("dark_photo"), 100),
        (fixture("flat_logo"), 100),
        (fixture("dark_photo"), 100),
    ];
    let d = read_gif(&write_gif(&style(), &GifOptions::default(), &frames));
    assert_eq!(d.frames.len(), 3);
    assert_ne!(d.frames[0].rgba, d.frames[1].rgba);
    assert!(d.frames[0].rgba == d.frames[2].rgba);
}

// A frame is drawn exactly as if its picture were the only one, whatever came
// before it. Buffers are reused between frames and batches, so the pictures
// change shape every frame (a wide one, then a tall one, leaves stale pixels
// where padding should be), some are see-through, and there are more frames
// than two parallel batches; for every fit and colour mode.
#[test]
fn writer_frames_match_each_picture_written_alone() {
    let mut seed = 7u32;
    let mut noisy = |w: u32, h: u32, see_through: bool| {
        let px = (0..w * h)
            .flat_map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let [r, g, b, a] = seed.to_le_bytes();
                [
                    r,
                    g,
                    b,
                    if see_through && i % 3 == 0 {
                        a / 2
                    } else {
                        255
                    },
                ]
            })
            .collect();
        Picture::from_rgba(w, h, px, &Limits::default()).unwrap()
    };
    let pictures = [
        noisy(90, 30, false),
        noisy(30, 90, false),
        noisy(64, 64, false),
        noisy(80, 50, true),
        noisy(7, 300, false),
        noisy(1, 1, false),
    ];
    let mut cover = ArtOptions::default();
    cover.fit = Fit::Cover;
    let mut mono = ArtOptions::default();
    mono.color = ColorMode::Mono;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let order: Vec<usize> = (0..2 * threads + 3).map(|i| i % pictures.len()).collect();
    let writer = |art: &ArtOptions| {
        Renderer::cpu()
            .gif_writer(&code(), &style(), art, Vec::new(), &GifOptions::default())
            .unwrap()
    };
    for art in [ArtOptions::default(), cover, mono] {
        let alone: Vec<Vec<u8>> = pictures
            .iter()
            .map(|p| {
                let mut w = writer(&art);
                w.push_frame(p, 100).unwrap();
                read_gif(&w.finish().unwrap()).frames.swap_remove(0).rgba
            })
            .collect();
        let mut w = writer(&art);
        for &k in &order {
            w.push_frame(&pictures[k], 100).unwrap();
        }
        let d = read_gif(&w.finish().unwrap());
        assert_eq!(d.frames.len(), order.len());
        for (i, &k) in order.iter().enumerate() {
            assert!(
                d.frames[i].rgba == alone[k],
                "{:?} {:?}: frame {i} differs from picture {k} written alone",
                art.fit,
                art.color
            );
        }
    }
}

// Every frame of a short animation in custom colours scans, also after degradations.
#[test]
fn writer_short_animation_scans_every_frame() {
    let frames = [
        (fixture("light_photo"), 100),
        (fixture("detailed"), 100),
        (fixture("transparent"), 100),
    ];
    let d = read_gif(&write_gif(&style(), &GifOptions::default(), &frames));
    assert_eq!(d.frames.len(), 3);
    for i in 0..3 {
        common::assert_scans(&frame_image(&d, i), TEXT);
    }
}

// In black-and-white mode each frame has a 2-colour palette, dark then light,
// and is pixel for pixel the still mono drawing of the same picture.
#[test]
fn writer_mono_frames_are_exactly_the_two_qr_colours() {
    let mut art = ArtOptions::default();
    art.color = ColorMode::Mono;
    let pictures = [
        fixture("light_photo"),
        fixture("detailed"),
        fixture("transparent"),
    ];
    let mut w = Renderer::cpu()
        .gif_writer(&code(), &style(), &art, Vec::new(), &GifOptions::default())
        .unwrap();
    for p in &pictures {
        w.push_frame(p, 100).unwrap();
    }
    let d = read_gif(&w.finish().unwrap());
    assert_eq!(d.frames.len(), 3);
    for (i, p) in pictures.iter().enumerate() {
        let f = &d.frames[i];
        let palette = [&DARK[..3], &LIGHT[..3]].concat();
        assert_eq!(f.palette.as_deref(), Some(&palette[..]), "frame {i}");
        let still = Renderer::cpu()
            .render_art(&code(), &style(), p, &art)
            .unwrap();
        assert!(
            f.rgba == still.pixels(),
            "frame {i} differs from the still drawing"
        );
        for (k, px) in still.pixels().chunks(4).enumerate() {
            assert_eq!(
                f.indices[k],
                u8::from(px != DARK),
                "frame {i} pixel {k} index"
            );
        }
        common::assert_scans(&frame_image(&d, i), TEXT);
    }
}

// --------------------------------------------- GifFrames vs the image crate

/// One frame of a test GIF, written with the `gif` crate.
struct InFrame {
    left: u16,
    top: u16,
    width: u16,
    height: u16,
    dispose: gif::DisposalMethod,
    delay: u16,
    transparent: Option<u8>,
    palette: Option<Vec<u8>>,
    interlaced: bool,
    indices: Vec<u8>,
}

fn build_gif(w: u16, h: u16, global: &[u8], frames: &[InFrame]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut e = gif::Encoder::new(&mut out, w, h, global).unwrap();
        for f in frames {
            let g = gif::Frame {
                left: f.left,
                top: f.top,
                width: f.width,
                height: f.height,
                dispose: f.dispose,
                delay: f.delay,
                transparent: f.transparent,
                palette: f.palette.clone(),
                interlaced: f.interlaced,
                buffer: f.indices.clone().into(),
                ..Default::default()
            };
            e.write_frame(&g).unwrap();
        }
    }
    out
}

/// Composited frames and delays (ms) from the library's reader and from the
/// image crate's GIF decoder; both must yield exactly `n` frames.
fn assert_matches_image_crate(bytes: &[u8], n: usize) -> Vec<u32> {
    use image::AnimationDecoder;
    let ours: Vec<(Vec<u8>, u32)> = GifFrames::new(bytes, &Limits::default())
        .unwrap()
        .map(|r| {
            let (p, ms) = r.unwrap();
            (p.as_image().pixels().to_vec(), ms)
        })
        .collect();
    let theirs: Vec<(Vec<u8>, u32)> =
        image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes))
            .unwrap()
            .into_frames()
            .map(|f| {
                let f = f.unwrap();
                let (num, den) = f.delay().numer_denom_ms();
                assert_eq!(num % den, 0);
                (f.into_buffer().into_raw(), num / den)
            })
            .collect();
    assert_eq!(ours.len(), n, "library frame count");
    assert_eq!(theirs.len(), n, "image crate frame count");
    for (i, (a, b)) in ours.iter().zip(&theirs).enumerate() {
        assert!(a.0 == b.0, "frame {i}: pixels differ from the image crate");
        assert_eq!(a.1, b.1, "frame {i}: delay differs from the image crate");
    }
    ours.into_iter().map(|f| f.1).collect()
}

fn pattern(n: usize, colours: u8, mut seed: u32) -> Vec<u8> {
    (0..n)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((seed >> 24) % colours as u32) as u8
        })
        .collect()
}

// The GIF reader draws every frame like the image crate does, on a GIF using every feature.
#[test]
fn gif_frames_match_image_crate_on_every_feature() {
    // red, green, blue, white
    let global = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255];
    let local: Vec<u8> = (0..8u8)
        .flat_map(|i| [i * 30, 255 - i * 20, i * 11])
        .collect();
    let f = |left,
             top,
             width,
             height,
             dispose,
             delay,
             transparent,
             local_palette: bool,
             interlaced,
             seed| {
        let colours = if local_palette { 8 } else { 4 };
        InFrame {
            left,
            top,
            width,
            height,
            dispose,
            delay,
            transparent,
            palette: local_palette.then(|| local.clone()),
            interlaced,
            indices: pattern(width as usize * height as usize, colours, seed),
        }
    };
    let frames = [
        f(0, 0, 9, 7, Keep, 0, None, false, false, 1), // full screen base
        f(1, 1, 4, 5, Background, 5, None, true, true, 2), // cleared after showing
        f(0, 0, 9, 7, Any, 1, Some(0), false, false, 3), // shows the cleared hole through index 0
        f(3, 2, 5, 4, Previous, 0, Some(1), true, false, 4), // undone after showing
        f(6, 4, 2, 2, Keep, 0, None, false, false, 5), // small frame over the restored canvas
        f(0, 0, 9, 7, Keep, 65_535, Some(2), true, true, 6), // partly see-through, interlaced
    ];
    let delays = assert_matches_image_crate(&build_gif(9, 7, &global, &frames), 6);
    // GIF stores hundredths of a second: ms = cs × 10
    assert_eq!(delays, vec![0, 50, 10, 0, 0, 655_350]);
}

/// A random GIF: screen up to 10 × 10, 1 to 6 frames inside the screen, each
/// with a random offset, size, disposal, delay, transparent index, palette
/// (global or local) and interlacing.
fn random_gif(seed: u64) -> (Vec<u8>, usize) {
    let mut s = seed | 1;
    let mut r = move |n: u32| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s % n as u64) as u32
    };
    let (w, h) = (1 + r(10) as u16, 1 + r(10) as u16);
    let global_colours = [0, 2, 4, 8][r(4) as usize];
    let global: Vec<u8> = (0..global_colours * 3).map(|_| r(256) as u8).collect();
    let n = 1 + r(6) as usize;
    let frames: Vec<InFrame> = (0..n)
        .map(|_| {
            let (left, top) = (r(w as u32) as u16, r(h as u32) as u16);
            let width = 1 + r((w - left) as u32) as u16;
            let height = 1 + r((h - top) as u32) as u16;
            let local = global_colours == 0 || r(2) == 0;
            let colours = if local {
                [2, 4, 8][r(3) as usize]
            } else {
                global_colours
            };
            InFrame {
                left,
                top,
                width,
                height,
                dispose: [Any, Keep, Background, Previous][r(4) as usize],
                delay: [0, 1, 2, 7, r(65_536) as u16][r(5) as usize],
                transparent: (r(2) == 0).then(|| r(colours) as u8),
                palette: local.then(|| (0..colours * 3).map(|_| r(256) as u8).collect()),
                interlaced: r(2) == 0,
                indices: (0..width as u32 * height as u32)
                    .map(|_| r(colours) as u8)
                    .collect(),
            }
        })
        .collect();
    (build_gif(w, h, &global, &frames), n)
}

proptest! {
    #![proptest_config(Config {
        cases: 200,
        rng_seed: RngSeed::Fixed(0x5eed_9a1f),
        failure_persistence: None,
        ..Config::default()
    })]

    // On random GIFs the reader gives the same frames and delays as the image crate.
    #[test]
    fn gif_frames_match_image_crate_on_random_gifs(seed in any::<u64>()) {
        let (bytes, n) = random_gif(seed);
        assert_matches_image_crate(&bytes, n);
    }
}

// -------------------------------------------------------------- gif_from_gif

// gif_from_gif keeps every frame and its delay (at least 2 hundredths), and every frame scans.
#[test]
fn gif_from_gif_keeps_frames_and_delays_and_scans() {
    // four full-screen frames, each a different stripe pattern
    let global = [200, 40, 40, 40, 160, 60, 50, 70, 200, 240, 230, 210];
    let frames: Vec<InFrame> = [0u16, 1, 3, 65_535]
        .into_iter()
        .enumerate()
        .map(|(i, delay)| InFrame {
            left: 0,
            top: 0,
            width: 90,
            height: 90,
            dispose: Keep,
            delay,
            transparent: None,
            palette: None,
            interlaced: false,
            indices: (0..90 * 90)
                .map(|k| ((k / 90 / (6 + i * 5) + i) % 4) as u8)
                .collect(),
        })
        .collect();
    let input = build_gif(90, 90, &global, &frames);
    let out = gif_from_gif(
        &Renderer::cpu(),
        &code(),
        &style(),
        &ArtOptions::default(),
        &input,
        &GifOptions::default(),
    )
    .unwrap();
    let d = read_gif(&out);
    assert_eq!(d.frames.len(), frames.len());
    // input cs -> ms = cs × 10 -> output cs = ((ms + 5) / 10) clamped to 2..=65535:
    // 0 -> 0 ms -> 0 -> 2; 1 -> 10 ms -> 1 -> 2; 3 -> 30 ms -> 3; 65535 -> 655350 ms -> 65535
    assert_eq!(
        d.frames.iter().map(|f| f.delay).collect::<Vec<_>>(),
        vec![2, 2, 3, 65_535]
    );
    for i in 0..d.frames.len() {
        common::assert_scans(&frame_image(&d, i), TEXT);
    }
}

// ------------------------------------------------------------------- limits

/// Ok/refused outcome of each item the reader yields, until it stops.
// The GIF-input shortcut gives exactly the bytes of reading each frame and pushing it by hand, for every disposal method and transparency.
#[test]
fn gif_from_gif_matches_frame_by_frame_writing() {
    let (code, style, art, options) = (
        code(),
        style(),
        ArtOptions::default(),
        GifOptions::default(),
    );
    let by_hand = |bytes: &[u8]| -> Result<Vec<u8>> {
        let mut writer = Renderer::cpu().gif_writer(&code, &style, &art, Vec::new(), &options)?;
        let mut any = false;
        for frame in GifFrames::new(bytes, &options.limits)? {
            let (picture, delay_ms) = frame?;
            writer.push_frame(&picture, delay_ms)?;
            any = true;
        }
        if !any {
            return Err(Error::UnreadableImage("GIF has no frames".into()));
        }
        writer.finish()
    };
    for seed in 0..50 {
        let (bytes, _) = random_gif(seed);
        let shortcut = gif_from_gif(&Renderer::cpu(), &code, &style, &art, &bytes, &options);
        assert!(shortcut == by_hand(&bytes), "seed {seed}");
    }
}

fn outcomes(bytes: &[u8], limits: &Limits) -> Vec<&'static str> {
    GifFrames::new(bytes, limits)
        .unwrap()
        .map(|r| match r {
            Ok(_) => "ok",
            Err(Error::LimitExceeded(_)) => "limit",
            Err(_) => "other error",
        })
        .collect()
}

fn small_frame(left: u16, top: u16, width: u16, height: u16) -> InFrame {
    InFrame {
        left,
        top,
        width,
        height,
        dispose: Keep,
        delay: 10,
        transparent: None,
        palette: None,
        interlaced: false,
        indices: vec![1; width as usize * height as usize],
    }
}

// A GIF with exactly the frame limit reads fully; one frame more is refused.
#[test]
fn gif_frames_frame_limit_is_inclusive() {
    let global = [0, 0, 0, 255, 255, 255];
    let bytes = build_gif(4, 4, &global, &[0, 1, 2].map(|_| small_frame(0, 0, 4, 4)));
    let mut l = Limits::default();
    l.max_frames = 3;
    assert_eq!(outcomes(&bytes, &l), ["ok", "ok", "ok"]);
    l.max_frames = 2;
    assert_eq!(outcomes(&bytes, &l), ["ok", "ok", "limit"]);
}

// Each frame costs its own size plus the screen size; reaching the budget exactly is allowed.
#[test]
fn gif_frames_pixel_budget_charges_frame_plus_screen() {
    // Rule from the task brief and tests/gif_input.rs: a frame costs its
    // declared width × height plus the screen's width × height.
    // Screen 10 × 8 = 80. Frames 3 × 4 = 12, 5 × 5 = 25, 2 × 3 = 6.
    // Running totals: 12 + 80 = 92; 92 + 25 + 80 = 197; 197 + 6 + 80 = 283.
    let global = [0, 0, 0, 255, 255, 255];
    let frames = [
        small_frame(1, 1, 3, 4),
        small_frame(2, 2, 5, 5),
        small_frame(7, 4, 2, 3),
    ];
    let bytes = build_gif(10, 8, &global, &frames);
    let cases: [(u64, &[&str]); 6] = [
        (283, &["ok", "ok", "ok"]),
        (282, &["ok", "ok", "limit"]),
        (197, &["ok", "ok", "limit"]),
        (196, &["ok", "limit"]), // screen-only charging (160) would let frame 2 through
        (92, &["ok", "limit"]),
        (91, &["limit"]), // frame-only charging (12) would let frame 1 through
    ];
    for (budget, want) in cases {
        let mut l = Limits::default();
        l.max_total_pixels = budget;
        assert_eq!(outcomes(&bytes, &l), want, "budget {budget}");
    }
}

// The GIF writer accepts exactly the frame and pixel limits and refuses one more.
#[test]
fn writer_input_limits_are_inclusive() {
    let push_all = |limits: Limits, pics: &[Picture]| {
        let mut o = GifOptions::default();
        o.limits = limits;
        let mut w = Renderer::cpu()
            .gif_writer(&code(), &style(), &ArtOptions::default(), Vec::new(), &o)
            .unwrap();
        pics.iter()
            .map(|p| match w.push_frame(p, 100) {
                Ok(()) => "ok",
                Err(Error::LimitExceeded(_)) => "limit",
                Err(_) => "other error",
            })
            .collect::<Vec<_>>()
    };
    let grey = [128, 128, 128, 255];
    let pics = [solid(10, 10, grey), solid(10, 10, grey), solid(5, 4, grey)];
    let mut l = Limits::default();
    l.max_frames = 3;
    assert_eq!(push_all(l, &pics), ["ok", "ok", "ok"]);
    l.max_frames = 2;
    assert_eq!(push_all(l, &pics), ["ok", "ok", "limit"]);
    // pushed pixels: 100, 200, 220
    let mut l = Limits::default();
    l.max_total_pixels = 220;
    assert_eq!(push_all(l, &pics), ["ok", "ok", "ok"]);
    l.max_total_pixels = 219;
    assert_eq!(push_all(l, &pics), ["ok", "ok", "limit"]);
}
