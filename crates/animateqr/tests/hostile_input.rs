//! Hostile input: broken, truncated, corrupted or oversized files must come
//! back as an error (never a panic, never a huge allocation), and `check()`
//! must never pass an image that holds no matching QR code.
mod common;
use animateqr::*;
use gif::DisposalMethod::{Any, Background, Keep, Previous};
use image::{ImageFormat, RgbaImage};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Allocation tracking: records the largest single allocation made by the
// current thread, so a test can prove a refused input never had its pixels
// allocated. Thread-local, so tests running in parallel do not mix.

struct Tracking;
thread_local! { static LARGEST: Cell<usize> = const { Cell::new(0) }; }

fn note(size: usize) {
    let _ = LARGEST.try_with(|m| m.set(m.get().max(size)));
}

unsafe impl GlobalAlloc for Tracking {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        note(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        note(l.size());
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new_size: usize) -> *mut u8 {
        note(new_size);
        unsafe { System.realloc(p, l, new_size) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOC: Tracking = Tracking;

/// Runs `f` and returns its result, the largest single allocation it made
/// and how long it took.
fn measured<T>(f: impl FnOnce() -> T) -> (T, usize, Duration) {
    LARGEST.with(|m| m.set(0));
    let start = Instant::now();
    let out = f();
    (out, LARGEST.with(|m| m.get()), start.elapsed())
}

/// A refusal may parse headers, but must not allocate pixel buffers: 1 MiB
/// is 1/16 of a 4096 x 4096 RGBA picture (64 MiB) and far above what the
/// header parsers need (16 KiB when measured).
const SMALL_ALLOC: usize = 1 << 20;

// ---------------------------------------------------------------------------
// Inputs

fn config(cases: u32, seed: u64) -> Config {
    Config {
        cases,
        rng_seed: RngSeed::Fixed(seed),
        failure_persistence: None,
        max_shrink_iters: 256,
        ..Config::default()
    }
}

/// Small limits so random inputs land on both sides of them.
fn small_limits() -> Limits {
    let mut l = Limits::default();
    l.max_width = 64;
    l.max_height = 64;
    l.max_frames = 8;
    l.max_total_pixels = 4096;
    l
}

/// A 16 x 16 picture of pseudo-random colours encoded by the `image` crate.
fn encoded(fmt: ImageFormat) -> Vec<u8> {
    let mut s = 1u32;
    let img = RgbaImage::from_fn(16, 16, |_, _| {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let b = s.to_le_bytes();
        image::Rgba([b[3], b[2], b[1], 255])
    });
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut out, fmt)
        .unwrap();
    out.into_inner()
}

// red, blue, green, white
const PAL: [u8; 12] = [255, 0, 0, 0, 0, 255, 0, 255, 0, 255, 255, 255];

/// (left, top, width, height, disposal 0..4, transparent palette index)
type FrameSpec = (u16, u16, u16, u16, usize, Option<u8>);

/// An animated GIF written by the `gif` crate. Frames may stick out of the
/// screen, which real files do and decoders must clip.
fn animated_gif(screen: (u16, u16), frames: &[FrameSpec]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut e = gif::Encoder::new(&mut out, screen.0, screen.1, &PAL).unwrap();
        for (i, &(left, top, w, h, d, transparent)) in frames.iter().enumerate() {
            let px: Vec<u8> = (0..w as usize * h as usize)
                .map(|k| ((k + i) % 4) as u8)
                .collect();
            let mut f = gif::Frame::from_indexed_pixels(w, h, px, transparent);
            f.left = left;
            f.top = top;
            f.dispose = [Any, Keep, Background, Previous][d];
            f.delay = 3 + i as u16;
            e.write_frame(&f).unwrap();
        }
    }
    out
}

/// A three-frame animation with partial frames, transparency, every disposal
/// and one frame sticking out of the screen.
fn base_gif() -> Vec<u8> {
    animated_gif(
        (24, 20),
        &[
            (0, 0, 24, 20, 1, None),
            (4, 4, 10, 10, 2, Some(1)),
            (18, 15, 12, 12, 3, None),
        ],
    )
}

/// A GIF written byte by byte, so it can declare sizes no encoder would
/// write. Layout from the GIF89a specification: header "GIF89a", Logical
/// Screen Descriptor (section 18: width, height as little-endian u16, packed
/// flags 0x80 = global colour table of 2 entries, background, aspect), the
/// table (2 x RGB), Image Descriptor (section 20: 0x2C, left, top, width,
/// height, packed 0), then LZW minimum code size 2 and one data sub-block
/// encoding one pixel (codes clear=4, 0, end=5 in 3 bits each, LSB first:
/// 0x44 0x01), block terminator 0, trailer 0x3B.
fn handmade_gif(screen: (u16, u16), frame: (u16, u16, u16, u16)) -> Vec<u8> {
    let mut g = b"GIF89a".to_vec();
    g.extend(screen.0.to_le_bytes());
    g.extend(screen.1.to_le_bytes());
    g.extend([0x80, 0, 0, 0, 0, 0, 255, 255, 255]);
    g.push(0x2C);
    for v in [frame.0, frame.1, frame.2, frame.3] {
        g.extend(v.to_le_bytes());
    }
    g.extend([0, 2, 2, 0x44, 0x01, 0, 0x3B]);
    g
}

fn bases() -> &'static [(ImageFormat, Vec<u8>); 4] {
    static B: OnceLock<[(ImageFormat, Vec<u8>); 4]> = OnceLock::new();
    B.get_or_init(|| {
        [
            (ImageFormat::Png, encoded(ImageFormat::Png)),
            (ImageFormat::Jpeg, encoded(ImageFormat::Jpeg)),
            (ImageFormat::Gif, base_gif()),
            (ImageFormat::WebP, encoded(ImageFormat::WebP)),
        ]
    })
}

fn base(fmt: ImageFormat) -> &'static [u8] {
    &bases().iter().find(|(f, _)| *f == fmt).unwrap().1
}

// ---------------------------------------------------------------------------
// The contract every decode must keep, whatever the bytes.

/// `Picture::decode` returns a picture inside the limits whose buffer holds
/// exactly width x height RGBA pixels, or an input error. Never anything else.
fn decode_contract(bytes: &[u8], l: &Limits) -> Option<(u32, u32)> {
    match Picture::decode(bytes, l) {
        Ok(p) => {
            let (w, h) = (p.width(), p.height());
            assert!(w >= 1 && h >= 1, "empty picture {w}x{h}");
            assert!(w <= l.max_width && h <= l.max_height, "{w}x{h} over limits");
            assert!(w as u64 * h as u64 <= l.max_total_pixels, "too many pixels");
            assert_eq!(p.as_image().pixels().len() as u64, w as u64 * h as u64 * 4);
            // whatever odd size or transparency came out, the library's own
            // fit, resize and blend turn it into an art code that scans
            let code = Code::encode("hello", &EncodeOptions::default()).unwrap();
            let art = Renderer::cpu()
                .render_art(&code, &Style::default(), &p, &ArtOptions::default())
                .unwrap();
            assert!(
                check(&art, "hello").passed,
                "art from a {w}x{h} picture does not scan"
            );
            Some((w, h))
        }
        Err(Error::UnreadableImage(_) | Error::LimitExceeded(_)) => None,
        Err(e) => panic!("decode gave an error outside the contract: {e:?}"),
    }
}

/// Reads every frame with `GifFrames`. Promises checked: errors are input
/// errors; nothing comes after an error; never more frames than the limit;
/// every frame is a full canvas of one size inside the limits.
fn read_gif(bytes: &[u8], l: &Limits) -> (Vec<(Picture, u32)>, Option<Error>) {
    let frames = match GifFrames::new(bytes, l) {
        Ok(f) => f,
        Err(e @ (Error::UnreadableImage(_) | Error::LimitExceeded(_))) => return (vec![], Some(e)),
        Err(e) => panic!("GifFrames::new gave an error outside the contract: {e:?}"),
    };
    let (mut ok, mut err) = (Vec::new(), None);
    // `take` bounds the loop even if the reader never stops.
    for item in frames.take(l.max_frames as usize + 2) {
        assert!(err.is_none(), "an item came after the error {err:?}");
        match item {
            Ok(f) => ok.push(f),
            Err(e @ (Error::UnreadableImage(_) | Error::LimitExceeded(_))) => err = Some(e),
            Err(e) => panic!("frame error outside the contract: {e:?}"),
        }
    }
    assert!(ok.len() <= l.max_frames as usize, "{} frames", ok.len());
    if let Some((first, _)) = ok.first() {
        let (w, h) = (first.width(), first.height());
        assert!(w >= 1 && h >= 1 && w <= l.max_width && h <= l.max_height);
        for (p, _) in &ok {
            assert_eq!((p.width(), p.height()), (w, h), "frames differ in size");
            assert_eq!(p.as_image().pixels().len(), w as usize * h as usize * 4);
        }
    }
    (ok, err)
}

fn is_unreadable(e: &Option<Error>) -> bool {
    matches!(e, Some(Error::UnreadableImage(_)))
}

// ---------------------------------------------------------------------------
// Random and corrupted bytes

/// Random bytes, often behind the magic number of a supported format so the
/// format's own decoder gets to parse them.
fn junk() -> impl Strategy<Value = Vec<u8>> {
    let magic = prop::sample::select(vec![
        &b""[..],
        b"\x89PNG\r\n\x1a\n",
        b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR",
        b"\xff\xd8\xff",
        b"\xff\xd8\xff\xc0\x00\x11\x08",
        b"GIF89a",
        b"GIF87a",
        b"RIFF\x00\x00\x00\x00WEBPVP8L",
        b"RIFF\x00\x00\x00\x00WEBPVP8 ",
        b"RIFF\x00\x00\x00\x00WEBPVP8X",
    ]);
    (magic, prop::collection::vec(any::<u8>(), 0..300)).prop_map(|(m, t)| [m, &t[..]].concat())
}

/// Overwrites up to 8 bytes of `base` (positions wrap around), then maybe cuts
/// the file short.
fn corrupt(base: &[u8], edits: &[(usize, u8)], cut: Option<usize>) -> Vec<u8> {
    let mut b = base.to_vec();
    for &(i, v) in edits {
        let n = b.len();
        b[i % n] = v;
    }
    if let Some(c) = cut {
        b.truncate(c % (base.len() + 1));
    }
    b
}

/// Rewrites every PNG chunk's CRC (PNG spec 5.3: CRC-32 of type and data),
/// so corrupted chunks get past the checksum and into the decoder proper.
fn fix_png_crcs(b: &mut [u8]) {
    let mut at = 8;
    while at + 12 <= b.len() {
        let len = u32::from_be_bytes(b[at..at + 4].try_into().unwrap()) as usize;
        let Some(end) = (at + 8).checked_add(len).filter(|&e| e + 4 <= b.len()) else {
            return;
        };
        let crc = crc32fast::hash(&b[at + 4..end]);
        b[end..end + 4].copy_from_slice(&crc.to_be_bytes());
        at = end + 4;
    }
}

fn edits() -> impl Strategy<Value = (Vec<(usize, u8)>, Option<usize>)> {
    (
        prop::collection::vec((any::<usize>(), any::<u8>()), 1..8),
        prop::option::weighted(0.2, any::<usize>()),
    )
}

proptest! {
    #![proptest_config(config(500, 0x5eed_0001))]

    // Any bytes at all give a picture inside the limits or an input error, never a panic.
    #[test]
    fn random_bytes_never_panic(mut bytes in junk()) {
        if bytes.starts_with(b"\x89PNG") {
            fix_png_crcs(&mut bytes); // else the checksum stops nearly all of them
        }
        decode_contract(&bytes, &small_limits());
        decode_contract(&bytes, &Limits::default());
        read_gif(&bytes, &small_limits());
    }
}

proptest! {
    #![proptest_config(config(300, 0x5eed_0002))]

    // A PNG with random bytes overwritten (checksums fixed up so the damage is read) never makes decoding panic.
    #[test]
    fn corrupted_png_never_panics((e, cut) in edits()) {
        let mut bytes = corrupt(base(ImageFormat::Png), &e, cut);
        fix_png_crcs(&mut bytes);
        decode_contract(&bytes, &small_limits());
    }

    // A JPEG with random bytes overwritten never makes decoding panic.
    #[test]
    fn corrupted_jpeg_never_panics((e, cut) in edits()) {
        decode_contract(&corrupt(base(ImageFormat::Jpeg), &e, cut), &small_limits());
    }

    // A WebP with random bytes overwritten never makes decoding panic.
    #[test]
    fn corrupted_webp_never_panics((e, cut) in edits()) {
        decode_contract(&corrupt(base(ImageFormat::WebP), &e, cut), &small_limits());
    }

    // An animated GIF with random bytes overwritten never makes decoding or frame reading panic.
    #[test]
    fn corrupted_gif_never_panics((e, cut) in edits()) {
        let bytes = corrupt(base(ImageFormat::Gif), &e, cut);
        decode_contract(&bytes, &small_limits());
        read_gif(&bytes, &small_limits());
    }
}

fn frame_spec() -> impl Strategy<Value = FrameSpec> {
    (
        0u16..24,
        0u16..24,
        1u16..24,
        1u16..24,
        0usize..4,
        prop::option::of(0u8..4),
    )
}

proptest! {
    #![proptest_config(config(500, 0x5eed_0003))]

    // A valid GIF with frames anywhere (even off the screen) gives every frame, each a full screen-sized canvas.
    #[test]
    fn gif_frames_at_any_position_are_all_read(
        screen in (1u16..16, 1u16..16),
        frames in prop::collection::vec(frame_spec(), 1..5),
    ) {
        let bytes = animated_gif(screen, &frames);
        let (ok, err) = read_gif(&bytes, &Limits::default());
        prop_assert!(err.is_none(), "{err:?}");
        prop_assert_eq!(ok.len(), frames.len());
        for (p, _) in &ok {
            prop_assert_eq!((p.width(), p.height()), (screen.0 as u32, screen.1 as u32));
        }
        decode_contract(&bytes, &Limits::default());
    }
}

// ---------------------------------------------------------------------------
// Truncation

/// Decodes every prefix of `bytes` (a valid 16 x 16 file). Promises: the
/// whole file decodes to 16 x 16; a prefix too short to hold the size is an
/// error; a prefix that decodes still reports 16 x 16 (cutting the end
/// cannot change the size in the header); the only error is
/// `UnreadableImage`. Returns how many strict prefixes decoded.
fn every_prefix(bytes: &[u8], header_len: usize) -> usize {
    let mut accepted = 0;
    for n in 0..=bytes.len() {
        match Picture::decode(&bytes[..n], &Limits::default()) {
            Ok(p) => {
                assert!(
                    n >= header_len,
                    "a {n}-byte prefix has no size, yet decoded"
                );
                assert_eq!((p.width(), p.height()), (16, 16), "prefix {n}");
                accepted += usize::from(n < bytes.len());
            }
            Err(Error::UnreadableImage(_)) => {
                assert!(n < bytes.len(), "the whole file failed to decode");
            }
            Err(e) => panic!("prefix {n}: unexpected error {e:?}"),
        }
    }
    accepted
}

// Every prefix of a valid PNG decodes to the right size or gives UnreadableImage, never a panic.
#[test]
fn truncated_png_never_panics() {
    // PNG spec 5.2 and 11.2.2: 8-byte signature, then the IHDR chunk
    // (4 length + 4 type + 13 data + 4 CRC), so the size is known at byte 33.
    let n = every_prefix(base(ImageFormat::Png), 8 + 25);
    eprintln!("PNG: {n} truncated prefixes decode");
}

// Every prefix of a valid JPEG decodes to the right size or gives UnreadableImage, never a panic.
#[test]
fn truncated_jpeg_never_panics() {
    let b = base(ImageFormat::Jpeg);
    // ITU-T T.81 B.2.2: the frame header SOF0 (FF C0) holds marker (2),
    // length (2), precision (1), height (2), width (2).
    let sof = b.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
    let n = every_prefix(b, sof + 9);
    eprintln!("JPEG: {n} truncated prefixes decode");
}

// Every prefix of a valid GIF decodes to the right size or gives UnreadableImage, never a panic.
#[test]
fn truncated_gif_never_panics() {
    // GIF89a section 17-18: "GIF89a" then the 7-byte Logical Screen Descriptor.
    let n = every_prefix(&encoded(ImageFormat::Gif), 6 + 7);
    eprintln!("GIF: {n} truncated prefixes decode");
}

// Every prefix of a valid WebP decodes to the right size or gives UnreadableImage, never a panic.
#[test]
fn truncated_webp_never_panics() {
    // WebP container: RIFF header (12) + VP8L chunk header (8); VP8L
    // bitstream: signature byte 0x2F, then 14+14 bits of size (4 bytes).
    let b = base(ImageFormat::WebP);
    assert_eq!(&b[12..16], b"VP8L");
    let n = every_prefix(b, 12 + 8 + 1 + 4);
    eprintln!("WebP: {n} truncated prefixes decode");
}

// Cutting an animated GIF short never panics and never changes the frames that were complete.
#[test]
fn truncated_gif_keeps_earlier_frames() {
    let b = base(ImageFormat::Gif);
    let (full, err) = read_gif(b, &Limits::default());
    assert!(err.is_none() && full.len() == 3, "{err:?}");
    let mut partial = 0;
    for n in 0..b.len() {
        let (frames, err) = read_gif(&b[..n], &Limits::default());
        if n < 13 {
            assert!(frames.is_empty() && is_unreadable(&err), "prefix {n}");
        }
        assert!(err.is_none() || is_unreadable(&err), "prefix {n}: {err:?}");
        assert!(frames.len() <= full.len());
        for (i, (p, delay)) in frames.iter().enumerate() {
            assert_eq!(p.as_image(), full[i].0.as_image(), "prefix {n} frame {i}");
            assert_eq!(*delay, full[i].1);
        }
        partial += usize::from(err.is_none());
    }
    eprintln!("GIF frames: {partial} truncated prefixes read without error");
}

// ---------------------------------------------------------------------------
// Huge declared sizes

type Case = (&'static str, Box<dyn Fn() -> Result<()>>);

fn decode_default(b: &[u8]) -> Result<()> {
    Picture::decode(b, &Limits::default()).map(drop)
}

fn read_all_frames(b: &[u8]) -> Result<()> {
    for f in GifFrames::new(b, &Limits::default())? {
        f?;
    }
    Ok(())
}

/// Each case must give LimitExceeded within a second, with no allocation
/// over `SMALL_ALLOC`.
#[track_caller]
fn assert_refused_cheaply(cases: Vec<Case>) {
    let mut failures = Vec::new();
    for (name, run) in &cases {
        let (r, alloc, took) = measured(run);
        if !matches!(r, Err(Error::LimitExceeded(_))) || alloc > SMALL_ALLOC || took.as_secs() >= 1
        {
            failures.push(format!("{name}: {r:?}, largest alloc {alloc} B, {took:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

// A tiny file declaring a gigantic picture is refused with LimitExceeded in under a second, without allocating its pixels.
#[test]
fn huge_declared_sizes_are_refused_cheaply() {
    // 100000 x 100000 RGBA would be 40 GB. GIF sizes are 16-bit, so 65535 x
    // 65535 (17 GB, the spec's own example) is the most a GIF can declare.
    assert_refused_cheaply(vec![
        (
            "PNG 100000x100000",
            Box::new(|| decode_default(&common::png_header_only(100_000, 100_000))),
        ),
        (
            "GIF screen 65535x65535, decode",
            Box::new(|| decode_default(&handmade_gif((65535, 65535), (0, 0, 1, 1)))),
        ),
        (
            "GIF screen 65535x65535, frames",
            Box::new(|| read_all_frames(&handmade_gif((65535, 65535), (0, 0, 1, 1)))),
        ),
        (
            "GIF frame 65535x65535 on a 4x4 screen, frames",
            Box::new(|| read_all_frames(&handmade_gif((4, 4), (0, 0, 65535, 65535)))),
        ),
    ]);
}

// A file declaring a picture just too big for the limits (5000 px a side) is refused before its 100 MB of pixels are allocated.
#[test]
fn oversized_declared_sizes_are_refused_before_allocating() {
    // 5000 is past the 4096 default yet small enough (100 MB as RGBA) that
    // a check done too late really allocates, so the allocation tracker sees
    // it; with gigantic sizes such a bug would crash instead.
    let wide_png = {
        // Real pixel data (4.9 MB as RGBA), so a decoder could fill it.
        let img = RgbaImage::from_pixel(4097, 300, image::Rgba([9, 9, 9, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, ImageFormat::Png).unwrap();
        out.into_inner()
    };
    assert_refused_cheaply(vec![
        (
            "valid PNG 4097x300",
            Box::new(move || decode_default(&wide_png)),
        ),
        (
            "PNG 5000x5000",
            Box::new(|| decode_default(&common::png_header_only(5000, 5000))),
        ),
        (
            "GIF screen 5000x5000, decode",
            Box::new(|| decode_default(&handmade_gif((5000, 5000), (0, 0, 1, 1)))),
        ),
        (
            "GIF screen 5000x5000, frames",
            Box::new(|| read_all_frames(&handmade_gif((5000, 5000), (0, 0, 1, 1)))),
        ),
        (
            "GIF frame 5000x5000 on a 4x4 screen, frames",
            Box::new(|| read_all_frames(&handmade_gif((4, 4), (0, 0, 5000, 5000)))),
        ),
    ]);
}

// A GIF frame that declares more pixels than the limits is refused by Picture::decode before its pixels are allocated.
#[test]
#[ignore = "BUG: Picture::decode allocates a GIF frame's declared size (100 MB here) before refusing it"]
fn gif_frame_size_is_checked_before_allocating_in_decode() {
    // 4x4 screen, but the first frame declares 5000 x 5000 (100 MB as RGBA)
    // and carries one pixel of data. GifFrames refuses it cheaply.
    let g = handmade_gif((4, 4), (0, 0, 5000, 5000));
    let (r, alloc, _) = measured(|| Picture::decode(&g, &Limits::default()).map(drop));
    assert!(alloc <= SMALL_ALLOC, "allocated {alloc} B, result {r:?}");
    assert!(matches!(r, Err(Error::LimitExceeded(_))), "{r:?}");
}

// A custom pixel-count limit is enforced before the picture's pixels are allocated, as Limits promises.
#[test]
#[ignore = "BUG: Picture::decode checks max_total_pixels only after decoding the whole picture"]
fn total_pixel_limit_is_checked_before_allocating() {
    let png = {
        let img = RgbaImage::from_pixel(2000, 2000, image::Rgba([9, 9, 9, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, ImageFormat::Png).unwrap();
        out.into_inner()
    };
    let mut l = Limits::default();
    l.max_total_pixels = 10_000;
    let (r, alloc, _) = measured(|| Picture::decode(&png, &l).map(drop));
    assert!(matches!(r, Err(Error::LimitExceeded(_))), "{r:?}");
    // 2000 x 2000 x 4 = 16 MB of pixels must never be allocated.
    assert!(alloc <= SMALL_ALLOC, "allocated {alloc} B before refusing");
}

// A GIF whose screen has zero size is refused as an unreadable image, not as a bad option.
#[test]
#[ignore = "BUG: Picture::decode of a 0x0 GIF returns InvalidOption instead of UnreadableImage"]
fn zero_size_gif_is_unreadable() {
    let g = handmade_gif((0, 0), (0, 0, 1, 1));
    assert!(matches!(
        GifFrames::new(&g, &Limits::default()),
        Err(Error::UnreadableImage(_))
    ));
    let r = Picture::decode(&g, &Limits::default());
    assert!(matches!(r, Err(Error::UnreadableImage(_))), "{r:?}");
}

// ---------------------------------------------------------------------------
// Raw pixel buffers

// A pixel buffer whose length is not width x height x 4 is refused with InvalidOption, and a correct one is kept as given.
#[test]
fn from_rgba_refuses_wrong_buffer_lengths() {
    for (w, h) in [(1u32, 1u32), (3, 2), (7, 5)] {
        let n = (w * h * 4) as usize;
        // n / 4 is the classic "forgot the 4 bytes per pixel" length.
        for len in [0, n - 1, n + 1, n / 4, n * 2] {
            if len == n {
                continue;
            }
            assert!(
                matches!(
                    Image::from_rgba(w, h, vec![0; len]),
                    Err(Error::InvalidOption(_))
                ),
                "{w}x{h} with {len} bytes"
            );
            assert!(
                matches!(
                    Picture::from_rgba(w, h, vec![0; len], &Limits::default()),
                    Err(Error::InvalidOption(_))
                ),
                "picture {w}x{h} with {len} bytes"
            );
        }
        // Row-major RGBA: pixel (x, y) starts at byte (y * w + x) * 4.
        let bytes: Vec<u8> = (0..n).map(|i| i as u8).collect();
        let img = Image::from_rgba(w, h, bytes.clone()).unwrap();
        let (x, y) = (w - 1, h - 1);
        let i = ((y * w + x) * 4) as usize;
        assert_eq!(
            img.pixel(x, y),
            [bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]
        );
    }
    for (w, h) in [(0, 0), (0, 3), (3, 0)] {
        assert!(matches!(
            Image::from_rgba(w, h, vec![]),
            Err(Error::InvalidOption(_))
        ));
    }
}

// Sizes whose byte count overflows 64 bits are refused with an error, never a panic or an image without pixels.
#[test]
#[ignore = "BUG: Image::from_rgba overflows computing width*height*4 (panics in debug, accepts an empty buffer in release)"]
fn from_rgba_survives_overflowing_sizes() {
    // 2^31 x 2^31 x 4 = 2^64, which wraps to 0 in u64 maths: an empty buffer
    // would "match". u32::MAX^2 x 4 also exceeds u64::MAX.
    let mut wide_open = Limits::default();
    wide_open.max_width = u32::MAX;
    wide_open.max_height = u32::MAX;
    wide_open.max_total_pixels = u64::MAX;
    for (w, h) in [(1u32 << 31, 1u32 << 31), (u32::MAX, u32::MAX)] {
        let r = catch_unwind(|| Image::from_rgba(w, h, vec![]).map(drop));
        assert!(
            matches!(r, Ok(Err(_))),
            "Image::from_rgba({w}, {h}, []) -> {r:?}"
        );
        let r = catch_unwind(|| Picture::from_rgba(w, h, vec![], &wide_open).map(drop));
        assert!(
            matches!(r, Ok(Err(_))),
            "Picture::from_rgba({w}, {h}, []) -> {r:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// check() on images that are not QR codes

// check() never panics on degenerate images and never passes them, whatever text is expected.
#[test]
fn check_survives_odd_images() {
    let sizes = [
        (0, 0),
        (0, 5),
        (5, 0),
        (1, 1),
        (2, 2),
        (1, 50),
        (50, 1),
        (3, 200),
        (10_000, 1),
        (1, 10_000),
        (4000, 3),
    ];
    let fills = [[255, 255, 255, 255], [0, 0, 0, 255], [0, 0, 0, 0]];
    let mut failures = Vec::new();
    for (w, h) in sizes {
        for fill in fills {
            let img = Image::new(w, h, fill);
            for text in ["hello", ""] {
                match catch_unwind(AssertUnwindSafe(|| check(&img, text))) {
                    Ok(r) if !r.passed && r.decoded_text.is_none() => {}
                    Ok(r) => failures.push(format!("{w}x{h} {fill:?} {text:?}: {r:?}")),
                    Err(_) => failures.push(format!("{w}x{h} {fill:?} {text:?}: panicked")),
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

proptest! {
    #![proptest_config(config(64, 0x5eed_0004))]

    // A real code with random pixels scribbled over never passes for a
    // different text, and passes for its own text only when it read it.
    #[test]
    fn check_never_passes_a_damaged_code_for_another_text(
        damage in prop::collection::vec((any::<u32>(), any::<[u8; 4]>()), 0..6000)
    ) {
        let code = Code::encode("hello", &EncodeOptions::default()).unwrap();
        let img = Renderer::cpu().render(&code, &Style::default()).unwrap();
        let (w, h) = (img.width(), img.height());
        let mut px = img.into_pixels();
        for (at, colour) in damage {
            let k = (at % (w * h)) as usize * 4;
            px[k..k + 4].copy_from_slice(&colour);
        }
        let img = Image::from_rgba(w, h, px).unwrap();
        prop_assert!(!check(&img, "hellO").passed);
        let r = check(&img, "hello");
        prop_assert!(!r.passed || r.decoded_text.as_deref() == Some("hello"), "{r:?}");
    }
}

// A valid code made fully transparent is invisible (it shows as white), so check() must fail it.
#[test]
fn check_fails_an_invisible_code() {
    let code = Code::encode("hello", &EncodeOptions::default()).unwrap();
    let img = Renderer::cpu().render(&code, &Style::default()).unwrap();
    assert!(
        check(&img, "hello").passed,
        "control: the opaque code must pass"
    );
    let (w, h) = (img.width(), img.height());
    let mut px = img.into_pixels();
    px.iter_mut().skip(3).step_by(4).for_each(|a| *a = 0);
    let invisible = Image::from_rgba(w, h, px).unwrap();
    let r = check(&invisible, "hello");
    assert!(!r.passed && r.decoded_text.is_none(), "{r:?}");
}
