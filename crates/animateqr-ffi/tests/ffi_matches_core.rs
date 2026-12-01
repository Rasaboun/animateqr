//! The C API must give the same bytes as the core library, map every error to
//! the status number written in `include/animateqr.h`, survive NULL pointers,
//! and really release what its free functions are given.
//!
//! Expected bytes come from calling the core API directly with option structs
//! filled in by hand from the field meanings documented in `animateqr.h`
//! ("0 L, 1 M, 2 Q, 3 H", "0 contain, 1 cover", format "0 PNG, 1 JPEG, 2 SVG").
use animateqr::{
    ArtOptions, Code, ColorMode, EcLevel, EncodeOptions, Fit, GifOptions, Image, Limits, Picture,
    Renderer, Style,
};
use animateqr_ffi::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ffi::CStr;
use std::ptr;

/// Counts the bytes each thread has allocated and not yet freed, so a free
/// function that does nothing shows up as a leak.
struct Counting;

thread_local! {
    static NET: Cell<isize> = const { Cell::new(0) };
}

fn add(n: isize) {
    let _ = NET.try_with(|c| c.set(c.get() + n));
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            add(l.size() as isize);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        add(-(l.size() as isize));
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

fn net() -> isize {
    NET.with(Cell::get)
}

const TEXT: &CStr = c"hello";

fn empty() -> AnimateqrBuffer {
    AnimateqrBuffer {
        data: ptr::null_mut(),
        len: 0,
    }
}

/// A buffer that is not `{NULL, 0}`, to see that failing calls reset it.
fn junk() -> AnimateqrBuffer {
    AnimateqrBuffer {
        data: ptr::NonNull::dangling().as_ptr(),
        len: 7,
    }
}

fn last_error() -> Option<String> {
    let p = animateqr_last_error();
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_owned())
}

/// Copies a returned buffer, then frees it with the API's free function.
fn take(b: AnimateqrBuffer) -> Vec<u8> {
    let v = unsafe { std::slice::from_raw_parts(b.data, b.len) }.to_vec();
    unsafe { animateqr_buffer_free(b) };
    v
}

/// The status number and last-error message of a failed call, or the bytes.
type Outcome = Result<Vec<u8>, (i32, String)>;

fn outcome(status: AnimateqrStatus, out: AnimateqrBuffer) -> Outcome {
    if status == AnimateqrStatus::Ok {
        assert_eq!(last_error(), None, "a successful call must clear the error");
        return Ok(take(out));
    }
    assert!(
        out.data.is_null() && out.len == 0,
        "failed call left {:?}",
        (out.data, out.len)
    );
    Err((
        status as i32,
        last_error().expect("failed call set no message"),
    ))
}

fn generate(text: &CStr, o: &AnimateqrOptions, format: u8, quality: u8) -> Outcome {
    unsafe {
        let r = animateqr_renderer_new();
        let mut out = junk();
        let s = animateqr_generate(r, text.as_ptr(), o, format, quality, &mut out);
        animateqr_renderer_free(r);
        outcome(s, out)
    }
}

fn generate_gif(o: &AnimateqrOptions, gif: &[u8]) -> Outcome {
    unsafe {
        let r = animateqr_renderer_new();
        let mut out = junk();
        let s = animateqr_generate_gif(r, TEXT.as_ptr(), o, gif.as_ptr(), gif.len(), &mut out);
        animateqr_renderer_free(r);
        outcome(s, out)
    }
}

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

/// The core options one C call stands for.
struct Expect {
    enc: EncodeOptions,
    style: Style,
    art: ArtOptions,
}

fn expect(set: fn(&mut Expect)) -> Expect {
    let mut e = Expect {
        enc: EncodeOptions::default(),
        style: Style::default(),
        art: ArtOptions::default(),
    };
    set(&mut e);
    e
}

#[derive(Clone, Copy, PartialEq)]
enum Call {
    /// `animateqr_generate` with this format and JPEG quality.
    Generate(u8, u8),
    /// `animateqr_generate` with `options->picture` set.
    Art(u8, u8),
    /// `animateqr_generate_gif`.
    GifInput,
    /// `animateqr_gif_writer_*` with two pushed frames.
    GifWriter,
}

struct Case {
    name: &'static str,
    call: Call,
    /// A case without the field(s) under test; the outputs must differ.
    base: Option<&'static str>,
    ffi: fn(&mut AnimateqrOptions),
    core: fn(&mut Expect),
}

fn cases() -> Vec<Case> {
    use Call::*;
    let c = |name, call, base, ffi, core| Case {
        name,
        call,
        base,
        ffi,
        core,
    };
    vec![
        c("png", Generate(0, 90), None, |_| {}, |_| {}),
        c("jpeg", Generate(1, 90), None, |_| {}, |_| {}),
        c(
            "jpeg_quality",
            Generate(1, 40),
            Some("jpeg"),
            |_| {},
            |_| {},
        ),
        c("svg", Generate(2, 90), None, |_| {}, |_| {}),
        c(
            "ec_l",
            Generate(0, 90),
            Some("png"),
            |o| o.ec_level = 0,
            |e| e.enc.ec_level = EcLevel::L,
        ),
        c(
            "ec_m",
            Generate(0, 90),
            None,
            |o| o.ec_level = 1,
            |e| e.enc.ec_level = EcLevel::M,
        ),
        c(
            "ec_q",
            Generate(0, 90),
            Some("png"),
            |o| o.ec_level = 2,
            |e| e.enc.ec_level = EcLevel::Q,
        ),
        c(
            "ec_h",
            Generate(0, 90),
            Some("png"),
            |o| o.ec_level = 3,
            |e| e.enc.ec_level = EcLevel::H,
        ),
        // "hello" fits version 1, so 3 is a real change
        c(
            "version",
            Generate(0, 90),
            Some("png"),
            |o| o.version = 3,
            |e| e.enc.version = Some(3),
        ),
        c(
            "module_px",
            Generate(0, 90),
            Some("png"),
            |o| o.module_px = 5,
            |e| e.style.module_px = 5,
        ),
        c(
            "quiet_zone",
            Generate(0, 90),
            Some("png"),
            |o| o.quiet_zone = 9,
            |e| e.style.quiet_zone = 9,
        ),
        c(
            "dark",
            Generate(0, 90),
            Some("png"),
            |o| o.dark = [32, 48, 64, 255],
            |e| e.style.dark = [32, 48, 64, 255],
        ),
        c(
            "dark_alpha",
            Generate(0, 90),
            Some("dark"),
            |o| o.dark = [32, 48, 64, 192],
            |e| e.style.dark = [32, 48, 64, 192],
        ),
        c(
            "light",
            Generate(0, 90),
            Some("png"),
            |o| o.light = [240, 232, 208, 255],
            |e| e.style.light = [240, 232, 208, 255],
        ),
        c(
            "light_alpha",
            Generate(0, 90),
            Some("png"),
            |o| o.light = [255, 255, 255, 0],
            |e| e.style.light = [255, 255, 255, 0],
        ),
        c(
            "svg_style",
            Generate(2, 90),
            Some("svg"),
            |o| o.module_px = 6,
            |e| e.style.module_px = 6,
        ),
        c("art", Art(0, 90), Some("png"), |_| {}, |_| {}),
        c(
            "art_fit",
            Art(0, 90),
            Some("art"),
            |o| o.fit = 1,
            |e| e.art.fit = Fit::Cover,
        ),
        c(
            "art_contrast",
            Art(0, 90),
            Some("art"),
            |o| o.contrast = 1.8,
            |e| e.art.contrast = 1.8,
        ),
        c(
            "art_brightness",
            Art(0, 90),
            Some("art"),
            |o| o.brightness = 0.6,
            |e| e.art.brightness = 0.6,
        ),
        c(
            "art_mono",
            Art(0, 90),
            Some("art"),
            |o| o.mono = 1,
            |e| e.art.color = ColorMode::Mono,
        ),
        // C callers may store any byte; every non-zero one means black-and-white
        c(
            "art_mono_any_nonzero_byte",
            Art(0, 90),
            Some("art"),
            |o| o.mono = 0xff,
            |e| e.art.color = ColorMode::Mono,
        ),
        // 0.3 x 8 px = 2.4 -> 2 px dots instead of 0.6 x 8 = 4.8 -> 5 px
        c(
            "art_dot_ratio",
            Art(0, 90),
            Some("art"),
            |o| o.dot_ratio = 0.3,
            |e| e.art.dot_ratio = 0.3,
        ),
        c(
            "art_jpeg",
            Art(1, 75),
            None,
            |o| o.light = [240, 232, 208, 255],
            |e| e.style.light = [240, 232, 208, 255],
        ),
        c(
            "art_svg",
            Art(2, 90),
            Some("svg"),
            |o| o.fit = 1,
            |e| e.art.fit = Fit::Cover,
        ),
        c("gif_input", GifInput, None, |_| {}, |_| {}),
        c(
            "gif_input_art",
            GifInput,
            Some("gif_input"),
            |o| {
                (o.fit, o.contrast, o.brightness, o.dot_ratio) = (1, 1.5, 0.8, 0.4);
            },
            |e| {
                e.art.fit = Fit::Cover;
                e.art.contrast = 1.5;
                e.art.brightness = 0.8;
                e.art.dot_ratio = 0.4;
            },
        ),
        c(
            "gif_input_style",
            GifInput,
            Some("gif_input"),
            |o| {
                (o.mono, o.dark, o.ec_level, o.module_px, o.quiet_zone) =
                    (1, [48, 16, 16, 255], 3, 9, 5);
            },
            |e| {
                e.art.color = ColorMode::Mono;
                e.style.dark = [48, 16, 16, 255];
                e.enc.ec_level = EcLevel::H;
                e.style.module_px = 9;
                e.style.quiet_zone = 5;
            },
        ),
        c("gif_writer", GifWriter, None, |_| {}, |_| {}),
        c(
            "gif_writer_style",
            GifWriter,
            Some("gif_writer"),
            |o| {
                (o.mono, o.dot_ratio, o.light) = (1, 0.4, [250, 240, 200, 255]);
            },
            |e| {
                e.art.color = ColorMode::Mono;
                e.art.dot_ratio = 0.4;
                e.style.light = [250, 240, 200, 255];
            },
        ),
    ]
}

const DELAYS: [u32; 2] = [30, 120];

fn ffi_bytes(c: &Case, picture: &[u8], gif: &[u8]) -> Vec<u8> {
    let mut o = animateqr_options_default();
    (c.ffi)(&mut o);
    let result = match c.call {
        Call::Generate(f, q) => generate(TEXT, &o, f, q),
        Call::Art(f, q) => {
            (o.picture, o.picture_len) = (picture.as_ptr(), picture.len());
            generate(TEXT, &o, f, q)
        }
        Call::GifInput => generate_gif(&o, gif),
        Call::GifWriter => unsafe {
            let r = animateqr_renderer_new();
            let mut w = ptr::null_mut();
            assert_eq!(
                animateqr_gif_writer_new(r, TEXT.as_ptr(), &o, &mut w),
                AnimateqrStatus::Ok
            );
            for (k, delay) in DELAYS.into_iter().enumerate() {
                let f = frame(k as u32);
                let s = animateqr_gif_writer_push_frame(w, f.as_ptr(), 40, 30, delay);
                assert_eq!(s, AnimateqrStatus::Ok);
            }
            let mut out = junk();
            let s = animateqr_gif_writer_finish(w, &mut out);
            animateqr_renderer_free(r);
            outcome(s, out)
        },
    };
    result.unwrap_or_else(|e| panic!("{}: {e:?}", c.name))
}

fn core_bytes(c: &Case, picture: &[u8], gif: &[u8]) -> Vec<u8> {
    let e = expect(c.core);
    let code = Code::encode("hello", &e.enc).unwrap();
    let r = Renderer::cpu();
    let (format, quality, pic) = match c.call {
        Call::Generate(f, q) => (f, q, None),
        Call::Art(f, q) => (
            f,
            q,
            Some(Picture::decode(picture, &Limits::default()).unwrap()),
        ),
        Call::GifInput => {
            return animateqr::gif_from_gif(
                &r,
                &code,
                &e.style,
                &e.art,
                gif,
                &GifOptions::default(),
            )
            .unwrap();
        }
        Call::GifWriter => {
            let mut w = r
                .gif_writer(&code, &e.style, &e.art, Vec::new(), &GifOptions::default())
                .unwrap();
            for (k, delay) in DELAYS.into_iter().enumerate() {
                let p = Picture::from_rgba(40, 30, frame(k as u32), &Limits::default()).unwrap();
                w.push_frame(&p, delay).unwrap();
            }
            return w.finish().unwrap();
        }
    };
    if format == 2 {
        return match &pic {
            Some(p) => animateqr::svg_art(&code, &e.style, p, &e.art),
            None => animateqr::svg(&code, &e.style),
        }
        .unwrap()
        .into_bytes();
    }
    let img = match &pic {
        Some(p) => r.render_art(&code, &e.style, p, &e.art),
        None => r.render(&code, &e.style),
    }
    .unwrap();
    if format == 0 {
        animateqr::png(&img).unwrap()
    } else {
        animateqr::jpeg(&img, quality).unwrap()
    }
}

// For every option combination tested (PNG, JPEG, SVG, art, GIF input, pushed frames), the C API returns byte for byte what the core library makes.
#[test]
fn c_api_output_is_byte_identical_to_core() {
    let (picture, gif) = (picture_png(), input_gif());
    let mismatched: Vec<_> = cases()
        .iter()
        .filter(|c| ffi_bytes(c, &picture, &gif) != core_bytes(c, &picture, &gif))
        .map(|c| c.name)
        .collect();
    assert!(
        mismatched.is_empty(),
        "C API differs from core: {mismatched:?}"
    );
}

// Every option field changes the C API's output compared with leaving it at its default, so a field the C API silently ignores is caught.
#[test]
fn every_option_field_changes_the_output() {
    let (picture, gif) = (picture_png(), input_gif());
    let cases = cases();
    let out: std::collections::HashMap<_, _> = cases
        .iter()
        .map(|c| (c.name, ffi_bytes(c, &picture, &gif)))
        .collect();
    let ignored: Vec<_> = cases
        .iter()
        .filter_map(|c| Some((c.name, c.base?)))
        .filter(|(name, base)| out[name] == out[base])
        .collect();
    assert!(ignored.is_empty(), "field had no effect: {ignored:?}");
}

// Every kind of core error comes back as the status number written in animateqr.h, with the core's own error message, and the next successful call clears that message.
#[test]
fn errors_map_to_documented_status_codes() {
    let picture = picture_png();
    let code = |enc: &EncodeOptions| Code::encode("hello", enc);
    let decode = |bytes: &[u8], limits: &Limits| Picture::decode(bytes, limits).unwrap_err();
    let mut narrow = Limits::default();
    narrow.max_width = 63;
    let small_px = {
        let mut s = Style::default();
        s.module_px = 2;
        Renderer::cpu()
            .render(&code(&EncodeOptions::default()).unwrap(), &s)
            .unwrap_err()
    };
    let mut v1 = EncodeOptions::default();
    v1.version = Some(1);
    // ISO/IEC 18004:2015 Table 7: version 1-M holds 14 bytes; this is 20
    let too_long = Code::encode("twenty bytes of text", &v1).unwrap_err();
    let jpeg_q0 = animateqr::jpeg(&Image::new(1, 1, [0; 4]), 0).unwrap_err();
    let not_image = b"not an image".to_vec();

    // (what, status number from animateqr.h, text, picture, options, format, quality, core error)
    type Row<'a> = (
        &'a str,
        i32,
        &'a CStr,
        Option<&'a [u8]>,
        fn(&mut AnimateqrOptions),
        u8,
        u8,
        animateqr::Error,
    );
    let rows: [Row; 5] = [
        (
            "module_px 2",
            1,
            TEXT,
            None,
            |o| o.module_px = 2,
            0,
            90,
            small_px,
        ),
        ("jpeg quality 0", 1, TEXT, None, |_| {}, 1, 0, jpeg_q0),
        (
            "text too long",
            2,
            c"twenty bytes of text",
            None,
            |o| o.version = 1,
            0,
            90,
            too_long,
        ),
        (
            "picture over max_width",
            3,
            TEXT,
            Some(&picture),
            |o| o.max_width = 63,
            0,
            90,
            decode(&picture, &narrow),
        ),
        (
            "not an image",
            4,
            TEXT,
            Some(&not_image),
            |_| {},
            0,
            90,
            decode(&not_image, &Limits::default()),
        ),
    ];
    for (what, number, text, pic, set, format, quality, core) in rows {
        let mut o = animateqr_options_default();
        if let Some(p) = pic {
            (o.picture, o.picture_len) = (p.as_ptr(), p.len());
        }
        set(&mut o);
        let got = generate(text, &o, format, quality);
        assert_eq!(got, Err((number, core.to_string())), "{what}");
        // and a successful call clears the message (checked inside `outcome`)
        generate(TEXT, &animateqr_options_default(), 0, 90).unwrap();
    }
    // the same mapping for GIF input that is not a GIF
    let not_gif = generate_gif(&animateqr_options_default(), b"GIF89a broken");
    let core = animateqr::gif_from_gif(
        &Renderer::cpu(),
        &code(&EncodeOptions::default()).unwrap(),
        &Style::default(),
        &ArtOptions::default(),
        b"GIF89a broken",
        &GifOptions::default(),
    )
    .unwrap_err();
    assert_eq!(not_gif, Err((4, core.to_string())));
}

// Values only the C API can get wrong (an EC level, fit, format or float out of range) are refused with INVALID_ARGUMENT (1) and a message naming the field.
#[test]
fn out_of_range_fields_are_invalid_arguments() {
    let picture = picture_png();
    type Set = fn(&mut AnimateqrOptions);
    let rows: [(&str, u8, Set); 5] = [
        ("ec_level", 0, |o| o.ec_level = 4),
        ("fit", 0, |o| o.fit = 2),
        ("format", 3, |_| {}),
        ("contrast", 0, |o| o.contrast = f32::NAN),
        ("dot_ratio", 0, |o| o.dot_ratio = 1.5),
    ];
    for (field, format, set) in rows {
        let mut o = animateqr_options_default();
        (o.picture, o.picture_len) = (picture.as_ptr(), picture.len());
        set(&mut o);
        let (number, message) = generate(TEXT, &o, format, 90).unwrap_err();
        assert_eq!(number, 1, "{field}");
        assert!(message.contains(field), "{field}: {message}");
    }
}

// Each size limit in the options reaches the core: an input exactly at the limit is accepted and one pixel or frame over it is refused with LIMIT_EXCEEDED (3).
#[test]
fn every_limit_field_reaches_the_core() {
    let (picture, gif) = (picture_png(), input_gif());
    // the picture is 64 x 48 = 3072 pixels; the GIF has 2 frames
    type SetLimit = fn(&mut AnimateqrOptions, bool);
    let rows: [(&str, SetLimit); 4] = [
        ("max_width", |o, over| {
            o.max_width = if over { 63 } else { 64 }
        }),
        ("max_height", |o, over| {
            o.max_height = if over { 47 } else { 48 }
        }),
        ("max_total_pixels", |o, over| {
            o.max_total_pixels = if over { 3071 } else { 3072 }
        }),
        ("max_frames", |o, over| {
            o.max_frames = if over { 1 } else { 2 }
        }),
    ];
    for (field, set) in rows {
        for over in [false, true] {
            let mut o = animateqr_options_default();
            set(&mut o, over);
            let got = if field == "max_frames" {
                generate_gif(&o, &gif)
            } else {
                (o.picture, o.picture_len) = (picture.as_ptr(), picture.len());
                generate(TEXT, &o, 0, 90)
            };
            match (over, got) {
                (false, Ok(_)) => {}
                (true, Err((3, _))) => {}
                (_, got) => panic!("{field} over={over}: {:?}", got.map(|b| b.len())),
            }
        }
    }
    // pushed frames are held to the writer's limits too
    unsafe {
        let r = animateqr_renderer_new();
        let mut o = animateqr_options_default();
        o.max_frames = 1;
        let mut w = ptr::null_mut();
        assert_eq!(
            animateqr_gif_writer_new(r, TEXT.as_ptr(), &o, &mut w),
            AnimateqrStatus::Ok
        );
        let f = frame(0);
        assert_eq!(
            animateqr_gif_writer_push_frame(w, f.as_ptr(), 40, 30, 50) as i32,
            0
        );
        assert_eq!(
            animateqr_gif_writer_push_frame(w, f.as_ptr(), 40, 30, 50) as i32,
            3
        );
        animateqr_gif_writer_free(w);
        animateqr_renderer_free(r);
    }
}

// Passing NULL for any pointer argument of any function returns INVALID_ARGUMENT (1) with a message naming that argument and resets the output, instead of crashing.
#[test]
fn null_pointers_give_invalid_argument() {
    let gif = input_gif();
    let named = |status: AnimateqrStatus, arg: &str| {
        assert_eq!(status as i32, 1, "NULL {arg}");
        let msg = last_error().unwrap_or_default();
        assert!(msg.contains(arg), "NULL {arg}: {msg:?}");
    };
    unsafe {
        let r = animateqr_renderer_new();
        assert!(!r.is_null());
        let o = animateqr_options_default();
        let (t, nr, nt, no) = (TEXT.as_ptr(), ptr::null(), ptr::null(), ptr::null());

        type BufferCall<'a> = &'a dyn Fn(&mut AnimateqrBuffer) -> AnimateqrStatus;
        let buffer_cases: [(&str, BufferCall); 7] = [
            ("renderer", &|out| animateqr_generate(nr, t, &o, 0, 90, out)),
            ("text", &|out| animateqr_generate(r, nt, &o, 0, 90, out)),
            ("options", &|out| animateqr_generate(r, t, no, 0, 90, out)),
            ("renderer", &|out| {
                animateqr_generate_gif(nr, t, &o, gif.as_ptr(), gif.len(), out)
            }),
            ("text", &|out| {
                animateqr_generate_gif(r, nt, &o, gif.as_ptr(), gif.len(), out)
            }),
            ("options", &|out| {
                animateqr_generate_gif(r, t, no, gif.as_ptr(), gif.len(), out)
            }),
            ("gif", &|out| {
                animateqr_generate_gif(r, t, &o, ptr::null(), 10, out)
            }),
        ];
        for (arg, call) in buffer_cases {
            let mut out = junk();
            named(call(&mut out), arg);
            assert!(
                out.data.is_null() && out.len == 0,
                "NULL {arg}: out not reset"
            );
        }
        named(animateqr_generate(r, t, &o, 0, 90, ptr::null_mut()), "out");
        let gif_out = ptr::null_mut();
        named(
            animateqr_generate_gif(r, t, &o, gif.as_ptr(), gif.len(), gif_out),
            "out",
        );

        type WriterCall<'a> = &'a dyn Fn(&mut *mut AnimateqrGifWriter) -> AnimateqrStatus;
        let writer_cases: [(&str, WriterCall); 3] = [
            ("renderer", &|w| animateqr_gif_writer_new(nr, t, &o, w)),
            ("text", &|w| animateqr_gif_writer_new(r, nt, &o, w)),
            ("options", &|w| animateqr_gif_writer_new(r, t, no, w)),
        ];
        for (arg, call) in writer_cases {
            let mut w = ptr::NonNull::dangling().as_ptr();
            named(call(&mut w), arg);
            assert!(w.is_null(), "NULL {arg}: writer out not reset");
        }
        named(animateqr_gif_writer_new(r, t, &o, ptr::null_mut()), "out");

        let f = frame(0);
        named(
            animateqr_gif_writer_push_frame(ptr::null_mut(), f.as_ptr(), 40, 30, 50),
            "writer",
        );
        let mut w = ptr::null_mut();
        assert_eq!(
            animateqr_gif_writer_new(r, t, &o, &mut w),
            AnimateqrStatus::Ok
        );
        named(
            animateqr_gif_writer_push_frame(w, ptr::null(), 40, 30, 50),
            "rgba",
        );
        animateqr_gif_writer_free(w);
        let mut out = junk();
        named(
            animateqr_gif_writer_finish(ptr::null_mut(), &mut out),
            "writer",
        );
        assert!(
            out.data.is_null() && out.len == 0,
            "NULL writer: out not reset"
        );

        let png = generate(TEXT, &o, 0, 90).unwrap();
        let mut passed = true;
        named(animateqr_check(ptr::null(), 10, t, &mut passed), "image");
        assert!(!passed, "NULL image: passed not reset");
        named(
            animateqr_check(png.as_ptr(), png.len(), nt, &mut passed),
            "text",
        );
        named(
            animateqr_check(png.as_ptr(), png.len(), t, ptr::null_mut()),
            "passed",
        );

        // the free functions ignore NULL
        animateqr_renderer_free(ptr::null_mut());
        animateqr_gif_writer_free(ptr::null_mut());
        animateqr_buffer_free(empty());
        animateqr_renderer_free(r);
    }
}

// The free functions really give memory back: a returned buffer, an unfinished GIF writer, and a writer whose finish call failed all leave nothing allocated.
#[test]
fn free_functions_release_memory() {
    unsafe {
        let r = animateqr_renderer_new();
        let o = animateqr_options_default();
        // a successful call also clears (frees) any last-error message
        let png_round_trip = || {
            let mut out = empty();
            assert_eq!(
                animateqr_generate(r, TEXT.as_ptr(), &o, 0, 90, &mut out),
                AnimateqrStatus::Ok
            );
            animateqr_buffer_free(out);
        };
        png_round_trip(); // one-time allocations happen here, not below
        let base = net();

        let mut out = empty();
        assert_eq!(
            animateqr_generate(r, TEXT.as_ptr(), &o, 0, 90, &mut out),
            AnimateqrStatus::Ok
        );
        assert!(
            net() - base >= out.len as isize,
            "the buffer should be live"
        );
        animateqr_buffer_free(out);
        assert_eq!(net() - base, 0, "animateqr_buffer_free leaked");

        let mut w = ptr::null_mut();
        assert_eq!(
            animateqr_gif_writer_new(r, TEXT.as_ptr(), &o, &mut w),
            AnimateqrStatus::Ok
        );
        assert!(net() > base, "the writer should be live");
        animateqr_gif_writer_free(w);
        assert_eq!(net() - base, 0, "animateqr_gif_writer_free leaked");

        // "Always frees writer, even on error" (animateqr.h)
        assert_eq!(
            animateqr_gif_writer_new(r, TEXT.as_ptr(), &o, &mut w),
            AnimateqrStatus::Ok
        );
        assert_eq!(animateqr_gif_writer_finish(w, ptr::null_mut()) as i32, 1);
        png_round_trip();
        assert_eq!(net() - base, 0, "a failed finish leaked the writer");
        animateqr_renderer_free(r);
    }
}
