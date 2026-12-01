//! C API for animateqr. Every function catches panics and reports errors as
//! an [`AnimateqrStatus`] plus a message from [`animateqr_last_error`].

use animateqr::{
    ArtOptions, Code, ColorMode, EcLevel, EncodeOptions, Error, Fit, GifOptions, GifWriter, Limits,
    Picture, Renderer, Style,
};
use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;

/// Bytes owned by animateqr. Free with [`animateqr_buffer_free`].
#[repr(C)]
pub struct AnimateqrBuffer {
    pub data: *mut u8,
    pub len: usize,
}

/// Result of every call that can fail.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimateqrStatus {
    Ok = 0,
    InvalidArgument = 1,
    DataTooLong = 2,
    LimitExceeded = 3,
    UnreadableImage = 4,
    EncodeFailed = 5,
    Panic = 6,
}

/// Options for every call. Start from [`animateqr_options_default`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AnimateqrOptions {
    /// 0 L, 1 M, 2 Q, 3 H.
    pub ec_level: u8,
    /// QR version 1..=40; 0 picks the smallest that fits.
    pub version: u8,
    pub module_px: u32,
    pub quiet_zone: u32,
    /// RGBA.
    pub dark: [u8; 4],
    /// RGBA.
    pub light: [u8; 4],
    /// Encoded picture (PNG, JPEG, GIF, WebP) for an art code; NULL for a
    /// basic code. Ignored by the GIF calls.
    pub picture: *const u8,
    pub picture_len: usize,
    /// 0 contain, 1 cover.
    pub fit: u8,
    pub contrast: f32,
    pub brightness: f32,
    // A byte, not a C `bool`: a `bool` holding anything but 0 or 1 is
    // undefined behaviour in Rust.
    /// 0 colour; any other value black-and-white.
    pub mono: u8,
    pub dot_ratio: f32,
    pub max_width: u32,
    pub max_height: u32,
    pub max_frames: u32,
    pub max_total_pixels: u64,
}

/// Draws codes. Create with [`animateqr_renderer_new`].
pub struct AnimateqrRenderer(Renderer);

/// An animated GIF being written. Create with [`animateqr_gif_writer_new`].
pub struct AnimateqrGifWriter {
    writer: GifWriter<Vec<u8>>,
    limits: Limits,
}

thread_local! {
    static LAST_ERROR: RefCell<Option<CString>> = const { RefCell::new(None) };
}

fn set_last_error(message: Option<String>) {
    let message = message.map(|m| CString::new(m.replace('\0', "")).unwrap_or_default());
    LAST_ERROR.with(|e| *e.borrow_mut() = message);
}

/// Runs `f`, turning a panic into `on_panic` and a last-error message.
fn guard<T>(on_panic: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|payload| {
        let msg = payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        set_last_error(Some(format!("internal error (panic): {msg}")));
        on_panic
    })
}

/// Runs a fallible call: clears the last error, then records any failure.
fn status(f: impl FnOnce() -> animateqr::Result<()>) -> AnimateqrStatus {
    guard(AnimateqrStatus::Panic, || {
        set_last_error(None);
        let Err(e) = f() else {
            return AnimateqrStatus::Ok;
        };
        set_last_error(Some(e.to_string()));
        match e {
            Error::InvalidOption(_) => AnimateqrStatus::InvalidArgument,
            Error::DataTooLong => AnimateqrStatus::DataTooLong,
            Error::LimitExceeded(_) => AnimateqrStatus::LimitExceeded,
            Error::UnreadableImage(_) => AnimateqrStatus::UnreadableImage,
            Error::Encode(_) => AnimateqrStatus::EncodeFailed,
            // Error is non_exhaustive; a new variant should get its own status.
            _ => AnimateqrStatus::EncodeFailed,
        }
    })
}

fn bad(what: &'static str) -> Error {
    Error::InvalidOption(what)
}

/// # Safety
/// `p` is NULL or valid for reads of `T`.
unsafe fn arg<'a, T>(p: *const T, what: &'static str) -> animateqr::Result<&'a T> {
    unsafe { p.as_ref() }.ok_or(bad(what))
}

/// # Safety
/// `p` is NULL or valid for writes of `T`.
unsafe fn out_arg<'a, T>(p: *mut T, what: &'static str) -> animateqr::Result<&'a mut T> {
    unsafe { p.as_mut() }.ok_or(bad(what))
}

/// # Safety
/// `p` is NULL or valid for reads of `len` bytes.
unsafe fn bytes<'a>(p: *const u8, len: usize, what: &'static str) -> animateqr::Result<&'a [u8]> {
    if p.is_null() {
        return Err(bad(what));
    }
    Ok(unsafe { std::slice::from_raw_parts(p, len) })
}

/// # Safety
/// `p` is NULL or a NUL-terminated string.
unsafe fn text<'a>(p: *const c_char) -> animateqr::Result<&'a str> {
    if p.is_null() {
        return Err(bad("text must not be NULL"));
    }
    unsafe { CStr::from_ptr(p) }
        .to_str()
        .map_err(|_| bad("text must be UTF-8"))
}

fn buffer(v: Vec<u8>) -> AnimateqrBuffer {
    let b = v.into_boxed_slice();
    let len = b.len();
    AnimateqrBuffer {
        data: Box::into_raw(b).cast(),
        len,
    }
}

const EMPTY: AnimateqrBuffer = AnimateqrBuffer {
    data: ptr::null_mut(),
    len: 0,
};

/// The core values an [`AnimateqrOptions`] stands for.
struct Parsed {
    code: Code,
    style: Style,
    art: ArtOptions,
    limits: Limits,
}

fn parse(text: &str, o: &AnimateqrOptions) -> animateqr::Result<Parsed> {
    let mut encode = EncodeOptions::default();
    encode.ec_level = match o.ec_level {
        0 => EcLevel::L,
        1 => EcLevel::M,
        2 => EcLevel::Q,
        3 => EcLevel::H,
        _ => return Err(bad("ec_level must be 0..=3")),
    };
    encode.version = (o.version != 0).then_some(o.version);
    let mut style = Style::default();
    style.module_px = o.module_px;
    style.quiet_zone = o.quiet_zone;
    style.dark = o.dark;
    style.light = o.light;
    let mut art = ArtOptions::default();
    art.fit = match o.fit {
        0 => Fit::Contain,
        1 => Fit::Cover,
        _ => return Err(bad("fit must be 0 (contain) or 1 (cover)")),
    };
    art.contrast = o.contrast;
    art.brightness = o.brightness;
    art.color = if o.mono != 0 {
        ColorMode::Mono
    } else {
        ColorMode::Color
    };
    art.dot_ratio = o.dot_ratio;
    let mut limits = Limits::default();
    limits.max_width = o.max_width;
    limits.max_height = o.max_height;
    limits.max_frames = o.max_frames;
    limits.max_total_pixels = o.max_total_pixels;
    Ok(Parsed {
        code: Code::encode(text, &encode)?,
        style,
        art,
        limits,
    })
}

/// The library defaults: EC level M, automatic version, black on white,
/// 8 px modules, 4-module margin, no picture, default limits.
#[unsafe(no_mangle)]
pub extern "C" fn animateqr_options_default() -> AnimateqrOptions {
    let (style, art, limits) = (Style::default(), ArtOptions::default(), Limits::default());
    AnimateqrOptions {
        ec_level: EcLevel::default() as u8,
        version: 0,
        module_px: style.module_px,
        quiet_zone: style.quiet_zone,
        dark: style.dark,
        light: style.light,
        picture: ptr::null(),
        picture_len: 0,
        fit: art.fit as u8,
        contrast: art.contrast,
        brightness: art.brightness,
        mono: u8::from(art.color == ColorMode::Mono),
        dot_ratio: art.dot_ratio,
        max_width: limits.max_width,
        max_height: limits.max_height,
        max_frames: limits.max_frames,
        max_total_pixels: limits.max_total_pixels,
    }
}

/// A new renderer, or NULL on internal error. Free with
/// [`animateqr_renderer_free`].
#[unsafe(no_mangle)]
pub extern "C" fn animateqr_renderer_new() -> *mut AnimateqrRenderer {
    guard(ptr::null_mut(), || {
        Box::into_raw(Box::new(AnimateqrRenderer(Renderer::cpu())))
    })
}

/// Frees a renderer. NULL is ignored.
///
/// # Safety
/// `renderer` is NULL or came from [`animateqr_renderer_new`] and is not
/// used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn animateqr_renderer_free(renderer: *mut AnimateqrRenderer) {
    guard((), || {
        if !renderer.is_null() {
            drop(unsafe { Box::from_raw(renderer) });
        }
    })
}

/// Draws `text` as a code: a basic code, or an art code when
/// `options->picture` is set. `format` is 0 PNG, 1 JPEG (`jpeg_quality`
/// 1..=100), 2 SVG (UTF-8, no trailing NUL). On success `*out` holds the
/// file; free it with [`animateqr_buffer_free`]. Every call that fills an
/// `out` buffer first sets it to `{NULL, 0}`, so free an earlier buffer
/// before reusing its variable.
///
/// # Safety
/// Pointers are NULL or valid: `text` NUL-terminated, `options->picture`
/// readable for `picture_len` bytes, `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn animateqr_generate(
    renderer: *const AnimateqrRenderer,
    text: *const c_char,
    options: *const AnimateqrOptions,
    format: u8,
    jpeg_quality: u8,
    out: *mut AnimateqrBuffer,
) -> AnimateqrStatus {
    status(|| {
        let out = unsafe { out_arg(out, "out must not be NULL") }?;
        *out = EMPTY;
        let renderer = &unsafe { arg(renderer, "renderer must not be NULL") }?.0;
        let text = unsafe { self::text(text) }?;
        let o = unsafe { arg(options, "options must not be NULL") }?;
        if format > 2 {
            return Err(bad("format must be 0 (png), 1 (jpeg) or 2 (svg)"));
        }
        let p = parse(text, o)?;
        let picture = if o.picture.is_null() {
            None
        } else {
            let bytes = unsafe { bytes(o.picture, o.picture_len, "picture") }?;
            Some(Picture::decode(bytes, &p.limits)?)
        };
        let file = if format == 2 {
            match &picture {
                None => animateqr::svg(&p.code, &p.style)?,
                Some(pic) => animateqr::svg_art(&p.code, &p.style, pic, &p.art)?,
            }
            .into_bytes()
        } else {
            let image = match &picture {
                None => renderer.render(&p.code, &p.style)?,
                Some(pic) => renderer.render_art(&p.code, &p.style, pic, &p.art)?,
            };
            if format == 0 {
                animateqr::png(&image)?
            } else {
                animateqr::jpeg(&image, jpeg_quality)?
            }
        };
        *out = buffer(file);
        Ok(())
    })
}

/// Blends every frame of the GIF in `gif` into an art code of `text` and
/// writes the animated GIF to `*out`. `options->picture` is ignored.
///
/// # Safety
/// Pointers are NULL or valid: `text` NUL-terminated, `gif` readable for
/// `gif_len` bytes, `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn animateqr_generate_gif(
    renderer: *const AnimateqrRenderer,
    text: *const c_char,
    options: *const AnimateqrOptions,
    gif: *const u8,
    gif_len: usize,
    out: *mut AnimateqrBuffer,
) -> AnimateqrStatus {
    status(|| {
        let out = unsafe { out_arg(out, "out must not be NULL") }?;
        *out = EMPTY;
        let renderer = &unsafe { arg(renderer, "renderer must not be NULL") }?.0;
        let text = unsafe { self::text(text) }?;
        let o = unsafe { arg(options, "options must not be NULL") }?;
        let gif = unsafe { bytes(gif, gif_len, "gif must not be NULL") }?;
        let p = parse(text, o)?;
        let mut gif_options = GifOptions::default();
        gif_options.limits = p.limits;
        let file = animateqr::gif_from_gif(renderer, &p.code, &p.style, &p.art, gif, &gif_options)?;
        *out = buffer(file);
        Ok(())
    })
}

/// Starts an animated GIF of `text`; every pushed frame becomes the picture
/// of an art code. `options->picture` is ignored. On success `*out` holds a
/// writer to finish with [`animateqr_gif_writer_finish`] or drop with
/// [`animateqr_gif_writer_free`].
///
/// # Safety
/// Pointers are NULL or valid: `text` NUL-terminated, `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn animateqr_gif_writer_new(
    renderer: *const AnimateqrRenderer,
    text: *const c_char,
    options: *const AnimateqrOptions,
    out: *mut *mut AnimateqrGifWriter,
) -> AnimateqrStatus {
    status(|| {
        let out = unsafe { out_arg(out, "out must not be NULL") }?;
        *out = ptr::null_mut();
        let renderer = &unsafe { arg(renderer, "renderer must not be NULL") }?.0;
        let text = unsafe { self::text(text) }?;
        let o = unsafe { arg(options, "options must not be NULL") }?;
        let p = parse(text, o)?;
        let mut gif_options = GifOptions::default();
        gif_options.limits = p.limits;
        let writer = renderer.gif_writer(&p.code, &p.style, &p.art, Vec::new(), &gif_options)?;
        *out = Box::into_raw(Box::new(AnimateqrGifWriter {
            writer,
            limits: p.limits,
        }));
        Ok(())
    })
}

/// Adds a `width` × `height` RGBA8 frame (row-major, 4 bytes per pixel)
/// shown for `delay_ms`.
///
/// # Safety
/// `writer` is NULL or a live writer; `rgba` is NULL or readable for
/// `width * height * 4` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn animateqr_gif_writer_push_frame(
    writer: *mut AnimateqrGifWriter,
    rgba: *const u8,
    width: u32,
    height: u32,
    delay_ms: u32,
) -> AnimateqrStatus {
    status(|| {
        let w = unsafe { out_arg(writer, "writer must not be NULL") }?;
        // Refuse oversized frames before copying them.
        let pixels = width as u64 * height as u64;
        if width > w.limits.max_width
            || height > w.limits.max_height
            || pixels > w.limits.max_total_pixels
        {
            return Err(Error::LimitExceeded(
                "frame is larger than the limits allow",
            ));
        }
        let len = pixels
            .checked_mul(4)
            .and_then(|n| usize::try_from(n).ok())
            .ok_or(Error::LimitExceeded("frame is too large for this platform"))?;
        let pixels = unsafe { bytes(rgba, len, "rgba must not be NULL") }?.to_vec();
        let frame = Picture::from_rgba(width, height, pixels, &w.limits)?;
        w.writer.push_frame(&frame, delay_ms)
    })
}

/// Finishes the GIF into `*out`. Always frees `writer`, even on error.
///
/// # Safety
/// `writer` is NULL or a live writer, not used again; `out` is NULL or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn animateqr_gif_writer_finish(
    writer: *mut AnimateqrGifWriter,
    out: *mut AnimateqrBuffer,
) -> AnimateqrStatus {
    status(|| {
        // Own the writer first so every path below frees it.
        let writer = (!writer.is_null()).then(|| unsafe { Box::from_raw(writer) });
        let out = unsafe { out_arg(out, "out must not be NULL") }?;
        *out = EMPTY;
        let writer = writer.ok_or(bad("writer must not be NULL"))?;
        *out = buffer(writer.writer.finish()?);
        Ok(())
    })
}

/// Frees a writer without finishing it. NULL is ignored.
///
/// # Safety
/// `writer` is NULL or a live writer, not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn animateqr_gif_writer_free(writer: *mut AnimateqrGifWriter) {
    guard((), || {
        if !writer.is_null() {
            drop(unsafe { Box::from_raw(writer) });
        }
    })
}

/// Decodes the picture in `image` (PNG, JPEG, GIF, WebP) and sets `*passed`
/// to whether a QR code in it reads back as `expected_text`.
///
/// # Safety
/// Pointers are NULL or valid: `image` readable for `len` bytes,
/// `expected_text` NUL-terminated, `passed` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn animateqr_check(
    image: *const u8,
    len: usize,
    expected_text: *const c_char,
    passed: *mut bool,
) -> AnimateqrStatus {
    status(|| {
        let passed = unsafe { out_arg(passed, "passed must not be NULL") }?;
        *passed = false;
        let image = unsafe { bytes(image, len, "image must not be NULL") }?;
        let expected = unsafe { text(expected_text) }?;
        let picture = Picture::decode(image, &Limits::for_check())?;
        *passed = animateqr::check(picture.as_image(), expected).passed;
        Ok(())
    })
}

/// Frees a buffer returned by animateqr. A buffer with NULL `data` is
/// ignored.
///
/// # Safety
/// `buffer` came from animateqr and is not freed twice.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn animateqr_buffer_free(buffer: AnimateqrBuffer) {
    guard((), || {
        if !buffer.data.is_null() {
            drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(buffer.data, buffer.len)) });
        }
    })
}

/// The message of the last error on this thread, or NULL if the last call
/// that returns a status succeeded. Valid until the next animateqr call on
/// this thread.
#[unsafe(no_mangle)]
pub extern "C" fn animateqr_last_error() -> *const c_char {
    guard(ptr::null(), || {
        LAST_ERROR.with(|e| e.borrow().as_ref().map_or(ptr::null(), |s| s.as_ptr()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panic_becomes_status_and_message() {
        let status = status(|| -> animateqr::Result<()> { panic!("boom") });
        assert_eq!(status, AnimateqrStatus::Panic);
        let msg = unsafe { CStr::from_ptr(animateqr_last_error()) };
        assert!(msg.to_str().unwrap().contains("boom"));
    }
}
