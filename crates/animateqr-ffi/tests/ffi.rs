use animateqr_ffi::*;
use std::ptr;

#[test]
fn generate_png_and_check() {
    unsafe {
        let r = animateqr_renderer_new();
        let o = animateqr_options_default();
        let mut out = AnimateqrBuffer {
            data: ptr::null_mut(),
            len: 0,
        };
        assert_eq!(
            animateqr_generate(r, c"hello".as_ptr(), &o, 0, 90, &mut out),
            AnimateqrStatus::Ok
        );
        let mut passed = false;
        assert_eq!(
            animateqr_check(out.data, out.len, c"hello".as_ptr(), &mut passed),
            AnimateqrStatus::Ok
        );
        assert!(passed);
        animateqr_buffer_free(out);
        animateqr_renderer_free(r);
    }
}

#[test]
fn null_and_invalid_arguments() {
    unsafe {
        let r = animateqr_renderer_new();
        let mut o = animateqr_options_default();
        let mut out = AnimateqrBuffer {
            data: ptr::null_mut(),
            len: 0,
        };
        assert_eq!(
            animateqr_generate(r, ptr::null(), &o, 0, 90, &mut out),
            AnimateqrStatus::InvalidArgument
        );
        assert_eq!(
            animateqr_generate(r, c"hi".as_ptr(), &o, 0, 90, ptr::null_mut()),
            AnimateqrStatus::InvalidArgument
        );
        assert_eq!(
            animateqr_generate(r, c"hi".as_ptr(), &o, 9, 90, &mut out),
            AnimateqrStatus::InvalidArgument
        );
        assert_eq!(
            animateqr_generate(r, c"\xff".as_ptr(), &o, 0, 90, &mut out),
            AnimateqrStatus::InvalidArgument
        );
        o.ec_level = 4;
        assert_eq!(
            animateqr_generate(r, c"hi".as_ptr(), &o, 0, 90, &mut out),
            AnimateqrStatus::InvalidArgument
        );
        assert!(!animateqr_last_error().is_null());
        animateqr_renderer_free(r);
    }
}

#[test]
fn gif_writer_round_trip() {
    unsafe {
        let r = animateqr_renderer_new();
        let o = animateqr_options_default();
        let mut w = ptr::null_mut();
        assert_eq!(
            animateqr_gif_writer_new(r, c"hello".as_ptr(), &o, &mut w),
            AnimateqrStatus::Ok
        );
        let frame = vec![128u8; 64 * 64 * 4];
        assert_eq!(
            animateqr_gif_writer_push_frame(w, frame.as_ptr(), 64, 64, 100),
            AnimateqrStatus::Ok
        );
        let mut out = AnimateqrBuffer {
            data: ptr::null_mut(),
            len: 0,
        };
        assert_eq!(
            animateqr_gif_writer_finish(w, &mut out),
            AnimateqrStatus::Ok
        );
        assert!(out.len > 0);
        animateqr_buffer_free(out);
        animateqr_renderer_free(r);
    }
}

#[test]
fn formats_art_gif_input_and_limits() {
    unsafe {
        let r = animateqr_renderer_new();
        let mut o = animateqr_options_default();
        let gen_ = |o: &AnimateqrOptions, format: u8| {
            let mut out = AnimateqrBuffer {
                data: ptr::null_mut(),
                len: 0,
            };
            assert_eq!(
                animateqr_generate(r, c"hello".as_ptr(), o, format, 90, &mut out),
                AnimateqrStatus::Ok
            );
            assert!(animateqr_last_error().is_null());
            out
        };
        let scans = |b: &AnimateqrBuffer| {
            let mut passed = false;
            assert_eq!(
                animateqr_check(b.data, b.len, c"hello".as_ptr(), &mut passed),
                AnimateqrStatus::Ok
            );
            passed
        };
        let svg = gen_(&o, 2);
        let svg_bytes = std::slice::from_raw_parts(svg.data, svg.len);
        assert!(svg_bytes.starts_with(b"<svg") && *svg_bytes.last().unwrap() != 0);
        animateqr_buffer_free(svg);
        let jpeg = gen_(&o, 1);
        assert!(scans(&jpeg));
        animateqr_buffer_free(jpeg);

        // An art code whose picture is a basic code.
        let picture = gen_(&o, 0);
        o.picture = picture.data;
        o.picture_len = picture.len;
        let art = gen_(&o, 0);
        assert!(scans(&art));
        animateqr_buffer_free(art);
        o.picture = ptr::null();
        animateqr_buffer_free(picture);

        // A one-frame GIF from the writer, then re-blended as GIF input.
        let mut w = ptr::null_mut();
        assert_eq!(
            animateqr_gif_writer_new(r, c"hello".as_ptr(), &o, &mut w),
            AnimateqrStatus::Ok
        );
        let frame = vec![200u8; 16 * 16 * 4];
        assert_eq!(
            animateqr_gif_writer_push_frame(w, frame.as_ptr(), 16, 16, 50),
            AnimateqrStatus::Ok
        );
        let mut gif = AnimateqrBuffer {
            data: ptr::null_mut(),
            len: 0,
        };
        assert_eq!(
            animateqr_gif_writer_finish(w, &mut gif),
            AnimateqrStatus::Ok
        );
        let mut out = AnimateqrBuffer {
            data: ptr::null_mut(),
            len: 0,
        };
        assert_eq!(
            animateqr_generate_gif(r, c"hello".as_ptr(), &o, gif.data, gif.len, &mut out),
            AnimateqrStatus::Ok
        );
        assert!(out.len > 0);
        animateqr_buffer_free(out);
        animateqr_buffer_free(gif);

        // Oversized frames are refused before their pixels are read.
        o.max_width = 8;
        assert_eq!(
            animateqr_gif_writer_new(r, c"hello".as_ptr(), &o, &mut w),
            AnimateqrStatus::Ok
        );
        assert_eq!(
            animateqr_gif_writer_push_frame(w, ptr::null(), 9, 1, 50),
            AnimateqrStatus::LimitExceeded
        );
        assert_eq!(
            animateqr_gif_writer_push_frame(w, ptr::null(), 1, 1, 50),
            AnimateqrStatus::InvalidArgument
        );
        assert_eq!(
            animateqr_gif_writer_finish(w, ptr::null_mut()),
            AnimateqrStatus::InvalidArgument
        );
        animateqr_renderer_free(r);
    }
}

/// The status enum is written by hand in cbindgen.toml; keep it in step.
#[test]
fn header_status_values_match() {
    let header = include_str!("../include/animateqr.h");
    for (name, status) in [
        ("OK", AnimateqrStatus::Ok),
        ("INVALID_ARGUMENT", AnimateqrStatus::InvalidArgument),
        ("DATA_TOO_LONG", AnimateqrStatus::DataTooLong),
        ("LIMIT_EXCEEDED", AnimateqrStatus::LimitExceeded),
        ("UNREADABLE_IMAGE", AnimateqrStatus::UnreadableImage),
        ("ENCODE_FAILED", AnimateqrStatus::EncodeFailed),
        ("PANIC", AnimateqrStatus::Panic),
    ] {
        let line = format!("ANIMATEQR_{name} = {},", status as i32);
        assert!(header.contains(&line), "header lacks `{line}`");
    }
}

// Codes larger than 4096 px (e.g. version 40 at 32 px modules) are valid
// output, so animateqr_check must read images that large instead of
// refusing them with ANIMATEQR_LIMIT_EXCEEDED.
#[test]
fn check_reads_images_larger_than_picture_limits() {
    let blank = animateqr::png(&animateqr::Image::new(4200, 4200, [255; 4])).unwrap();
    let mut passed = true;
    let status =
        unsafe { animateqr_check(blank.as_ptr(), blank.len(), c"hello".as_ptr(), &mut passed) };
    assert_eq!(status, AnimateqrStatus::Ok);
    assert!(!passed);
}
