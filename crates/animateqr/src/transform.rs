//! Picture preparation in integer / fixed-point maths, so results are
//! identical on every platform.
use crate::image::{Image, Rgba, luma};
use crate::style::Fit;

/// Replaces transparency with `background`; every pixel becomes opaque.
pub(crate) fn composite_over(img: &mut Image, background: Rgba) {
    for y in 0..img.height() {
        for x in 0..img.width() {
            let p = img.pixel(x, y);
            let a = p[3] as u32;
            let c =
                |i: usize| ((p[i] as u32 * a + background[i] as u32 * (255 - a) + 127) / 255) as u8;
            img.set_pixel(x, y, [c(0), c(1), c(2), 255]);
        }
    }
}

/// Resizes with a box average on shrinking axes and bilinear on growing ones.
pub(crate) fn resize(src: &Image, width: u32, height: u32) -> Image {
    if (src.width(), src.height()) == (width, height) {
        return src.clone();
    }
    let horizontal = resample(src, width, true);
    resample(&horizontal, height, false)
}

/// One-axis resample of `src` to `len` pixels along x (`along_x`) or y.
fn resample(src: &Image, len: u32, along_x: bool) -> Image {
    let (s, other) = if along_x {
        (src.width(), src.height())
    } else {
        (src.height(), src.width())
    };
    let (w, h) = if along_x { (len, other) } else { (other, len) };
    let mut out = Image::new(w, h, [0; 4]);
    let get = |i: u32, o: u32| {
        if along_x {
            src.pixel(i, o)
        } else {
            src.pixel(o, i)
        }
    };
    for o in 0..other {
        for i in 0..len {
            let px = if len < s {
                // box: destination i covers source [a, b)
                let a = (i as u64 * s as u64 / len as u64) as u32;
                let b = (((i as u64 + 1) * s as u64 / len as u64) as u32).max(a + 1);
                let n = b - a;
                let mut sum = [0u32; 4];
                for j in a..b {
                    let p = get(j, o);
                    for c in 0..4 {
                        sum[c] += p[c] as u32;
                    }
                }
                sum.map(|v| ((v + n / 2) / n) as u8)
            } else {
                // bilinear, source position (i + 0.5) * s / len - 0.5 in 1/256 units
                let pos = ((2 * i as i64 + 1) * s as i64 * 256) / (2 * len as i64) - 128;
                let pos = pos.clamp(0, (s as i64 - 1) * 256);
                let (j, wgt) = ((pos >> 8) as u32, (pos & 255) as u32);
                let (a, b) = (get(j, o), get((j + 1).min(s - 1), o));
                std::array::from_fn(|c| {
                    ((a[c] as u32 * (256 - wgt) + b[c] as u32 * wgt + 128) >> 8) as u8
                })
            };
            if along_x {
                out.set_pixel(i, o, px)
            } else {
                out.set_pixel(o, i, px)
            }
        }
    }
    out
}

/// Fits `src` into a `side` × `side` square.
pub(crate) fn fit(src: &Image, side: u32, fit: Fit, background: Rgba) -> Image {
    if fit == Fit::Cover {
        return resize(&cover_crop(src), side, side);
    }
    let (w, h) = (src.width() as u64, src.height() as u64);
    let side64 = side as u64;
    let scaled = |other: u64, by: u64| ((other * side64 + by / 2) / by).max(1);
    let (nw, nh) = if w >= h {
        (side64, scaled(h, w))
    } else {
        (scaled(w, h), side64)
    };
    let resized = resize(src, nw as u32, nh as u32);
    let mut out = Image::new(side, side, background);
    let (ox, oy) = ((side64 - nw) / 2, (side64 - nh) / 2);
    for y in 0..nh as u32 {
        for x in 0..nw as u32 {
            out.set_pixel(ox as u32 + x, oy as u32 + y, resized.pixel(x, y));
        }
    }
    out
}

/// The centred square of `src`. Cropping before resizing keeps every
/// intermediate image no larger than the source or the output.
pub(crate) fn cover_crop(src: &Image) -> Image {
    let n = src.width().min(src.height());
    let (ox, oy) = ((src.width() - n) / 2, (src.height() - n) / 2);
    let mut out = Image::new(n, n, [0; 4]);
    for y in 0..n {
        for x in 0..n {
            out.set_pixel(x, y, src.pixel(ox + x, oy + y));
        }
    }
    out
}

/// Contrast around mid-grey, then brightness as a multiplier (1.0 = unchanged).
pub(crate) fn adjust(img: &mut Image, contrast: f32, brightness: f32) {
    let c = (contrast * 256.0).round() as i32;
    let b = (brightness * 256.0).round() as i32;
    if (c, b) == (256, 256) {
        return;
    }
    for y in 0..img.height() {
        for x in 0..img.width() {
            let p = img.pixel(x, y);
            let f = |v: u8| {
                let v = ((((v as i32 - 128) * c) >> 8) + 128).clamp(0, 255);
                ((v * b) >> 8).clamp(0, 255) as u8
            };
            img.set_pixel(x, y, [f(p[0]), f(p[1]), f(p[2]), p[3]]);
        }
    }
}

/// Turns every pixel into `dark` or `light`, split at mid brightness.
pub(crate) fn to_mono(img: &mut Image, dark: Rgba, light: Rgba) {
    for y in 0..img.height() {
        for x in 0..img.width() {
            let c = if luma(img.pixel(x, y)) < 128 {
                dark
            } else {
                light
            };
            img.set_pixel(x, y, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Image, style::Fit};

    fn gray(w: u32, h: u32, v: &[u8]) -> Image {
        Image::from_rgba(w, h, v.iter().flat_map(|&g| [g, g, g, 255]).collect()).unwrap()
    }
    fn row(img: &Image) -> Vec<u8> {
        (0..img.width()).map(|x| img.pixel(x, 0)[0]).collect()
    }

    #[test]
    fn same_size_is_identity() {
        let i = gray(3, 1, &[1, 2, 3]);
        assert_eq!(resize(&i, 3, 1), i);
    }

    #[test]
    fn shrink_averages_area() {
        assert_eq!(
            resize(&gray(2, 2, &[0, 100, 200, 255]), 1, 1).pixel(0, 0)[0],
            139
        );
    }

    #[test]
    fn grow_is_bilinear() {
        assert_eq!(
            row(&resize(&gray(2, 1, &[0, 255]), 4, 1)),
            vec![0, 64, 191, 255]
        );
    }

    #[test]
    fn contain_pads_and_centres() {
        let f = fit(&gray(4, 2, &[0; 8]), 4, Fit::Contain, [255; 4]);
        assert_eq!(f.pixel(0, 0)[0], 255);
        assert_eq!(f.pixel(0, 1)[0], 0);
        assert_eq!(f.pixel(0, 2)[0], 0);
        assert_eq!(f.pixel(0, 3)[0], 255);
    }

    #[test]
    fn cover_crops_centre() {
        let f = fit(
            &gray(4, 2, &[10, 20, 30, 40, 10, 20, 30, 40]),
            2,
            Fit::Cover,
            [255; 4],
        );
        assert_eq!(row(&f), vec![20, 30]);
    }

    // Cover crops to a centred square before resizing, so a thin picture is
    // never stretched into a huge intermediate image.
    #[test]
    fn cover_crop_takes_centred_square() {
        let c = cover_crop(&gray(4, 2, &[10, 20, 30, 40, 10, 20, 30, 40]));
        assert_eq!((c.width(), c.height()), (2, 2));
        assert_eq!(row(&c), vec![20, 30]);
        let thin = cover_crop(&gray(1, 4000, &vec![7; 4000]));
        assert_eq!((thin.width(), thin.height()), (1, 1));
    }

    #[test]
    fn tiny_and_extreme_aspect_never_zero() {
        for (w, h) in [(1, 1), (1, 4000), (4000, 1)] {
            let f = fit(
                &gray(w, h, &vec![9; (w * h) as usize]),
                64,
                Fit::Contain,
                [255; 4],
            );
            assert_eq!((f.width(), f.height()), (64, 64));
        }
    }

    #[test]
    fn composite_uses_background() {
        let mut i =
            Image::from_rgba(3, 1, vec![10, 20, 30, 0, 10, 20, 30, 255, 0, 0, 0, 128]).unwrap();
        composite_over(&mut i, [255; 4]);
        assert_eq!(i.pixel(0, 0), [255; 4]);
        assert_eq!(i.pixel(1, 0), [10, 20, 30, 255]);
        assert_eq!(i.pixel(2, 0), [127, 127, 127, 255]);
    }

    #[test]
    fn adjust_contrast_and_brightness() {
        let mut i = gray(3, 1, &[64, 128, 192]);
        adjust(&mut i, 1.0, 1.0);
        assert_eq!(row(&i), vec![64, 128, 192]);
        adjust(&mut i, 2.0, 1.0);
        assert_eq!(row(&i), vec![0, 128, 255]);
        let mut j = gray(1, 1, &[200]);
        adjust(&mut j, 1.0, 0.5);
        assert_eq!(row(&j), vec![100]);
    }

    #[test]
    fn mono_splits_at_mid_luma() {
        let mut i = gray(2, 1, &[127, 128]);
        to_mono(&mut i, [0, 0, 0, 255], [255; 4]);
        assert_eq!(row(&i), vec![0, 255]);
    }
}
