mod common;
use animateqr::{Error, Limits, Picture};
use image::{ImageFormat, RgbaImage};

fn encoded(fmt: ImageFormat) -> Vec<u8> {
    let img = RgbaImage::from_fn(16, 8, |x, y| {
        image::Rgba([x as u8 * 16, y as u8 * 32, 90, 255])
    });
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut out, fmt)
        .unwrap();
    out.into_inner()
}

#[test]
fn decodes_common_formats() {
    for f in [
        ImageFormat::Png,
        ImageFormat::Jpeg,
        ImageFormat::Gif,
        ImageFormat::WebP,
    ] {
        let p = Picture::decode(&encoded(f), &Limits::default()).unwrap();
        assert_eq!((p.width(), p.height()), (16, 8), "{f:?}");
    }
}

#[test]
fn huge_declared_size_is_refused() {
    assert!(matches!(
        Picture::decode(&common::png_header_only(65535, 65535), &Limits::default()),
        Err(Error::LimitExceeded(_))
    ));
}

#[test]
fn custom_limits_apply() {
    let mut l = Limits::default();
    l.max_width = 10;
    assert!(matches!(
        Picture::decode(&encoded(ImageFormat::Png), &l),
        Err(Error::LimitExceeded(_))
    ));
}

#[test]
fn garbage_is_unreadable() {
    assert!(matches!(
        Picture::decode(b"not an image", &Limits::default()),
        Err(Error::UnreadableImage(_))
    ));
    let png = encoded(ImageFormat::Png);
    assert!(matches!(
        Picture::decode(&png[..40], &Limits::default()),
        Err(Error::UnreadableImage(_))
    ));
}

#[test]
fn from_rgba_validates() {
    let l = Limits::default();
    assert!(matches!(
        Picture::from_rgba(2, 2, vec![0; 15], &l),
        Err(Error::InvalidOption(_))
    ));
    assert!(matches!(
        Picture::from_rgba(0, 0, vec![], &l),
        Err(Error::InvalidOption(_))
    ));
    assert!(matches!(
        Picture::from_rgba(5000, 1, vec![0; 20000], &l),
        Err(Error::LimitExceeded(_))
    ));
}

// check() must be able to read back the largest code the library draws:
// version 40, 32 px modules, 16-module margin = 6688 px.
#[test]
fn check_limits_fit_the_largest_code() {
    let l = Limits::for_check();
    assert_eq!((l.max_width, l.max_height), (6688, 6688));
    assert_eq!(l.max_frames, Limits::default().max_frames);
    assert_eq!(l.max_total_pixels, Limits::default().max_total_pixels);
}
