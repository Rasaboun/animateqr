//! Picture preparation in integer / fixed-point maths, so results are
//! identical on every platform.
use crate::image::{Image, Rgba, luma};
use crate::style::Fit;

/// Lays pixel `p` over `background` (Porter-Duff "over"). An opaque pixel
/// comes back unchanged; where both are fully transparent, the background.
pub(crate) fn over(p: Rgba, background: Rgba) -> Rgba {
    let (a, ba) = (p[3] as u32, background[3] as u32);
    // 255 x the resulting alpha
    let d = a * 255 + ba * (255 - a);
    if d == 0 {
        return background;
    }
    // rounding d * 127 / 255 keeps the opaque case (d = 255 * 255)
    // exactly (v * a + bg * (255 - a) + 127) / 255
    let c = |i: usize| {
        ((p[i] as u32 * a * 255 + background[i] as u32 * ba * (255 - a) + d * 127 / 255) / d) as u8
    };
    [c(0), c(1), c(2), ((d + 127) / 255) as u8]
}

/// `top` laid over `under` (Porter-Duff "over") where it covers `w` out of
/// 255 of the pixel: the share it covers counts like its alpha. A see-through
/// `top` lets `under` show and its invisible RGB never tints the result; a
/// fully transparent one changes nothing. 0 gives `under`; 255 gives
/// [`over`]`(top, under)`. An opaque `top` gives exactly
/// `(under * (255 - w) + top * w + 127) / 255` per channel over an opaque `under`.
pub(crate) fn mix(under: Rgba, top: Rgba, w: u8) -> Rgba {
    // the share of the pixel `top` shows through, out of 255 x 255
    let s = top[3] as u64 * w as u64;
    let (a, b) = (under[3] as u64 * (65025 - s), s * 255);
    // 255 x 255 x the resulting alpha
    let d = a + b;
    if d == 0 {
        return under;
    }
    let c = |i: usize| ((under[i] as u64 * a + top[i] as u64 * b + d * 127 / 255) / d) as u8;
    [c(0), c(1), c(2), ((d + 32512) / 65025) as u8]
}

/// Lays every pixel of `img` over `background`.
#[cfg(test)]
pub(crate) fn composite_over(img: &mut Image, background: Rgba) {
    for y in 0..img.height() {
        for x in 0..img.width() {
            img.set_pixel(x, y, over(img.pixel(x, y), background));
        }
    }
}

/// What the resize loops read pixels from.
pub(crate) trait Pixels: Sync {
    fn width(&self) -> u32;
    fn height(&self) -> u32;
    /// Row `y` as RGBA bytes, `width × 4` long: borrowed in place when it
    /// needs no change, else built in `buf`.
    fn row<'a>(&'a self, y: u32, buf: &'a mut Vec<u8>) -> &'a [u8];
}

impl Pixels for Image {
    fn width(&self) -> u32 {
        Image::width(self)
    }
    fn height(&self) -> u32 {
        Image::height(self)
    }
    fn row<'a>(&'a self, y: u32, _: &'a mut Vec<u8>) -> &'a [u8] {
        let len = self.width() as usize * 4;
        &self.pixels()[y as usize * len..(y as usize + 1) * len]
    }
}

/// A picture as the resize reads it: a window of `img` (the centred square
/// for `Fit::Cover`), each pixel laid over `background` as it is read, so the
/// picture is never copied at full size. Opaque pixels skip the blend,
/// which would change nothing.
pub(crate) struct Source<'a> {
    img: &'a Image,
    x0: u32,
    y0: u32,
    width: u32,
    height: u32,
    background: Rgba,
}

impl<'a> Source<'a> {
    pub(crate) fn new(
        img: &'a Image,
        x0: u32,
        y0: u32,
        width: u32,
        height: u32,
        background: Rgba,
    ) -> Self {
        Source {
            img,
            x0,
            y0,
            width,
            height,
            background,
        }
    }
}

impl Pixels for Source<'_> {
    fn width(&self) -> u32 {
        self.width
    }
    fn height(&self) -> u32 {
        self.height
    }
    fn row<'a>(&'a self, y: u32, buf: &'a mut Vec<u8>) -> &'a [u8] {
        let start = ((self.y0 + y) as usize * self.img.width() as usize + self.x0 as usize) * 4;
        let window = &self.img.pixels()[start..start + self.width as usize * 4];
        // a branch-free AND over the row's alphas: cheap enough to run per row
        if window
            .as_chunks::<4>()
            .0
            .iter()
            .fold(255, |all, p| all & p[3])
            == 255
        {
            return window;
        }
        buf.clear();
        buf.extend_from_slice(window);
        for px in buf.as_chunks_mut::<4>().0 {
            *px = over(*px, self.background);
        }
        buf
    }
}

/// Every pixel of `src` as an image of its own.
fn to_image<S: Pixels>(src: &S, mut out: Vec<u8>) -> Image {
    let (w, h) = (src.width(), src.height());
    let row_len = w as usize * 4;
    // every byte is overwritten, so a reused buffer keeps its old contents
    out.resize(row_len * h as usize, 0);
    let mut buf = Vec::new();
    for (y, dst) in out.chunks_exact_mut(row_len).enumerate() {
        dst.copy_from_slice(src.row(y as u32, &mut buf));
    }
    image(w, h, out)
}

/// An image from a buffer whose size is right by construction.
fn image(width: u32, height: u32, pixels: Vec<u8>) -> Image {
    Image::from_rgba(width, height, pixels).expect("resize buffers match their sizes")
}

/// Below this many bytes read, a pass runs on one thread: splitting it
/// costs more than it saves (unit tests split everything, to test the split).
#[cfg(feature = "parallel")]
const MIN_SPLIT_BYTES: usize = if cfg!(test) { 1 } else { 1 << 18 };

/// Runs `f(first_row, rows)` over `out` split into whole rows of `row_len`
/// bytes (the last row may be shorter). With `parallel`, a pass that reads
/// `work` bytes or more is split into four blocks per thread, so faster
/// cores can take more of them; otherwise it is one block. Rows are
/// independent, so the bytes match.
fn by_rows(out: &mut [u8], row_len: usize, work: usize, f: impl Fn(usize, &mut [u8]) + Sync) {
    #[cfg(feature = "parallel")]
    if work >= MIN_SPLIT_BYTES {
        use rayon::prelude::*;
        let per = out
            .len()
            .div_ceil(row_len)
            .div_ceil(4 * rayon::current_num_threads())
            .max(1);
        out.par_chunks_mut(per * row_len)
            .enumerate()
            .for_each(|(k, block)| f(k * per, block));
        return;
    }
    let _ = (row_len, work);
    f(0, out);
}

/// Resizes `src` to `width` × `height`.
#[cfg(test)]
pub(crate) fn resize(src: &Image, width: u32, height: u32) -> Image {
    resize_into(src, width, height, &mut Vec::new(), Vec::new())
}

/// Resizes with a box average on shrinking axes and bilinear on growing
/// ones: the x axis first, then y. An axis that keeps its length is copied
/// (bilinear at the same length is an exact copy). The result is built in
/// `out`; `spare` holds the x pass and is handed back for reuse.
pub(crate) fn resize_into<S: Pixels>(
    src: &S,
    width: u32,
    height: u32,
    spare: &mut Vec<u8>,
    out: Vec<u8>,
) -> Image {
    let x_pass = |buf| {
        if width == src.width() {
            to_image(src, buf)
        } else {
            resample_x(src, width, buf)
        }
    };
    if height == src.height() {
        return x_pass(out);
    }
    let horizontal = x_pass(std::mem::take(spare));
    let stride = width as usize * 4;
    let mut out = out;
    out.resize(stride * height as usize, 0);
    resample_y(&horizontal, height, &mut out, 0, stride);
    *spare = horizontal.into_pixels();
    image(width, height, out)
}

/// Where each output pixel of one axis reads from, worked out once per axis
/// (the formulas of the original per-pixel loop).
enum Spans {
    /// Shrinking: output i averages source `[a, b)`.
    Box(Vec<(usize, usize)>),
    /// Growing: output i blends source j and j1, with weight `w`/256 on j1.
    Linear(Vec<(usize, usize, u32)>),
}

impl Spans {
    fn new(s: u32, len: u32) -> Spans {
        if len < s {
            Spans::Box(
                (0..len as u64)
                    .map(|i| {
                        let a = (i * s as u64 / len as u64) as u32;
                        let b = (((i + 1) * s as u64 / len as u64) as u32).max(a + 1);
                        (a as usize, b as usize)
                    })
                    .collect(),
            )
        } else {
            Spans::Linear(
                (0..len as i64)
                    .map(|i| {
                        // source position (i + 0.5) * s / len - 0.5 in 1/256 units
                        let pos = ((2 * i + 1) * s as i64 * 256) / (2 * len as i64) - 128;
                        let pos = pos.clamp(0, (s as i64 - 1) * 256);
                        let j = (pos >> 8) as u32;
                        (j as usize, (j + 1).min(s - 1) as usize, (pos & 255) as u32)
                    })
                    .collect(),
            )
        }
    }
}

/// The x pass: each row of `src` resampled to `len` pixels, built in `out`.
fn resample_x<S: Pixels>(src: &S, len: u32, mut out: Vec<u8>) -> Image {
    let (s, rows) = (src.width(), src.height());
    let spans = Spans::new(s, len);
    let out_len = len as usize * 4;
    // every byte is overwritten, so a reused buffer keeps its old contents
    out.resize(out_len * rows as usize, 0);
    by_rows(
        &mut out,
        out_len,
        s as usize * 4 * rows as usize,
        |first, block| {
            // only rows that need blending are built here; opaque ones are borrowed
            let mut buf = Vec::new();
            for (y, dst) in (first..).zip(block.chunks_exact_mut(out_len)) {
                let row = src.row(y as u32, &mut buf);
                match &spans {
                    Spans::Box(spans) => {
                        for (&(a, b), px) in spans.iter().zip(dst.as_chunks_mut::<4>().0) {
                            let n = (b - a) as u32;
                            let mut sum = [0u32; 4];
                            for p in row[a * 4..b * 4].as_chunks::<4>().0 {
                                for c in 0..4 {
                                    sum[c] += p[c] as u32;
                                }
                            }
                            for c in 0..4 {
                                px[c] = ((sum[c] + n / 2) / n) as u8;
                            }
                        }
                    }
                    Spans::Linear(spans) => {
                        for (&(j, j1, w), px) in spans.iter().zip(dst.as_chunks_mut::<4>().0) {
                            for c in 0..4 {
                                let (a, b) = (row[j * 4 + c] as u32, row[j1 * 4 + c] as u32);
                                px[c] = ((a * (256 - w) + b * w + 128) >> 8) as u8;
                            }
                        }
                    }
                }
            }
        },
    );
    image(len, rows, out)
}

/// The y pass: whole rows of `src` combined into `len` rows, written into
/// `out` from byte `at`, `out_stride` bytes apart (so they can land inside a
/// wider padded image). Every byte is one channel of one pixel, so the
/// per-channel formulas apply byte by byte.
fn resample_y(src: &Image, len: u32, out: &mut [u8], at: usize, out_stride: usize) {
    let (cols, s) = (src.width(), src.height());
    let stride = cols as usize * 4;
    let rows = src.pixels();
    let row = |r: usize| &rows[r * stride..(r + 1) * stride];
    let spans = Spans::new(s, len);
    let end = at + (len as usize - 1) * out_stride + stride;
    by_rows(&mut out[at..end], out_stride, rows.len(), |first, block| {
        let dsts = block.chunks_mut(out_stride).map(|d| &mut d[..stride]);
        match &spans {
            Spans::Box(spans) => {
                // the sums of up to CHUNK bytes at a time, on the stack
                const CHUNK: usize = 1024;
                let mut sums = [0u32; CHUNK];
                for (&(a, b), dst) in spans[first..].iter().zip(dsts) {
                    let n = (b - a) as u32;
                    for (k, dst) in dst.chunks_mut(CHUNK).enumerate() {
                        let sum = &mut sums[..dst.len()];
                        sum.fill(0);
                        for r in a..b {
                            for (acc, &v) in sum.iter_mut().zip(&row(r)[k * CHUNK..]) {
                                *acc += v as u32;
                            }
                        }
                        for (o, &acc) in dst.iter_mut().zip(&*sum) {
                            *o = ((acc + n / 2) / n) as u8;
                        }
                    }
                }
            }
            Spans::Linear(spans) => {
                for (&(j, j1, w), dst) in spans[first..].iter().zip(dsts) {
                    for ((o, &a), &b) in dst.iter_mut().zip(row(j)).zip(row(j1)) {
                        *o = ((a as u32 * (256 - w) + b as u32 * w + 128) >> 8) as u8;
                    }
                }
            }
        }
    });
}

/// The centred square of a `width` × `height` picture: `(x0, y0, side)`.
pub(crate) fn centred_square(width: u32, height: u32) -> (u32, u32, u32) {
    let n = width.min(height);
    ((width - n) / 2, (height - n) / 2, n)
}

/// The centred square copied out raw: what `Fit::Cover` reads in place.
#[cfg(test)]
pub(crate) fn cover_crop(src: &Image) -> Image {
    let (x0, y0, n) = centred_square(src.width(), src.height());
    let mut out = Image::new(n, n, [0; 4]);
    for y in 0..n {
        for x in 0..n {
            out.set_pixel(x, y, src.pixel(x0 + x, y0 + y));
        }
    }
    out
}

/// Fits `src`, laid over `background`, into a `side` × `side` square: the
/// same result as compositing a full copy and then fitting it, without the
/// copy. Cover reads the centred square in place; Contain pads with
/// `background`.
#[cfg(test)]
pub(crate) fn fit_over(src: &Image, side: u32, fit: Fit, background: Rgba) -> Image {
    fit_into(src, side, fit, background, &mut Vec::new(), Vec::new())
}

/// Where a `size` picture lands in the `side` × `side` square: left, top, width
/// and height. Cover fills it; Contain centres the whole picture.
pub(crate) fn fitted(size: (u32, u32), side: u32, fit: Fit) -> (u32, u32, u32, u32) {
    let (w, h, side64) = (size.0 as u64, size.1 as u64, side as u64);
    let scaled = |other: u64, by: u64| ((other * side64 + by / 2) / by).max(1) as u32;
    let (nw, nh) = match fit {
        Fit::Cover => (side, side),
        Fit::Contain if w >= h => (side, scaled(h, w)),
        Fit::Contain => (scaled(w, h), side),
    };
    ((side - nw) / 2, (side - nh) / 2, nw, nh)
}

/// Fits `src`, laid over `background`, into a `side` × `side` square: the
/// same result as compositing a full copy and then fitting it, without the
/// copy. Cover reads the centred square in place; Contain pads with
/// `background`. Built in `out`, with `spare` lent for the x pass and handed
/// back, so frame after frame allocates nothing once the buffers are warm.
pub(crate) fn fit_into(
    src: &Image,
    side: u32,
    fit: Fit,
    background: Rgba,
    spare: &mut Vec<u8>,
    out: Vec<u8>,
) -> Image {
    if fit == Fit::Cover {
        let (x0, y0, n) = centred_square(src.width(), src.height());
        let square = Source::new(src, x0, y0, n, n, background);
        return resize_into(&square, side, side, spare, out);
    }
    let (ox, oy, nw, nh) = fitted((src.width(), src.height()), side, fit);
    let whole = Source::new(src, 0, 0, src.width(), src.height(), background);
    let horizontal = if nw == src.width() {
        to_image(&whole, std::mem::take(spare))
    } else {
        resample_x(&whole, nw, std::mem::take(spare))
    };
    let mut out = out;
    out.clear();
    out.resize(side as usize * side as usize * 4, 0);
    out.as_chunks_mut::<4>().0.fill(background);
    // The y pass lands straight in the padded square. When the height
    // already fits it runs at the same length, which is an exact copy.
    let at = (oy as usize * side as usize + ox as usize) * 4;
    resample_y(&horizontal, nh, &mut out, at, side as usize * 4);
    *spare = horizontal.into_pixels();
    image(side, side, out)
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

/// Today's (pre-step-A) picture functions, frozen unchanged: the oracle the
/// faster code must match byte for byte.
#[cfg(test)]
pub(crate) mod reference {
    use crate::image::{Image, Rgba};
    use crate::style::Fit;

    /// Lays `img` over `background` (Porter-Duff "over"). On an opaque
    /// background every pixel becomes opaque; a see-through one stays see-through
    /// where the picture is.
    pub(crate) fn composite_over(img: &mut Image, background: Rgba) {
        let ba = background[3] as u32;
        for y in 0..img.height() {
            for x in 0..img.width() {
                let p = img.pixel(x, y);
                let a = p[3] as u32;
                // 255 x the resulting alpha
                let d = a * 255 + ba * (255 - a);
                if d == 0 {
                    img.set_pixel(x, y, background);
                    continue;
                }
                // rounding d * 127 / 255 keeps the opaque case (d = 255 * 255)
                // exactly (v * a + bg * (255 - a) + 127) / 255
                let c = |i: usize| {
                    ((p[i] as u32 * a * 255
                        + background[i] as u32 * ba * (255 - a)
                        + d * 127 / 255)
                        / d) as u8
                };
                img.set_pixel(x, y, [c(0), c(1), c(2), ((d + 127) / 255) as u8]);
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
}

#[cfg(test)]
mod tests {
    // Opaque colours mix exactly as (under * (255 - w) + top * w + 127) / 255,
    // the formula every golden and cross-platform hash was made with.
    #[test]
    fn mix_of_opaque_colours_is_the_plain_weighted_average() {
        for w in 0..=255u32 {
            for u in 0..=255u32 {
                for v in [0, 1, 127, 128, 254, 255, u ^ 0x5a] {
                    let got = super::mix([u as u8, 0, 0, 255], [v as u8, 0, 0, 255], w as u8);
                    assert_eq!(got[0] as u32, (u * (255 - w) + v * w + 127) / 255);
                    assert_eq!(got[3], 255);
                }
            }
        }
    }

    // An opaque colour mixes into a see-through picture exactly as before
    // colours were laid over the picture: the old weighted mix, written out.
    #[test]
    fn mix_of_an_opaque_colour_is_unchanged_over_see_through_pictures() {
        let old = |under: [u8; 4], top: [u8; 4], w: u32| {
            let (a, b) = (under[3] as u32 * (255 - w), top[3] as u32 * w);
            let d = a + b;
            if d == 0 {
                return under;
            }
            let c =
                |i: usize| ((under[i] as u32 * a + top[i] as u32 * b + d * 127 / 255) / d) as u8;
            [c(0), c(1), c(2), ((d + 127) / 255) as u8]
        };
        for w in 0..=255u32 {
            for ua in [0, 1, 77, 128, 200, 254, 255] {
                for u in 0..=255u8 {
                    for v in [0, 1, 127, 128, 254, 255, u ^ 0x5a] {
                        let (under, top) = ([u, 255 - u, 9, ua], [v, 3, 250, 255]);
                        assert_eq!(super::mix(under, top, w as u8), old(under, top, w));
                    }
                }
            }
        }
    }

    // A see-through colour is laid over what is under it: fully covering, it
    // is `over`; fully transparent, it changes nothing at any weight.
    #[test]
    fn mix_lays_see_through_colours_over_the_picture() {
        for ua in [0, 1, 128, 255] {
            for ta in [0, 1, 64, 128, 200, 254, 255] {
                for u in (0..=255u8).step_by(5) {
                    for v in [0, 90, 255] {
                        let (under, top) = ([u, 40, 255 - u, ua], [v, 255 - v, 7, ta]);
                        assert_eq!(super::mix(under, top, 255), over(top, under));
                        for w in [0, 1, 100, 128, 254] {
                            let got = super::mix(under, top, w);
                            if ta == 0 || w == 0 {
                                assert_eq!(got, under);
                            } else if ua == 255 {
                                assert_eq!(got[3], 255, "{under:?} {top:?} {w}");
                            }
                        }
                    }
                }
            }
        }
    }

    use super::*;
    use crate::{Image, style::Fit};

    /// A `w` x `h` picture of pseudo-random colours; `alpha` picks each alpha.
    fn picture(w: u32, h: u32, alpha: impl Fn(u32) -> u8) -> crate::Picture {
        let mut s = 0x2545_f491u32;
        let px = (0..w * h)
            .flat_map(|i| {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                [(s >> 24) as u8, (s >> 16) as u8, (i % 251) as u8, alpha(i)]
            })
            .collect();
        crate::Picture::from_rgba(w, h, px, &crate::Limits::default()).unwrap()
    }

    // The art pipeline (blend, fit, adjust, mono) gives exactly the bytes of the pre-step-A pipeline.
    #[test]
    fn render_art_matches_reference_pipeline() {
        use crate::render::prepare_picture;
        use crate::style::{ArtOptions, ColorMode};
        use crate::{Code, EncodeOptions, Style};
        // version 3: a 29-module code area, 232 px at the default 8 px
        let code =
            Code::encode("https://example.com/animateqr", &EncodeOptions::default()).unwrap();
        let reference_prepare = |style: &Style, picture: &crate::Picture, art: &ArtOptions| {
            let bg = match art.color {
                ColorMode::Color => style.light,
                ColorMode::Mono => [255; 4],
            };
            let mut src = picture.as_image().clone();
            reference::composite_over(&mut src, bg);
            let mut layer = reference::fit(&src, code.size() as u32 * style.module_px, art.fit, bg);
            adjust(&mut layer, art.contrast, art.brightness);
            if art.color == ColorMode::Mono {
                to_mono(&mut layer, style.dark, style.light);
            }
            layer
        };
        let pictures = [
            ("1200 opaque", picture(1200, 1200, |_| 255)),
            (
                "40x30 translucent",
                picture(40, 30, |i| [0, 1, 128, 254, 255][i as usize % 5]),
            ),
            (
                "232 exact",
                picture(232, 232, |i| if i % 7 == 0 { 90 } else { 255 }),
            ),
        ];
        type Tweak = fn(&mut Style, &mut ArtOptions);
        let variants: [(&str, Tweak); 5] = [
            ("default", |_, _| {}),
            ("cover", |_, a| a.fit = Fit::Cover),
            ("mono", |_, a| a.color = ColorMode::Mono),
            ("contrast 1.8, brightness 0.6", |_, a| {
                (a.contrast, a.brightness) = (1.8, 0.6)
            }),
            ("see-through light", |s, _| s.light = [255, 255, 255, 0]),
        ];
        for (pname, pic) in &pictures {
            for (vname, set) in variants {
                let (mut style, mut art) = (Style::default(), ArtOptions::default());
                set(&mut style, &mut art);
                assert!(
                    prepare_picture(
                        &code,
                        &style,
                        pic.as_image(),
                        &art,
                        &mut Vec::new(),
                        Vec::new()
                    ) == reference_prepare(&style, pic, &art),
                    "{pname}, {vname}"
                );
            }
        }
    }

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
        let f = fit_over(&gray(4, 2, &[0; 8]), 4, Fit::Contain, [255; 4]);
        assert_eq!(f.pixel(0, 0)[0], 255);
        assert_eq!(f.pixel(0, 1)[0], 0);
        assert_eq!(f.pixel(0, 2)[0], 0);
        assert_eq!(f.pixel(0, 3)[0], 255);
    }

    #[test]
    fn cover_crops_centre() {
        let f = fit_over(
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
            let f = fit_over(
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

/// Each transform against a plain floating-point version of its textbook
/// definition, so the integer code above is checked by maths it does not share.
#[cfg(test)]
mod reference_tests {
    use super::*;
    use crate::image::luma;
    use proptest::prelude::*;
    use proptest::test_runner::{Config, RngSeed};

    /// Fixed seed and no regression files, so every run checks the same cases.
    fn config(cases: u32) -> Config {
        Config {
            cases,
            rng_seed: RngSeed::Fixed(0x00a7_0e9e),
            failure_persistence: None,
            ..Config::default()
        }
    }

    proptest! {
        #![proptest_config(config(512))]

        // The resize, and both fits built on it, give exactly the bytes of the pre-step-A code for any size and target.
        #[test]
        fn resample_matches_reference_exactly(
            (img, w, h) in (1..=96u32, 1..=96u32)
                .prop_flat_map(|(w, h)| (noise(w, h), 1..=128u32, 1..=128u32))
        ) {
            prop_assert!(
                resize(&img, w, h) == reference::resize(&img, w, h),
                "{}x{} -> {w}x{h}", img.width(), img.height()
            );
            let bg = [255u8; 4];
            let mut composited = img.clone();
            reference::composite_over(&mut composited, bg);
            for fit in [Fit::Contain, Fit::Cover] {
                prop_assert!(
                    fit_over(&img, w, fit, bg) == reference::fit(&composited, w, fit, bg),
                    "{}x{} {fit:?} side {w}", img.width(), img.height()
                );
            }
        }
    }

    proptest! {
        #![proptest_config(config(6))]

        // Rows wider than the y pass's 1024-byte stack chunk (a code area over 256 px, such as 13 px modules) give the bytes of the pre-step-A code.
        #[test]
        fn resize_matches_reference_on_rows_wider_than_a_chunk(
            (img, w, h) in (257..=320u32, 257..=320u32)
                .prop_flat_map(|(w, h)| (noise(w + 16, h + h / 2), Just(w), Just(h)))
        ) {
            prop_assert!(
                resize(&img, w, h) == reference::resize(&img, w, h),
                "{}x{} -> {w}x{h}", img.width(), img.height()
            );
            let bg = [255u8; 4];
            let mut composited = img.clone();
            reference::composite_over(&mut composited, bg);
            for fit in [Fit::Contain, Fit::Cover] {
                prop_assert!(
                    fit_over(&img, w, fit, bg) == reference::fit(&composited, w, fit, bg),
                    "{}x{} {fit:?} side {w}", img.width(), img.height()
                );
            }
        }
    }

    /// A `w` x `h` picture with random colours and alphas drawn from
    /// {0, 1, 128, 254, 255}, or fully opaque when `opaque`.
    fn translucent(w: u32, h: u32, opaque: bool) -> impl Strategy<Value = Image> {
        let alpha = prop::sample::select(vec![0u8, 1, 128, 254, 255]);
        proptest::collection::vec((any::<[u8; 3]>(), alpha), (w * h) as usize).prop_map(move |px| {
            let bytes = px
                .into_iter()
                .flat_map(|(c, a)| [c[0], c[1], c[2], if opaque { 255 } else { a }])
                .collect();
            Image::from_rgba(w, h, bytes).unwrap()
        })
    }

    proptest! {
        #![proptest_config(config(256))]

        // Blending while resizing gives exactly the bytes of compositing a full copy and then fitting it.
        #[test]
        fn fit_over_matches_composite_then_fit(
            (src, side, fit, bg) in (1..=64u32, 1..=64u32, any::<bool>()).prop_flat_map(|(w, h, opaque)| (
                translucent(w, h, opaque),
                prop::sample::select(vec![1u32, 7, 29, 64, 80]),
                prop::sample::select(vec![Fit::Contain, Fit::Cover]),
                prop::sample::select(vec![[255u8; 4], [10, 200, 77, 255], [255, 255, 255, 0]]),
            ))
        ) {
            let mut composited = src.clone();
            reference::composite_over(&mut composited, bg);
            prop_assert!(
                fit_over(&src, side, fit, bg) == reference::fit(&composited, side, fit, bg),
                "{}x{} side {side} {fit:?} over {bg:?}", src.width(), src.height()
            );
        }
    }

    /// A `w` x `h` image of random RGBA bytes.
    fn noise(w: u32, h: u32) -> impl Strategy<Value = Image> {
        proptest::collection::vec(any::<u8>(), (w * h * 4) as usize)
            .prop_map(move |px| Image::from_rgba(w, h, px).unwrap())
    }

    /// One axis of a resize as (source length, output length): a shrink by a
    /// whole factor 1..=4, or a 2x or 4x enlargement.
    fn whole_ratio() -> impl Strategy<Value = (u32, u32)> {
        prop_oneof![
            (1..=6u32, 1..=4u32).prop_map(|(out, k)| (out * k, out)),
            (1..=8u32, prop_oneof![Just(2u32), Just(4)]).prop_map(|(src, m)| (src, src * m)),
        ]
    }

    /// Textbook one-axis resample in f64. Shrinking: each output pixel is the
    /// area average of the source span [i*s/len, (i+1)*s/len) it covers, a
    /// partly covered source pixel weighted by its overlap. Growing: bilinear,
    /// pixel centres at i + 0.5, edge pixels repeated past the border.
    fn ref_axis(src: &[f64], len: usize) -> Vec<f64> {
        let s = src.len();
        let scale = s as f64 / len as f64;
        (0..len)
            .map(|i| {
                if len < s {
                    let (lo, hi) = (i as f64 * scale, (i + 1) as f64 * scale);
                    let overlap = |j: usize| (hi.min(j as f64 + 1.0) - lo.max(j as f64)).max(0.0);
                    (0..s).map(|j| overlap(j) * src[j]).sum::<f64>() / (hi - lo)
                } else {
                    let pos = ((i as f64 + 0.5) * scale - 0.5).clamp(0.0, (s - 1) as f64);
                    let (j, t) = (pos.floor() as usize, pos.fract());
                    src[j] * (1.0 - t) + src[(j + 1).min(s - 1)] * t
                }
            })
            .collect()
    }

    /// `ref_axis` along x then along y, per channel, rounded only at the end.
    fn ref_resize(src: &Image, w: u32, h: u32) -> Vec<[f64; 4]> {
        let (sw, sh) = (src.width(), src.height());
        // per channel, the resized columns: cols[c][x][y]
        let cols: [Vec<Vec<f64>>; 4] = std::array::from_fn(|c| {
            let rows: Vec<Vec<f64>> = (0..sh)
                .map(|y| {
                    let row: Vec<f64> = (0..sw).map(|x| src.pixel(x, y)[c] as f64).collect();
                    ref_axis(&row, w as usize)
                })
                .collect();
            (0..w as usize)
                .map(|x| ref_axis(&rows.iter().map(|r| r[x]).collect::<Vec<_>>(), h as usize))
                .collect()
        });
        let cols = &cols;
        (0..h as usize)
            .flat_map(|y| (0..w as usize).map(move |x| std::array::from_fn(|c| cols[c][x][y])))
            .collect()
    }

    /// Fails unless every channel of `got` is within 1 of the rounded reference.
    fn within_1(got: &Image, want: &[[f64; 4]]) -> Result<(), TestCaseError> {
        for y in 0..got.height() {
            for x in 0..got.width() {
                let (g, w) = (got.pixel(x, y), want[(y * got.width() + x) as usize]);
                for c in 0..4 {
                    prop_assert!(
                        (g[c] as f64 - w[c].round()).abs() <= 1.0,
                        "pixel ({x},{y}) channel {c}: got {}, reference {:.2}",
                        g[c],
                        w[c]
                    );
                }
            }
        }
        Ok(())
    }

    proptest! {
        #![proptest_config(config(256))]

        // Resizing by whole-number factors matches the textbook float filter within 1 level.
        // Each axis shrinks 1x..4x or grows 2x or 4x: those ratios have exact
        // 1/256 weights, so rounding between the two passes cannot pass 1.
        #[test]
        fn resize_matches_reference_on_both_axes(
            (src, w, h) in (whole_ratio(), whole_ratio())
                .prop_flat_map(|((sw, w), (sh, h))| (noise(sw, sh), Just(w), Just(h)))
        ) {
            within_1(&resize(&src, w, h), &ref_resize(&src, w, h))?;
        }

        // Resizing one side by any growth or whole-number shrink matches the filter within 1.
        #[test]
        fn resize_matches_reference_along_one_axis(
            (src, len, along_x) in (1..=12u32, 1..=12u32, any::<bool>())
                .prop_flat_map(|(s, o, ax)| (noise(s, o), 1..=40u32, Just(ax)))
        ) {
            let s = src.width();
            prop_assume!(len >= s || s % len == 0);
            // to resize along y, turn the image so its s-pixel side is vertical
            let (src, w, h) = if along_x {
                (src.clone(), len, src.height())
            } else {
                let t = Image::from_rgba(src.height(), s, transpose(&src)).unwrap();
                (t, src.height(), len)
            };
            within_1(&resize(&src, w, h), &ref_resize(&src, w, h))?;
        }

        // Shrinking by any ratio never invents colours: outputs stay within the pixels they cover.
        // Each output channel lies between the smallest and largest value of
        // the source pixels its footprint touches.
        #[test]
        fn resize_shrink_stays_within_covered_pixels(
            (src, w, h) in (1..=16u32, 1..=16u32)
                .prop_flat_map(|(sw, sh)| (noise(sw, sh), 1..=sw, 1..=sh))
        ) {
            let out = resize(&src, w, h);
            let (sw, sh) = (src.width(), src.height());
            // source span [i*s/len, (i+1)*s/len), widened to whole pixels
            let span = |i: u32, s: u32, len: u32| i * s / len..((i + 1) * s).div_ceil(len);
            for y in 0..h {
                for x in 0..w {
                    for c in 0..4 {
                        let touched: Vec<u8> = span(y, sh, h)
                            .flat_map(|sy| span(x, sw, w).map(move |sx| (sx, sy)))
                            .map(|(sx, sy)| src.pixel(sx, sy)[c])
                            .collect();
                        let v = out.pixel(x, y)[c];
                        let (lo, hi) = (touched.iter().min(), touched.iter().max());
                        prop_assert!(
                            lo <= Some(&v) && Some(&v) <= hi,
                            "pixel ({x},{y}) channel {c} = {v}, touched {touched:?}"
                        );
                    }
                }
            }
        }

    }

    // Shrinking averages whole source pixels, as docs/design.md (Picture preparation) specifies: output i
    // covers source [i*s/d, max(i*s/d + 1, (i+1)*s/d)), mean rounded half up.
    // (Not an exact area average: 5 -> 3 px of [255,0,0,0,0] gives 255, not 153.)
    #[test]
    fn resize_shrink_follows_the_plans_box() {
        let row = |vals: &[u8]| {
            let px = vals.iter().flat_map(|&v| [v, v, v, 255]).collect();
            Image::from_rgba(vals.len() as u32, 1, px).unwrap()
        };
        let reds = |img: &Image| {
            (0..img.width())
                .map(|x| img.pixel(x, 0)[0])
                .collect::<Vec<_>>()
        };
        // 5 -> 3: boxes [0,1) [1,3) [3,5)
        assert_eq!(reds(&resize(&row(&[255, 0, 0, 0, 0]), 3, 1)), [255, 0, 0]);
        assert_eq!(reds(&resize(&row(&[10, 21, 0, 0, 0]), 3, 1)), [10, 11, 0]); // 21/2 = 10.5 -> 11
        // 7 -> 2: boxes [0,3) [3,7); 91/3 = 30.3 -> 30, 10/4 = 2.5 -> 3
        assert_eq!(reds(&resize(&row(&[0, 30, 61, 1, 2, 3, 4]), 2, 1)), [30, 3]);
    }

    /// The RGBA bytes of `img` flipped across its diagonal.
    fn transpose(img: &Image) -> Vec<u8> {
        (0..img.width())
            .flat_map(|x| (0..img.height()).flat_map(move |y| img.pixel(x, y)))
            .collect()
    }

    /// The design's adjustment in f64 (docs/design.md, Picture preparation): contrast
    /// stretches each colour channel around mid-grey 128, then brightness
    /// multiplies it; each step clamps to 0..=255. 1.0 leaves a value alone.
    fn ref_adjust(v: u8, contrast: f64, brightness: f64) -> f64 {
        let stretched = ((v as f64 - 128.0) * contrast + 128.0).clamp(0.0, 255.0);
        (stretched * brightness).clamp(0.0, 255.0)
    }

    /// Adjusts a strip holding every value 0..=255 in each colour channel
    /// (in a different order per channel) and checks it against `ref_adjust`
    /// within 1 level, with alpha left alone.
    fn check_adjust(contrast: f32, brightness: f32, tolerance: f64) {
        let px = |v: u32| {
            [
                v as u8,
                (255 - v) as u8,
                (v * 7 % 256) as u8,
                (v * 3 % 256) as u8,
            ]
        };
        let mut img = Image::from_rgba(256, 1, (0..256).flat_map(px).collect()).unwrap();
        adjust(&mut img, contrast, brightness);
        for x in 0..256 {
            let (src, got) = (px(x), img.pixel(x, 0));
            assert_eq!(got[3], src[3], "alpha must not change");
            for c in 0..3 {
                let want = ref_adjust(src[c], contrast as f64, brightness as f64);
                assert!(
                    (got[c] as f64 - want.round()).abs() <= tolerance,
                    "value {} contrast {contrast} brightness {brightness}: got {}, formula {want:.2}",
                    src[c],
                    got[c]
                );
            }
        }
    }

    /// 0.0, 0.05, ..., 4.0: the whole allowed range of both settings.
    fn settings() -> impl Iterator<Item = f32> {
        (0..=80).map(|i| i as f32 / 20.0)
    }

    // Contrast alone follows (value - 128) * contrast + 128 within 1 level, over its whole range.
    #[test]
    fn adjust_contrast_matches_formula() {
        settings().for_each(|c| check_adjust(c, 1.0, 1.0));
    }

    // Brightness follows value * brightness within 1 level, also after a whole-number contrast.
    // A whole-number contrast stretches exactly, so the brightness step is
    // what is measured, and contrast-then-brightness order shows.
    #[test]
    fn adjust_brightness_matches_formula() {
        for c in [0.0, 1.0, 2.0, 3.0, 4.0] {
            settings().for_each(|b| check_adjust(c, b, 1.0));
        }
    }

    // Any contrast then any brightness stays within the error of the design's
    // 8-bit fixed point (c = round(contrast*256), b = round(brightness*256)):
    // the contrast step is off by at most 1.25 levels, brightness multiplies
    // that, and its own step adds at most 1.5.
    #[test]
    fn adjust_combined_stays_within_fixed_point_error() {
        for c in settings() {
            settings().for_each(|b| check_adjust(c, b, (1.25 * b as f64 + 2.0).floor()));
        }
    }

    // The integer steps in docs/design.md (Picture preparation), worked by hand.
    #[test]
    fn adjust_combined_follows_the_designs_integer_steps() {
        let one = |v: u8, contrast: f32, brightness: f32| {
            let mut img = Image::from_rgba(1, 1, vec![v, v, v, 255]).unwrap();
            adjust(&mut img, contrast, brightness);
            img.pixel(0, 0)[0]
        };
        // c = round(140.8) = 141, b = round(908.8) = 909;
        // (19 - 128) * 141 = -15369, >> 8 = -61, + 128 = 67; 67 * 909 >> 8 = 237
        assert_eq!(one(19, 0.55, 3.55), 237);
        // c = 128, b = round(563.2) = 563; -27 * 128 >> 8 = -14 -> 114; 114 * 563 >> 8 = 250
        assert_eq!(one(101, 0.5, 2.2), 250);
        // c = round(12.8) = 13, b = round(102.4) = 102; 118 * 13 >> 8 = 5 -> 133; 133 * 102 >> 8 = 52
        assert_eq!(one(246, 0.05, 0.4), 52);
    }

    // Perceived brightness matches 0.299 R + 0.587 G + 0.114 B within 1 level, for every colour.
    // Weights from ITU-R BT.601 (also the JPEG/JFIF luma).
    #[test]
    fn luma_matches_bt601() {
        for r in 0..=255u8 {
            for g in 0..=255u8 {
                for b in 0..=255u8 {
                    let want = 0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64;
                    let got = luma([r, g, b, 255]);
                    assert!(
                        (got as f64 - want.round()).abs() <= 1.0,
                        "({r},{g},{b}): got {got}, BT.601 {want:.2}"
                    );
                }
            }
        }
    }

    // On a see-through background the result follows Porter-Duff "over":
    // alpha = a + b(1 - a), colour = (c a + bg b (1 - a)) / alpha, within 1
    // level; where both are fully transparent the background is kept.
    #[test]
    fn composite_over_a_see_through_background_matches_porter_duff() {
        for bg in [
            [255, 255, 255, 0],
            [10, 200, 77, 1],
            [128, 1, 254, 128],
            [9, 9, 9, 254],
        ] {
            let pixels: Vec<u8> = (0..256u32)
                .flat_map(|a| {
                    (0..256u32)
                        .step_by(15)
                        .flat_map(move |v| [v as u8, (255 - v) as u8, 40, a as u8])
                })
                .collect();
            let mut img = Image::from_rgba(pixels.len() as u32 / 4, 1, pixels.clone()).unwrap();
            composite_over(&mut img, bg);
            for (x, src) in pixels.chunks(4).enumerate() {
                let got = img.pixel(x as u32, 0);
                let (a, b) = (src[3] as f64 / 255.0, bg[3] as f64 / 255.0);
                let out_a = a + b * (1.0 - a);
                if out_a == 0.0 {
                    assert_eq!(got, bg);
                    continue;
                }
                assert!(
                    (got[3] as f64 - (out_a * 255.0).round()).abs() <= 1.0,
                    "{src:?} over {bg:?}: {got:?}"
                );
                for c in 0..3 {
                    let want = (src[c] as f64 * a + bg[c] as f64 * b * (1.0 - a)) / out_a;
                    assert!(
                        (got[c] as f64 - want.round()).abs() <= 1.0,
                        "{src:?} over {bg:?}: {got:?}, want {want:.2}"
                    );
                }
            }
        }
    }

    // See-through pixels mix with the background by opacity, within 1 level, and become opaque.
    // out = (pixel * a + background * (255 - a)) / 255.
    #[test]
    fn composite_over_matches_alpha_blend() {
        let px = |v: u32, a: u32| [v as u8, (255 - v) as u8, (v * 7 % 256) as u8, a as u8];
        for bg in [
            [0, 0, 0, 255],
            [255; 4],
            [10, 200, 77, 255],
            [128, 1, 254, 255],
        ] {
            let mut img = Image::from_rgba(
                256,
                256,
                (0..256)
                    .flat_map(|a| (0..256).flat_map(move |v| px(v, a)))
                    .collect(),
            )
            .unwrap();
            composite_over(&mut img, bg);
            for a in 0..256 {
                for v in 0..256 {
                    let (src, got) = (px(v, a), img.pixel(v, a));
                    assert_eq!(got[3], 255);
                    for c in 0..3 {
                        let t = a as f64 / 255.0;
                        let want = src[c] as f64 * t + bg[c] as f64 * (1.0 - t);
                        assert!(
                            (got[c] as f64 - want.round()).abs() <= 1.0,
                            "{src:?} over {bg:?}: got {got:?}, blend {want:.2}"
                        );
                    }
                }
            }
        }
    }

    proptest! {
        #![proptest_config(config(256))]

        // The cover crop keeps the picture's centred square, untouched.
        // Largest square; the cut is split evenly between both sides (at most 1 px apart).
        #[test]
        fn cover_crop_takes_the_centred_square(w in 1..=30u32, h in 1..=30u32) {
            // every pixel names its own position
            let src = Image::from_rgba(
                w,
                h,
                (0..h).flat_map(|y| (0..w).flat_map(move |x| [x as u8, y as u8, 7, 255])).collect(),
            )
            .unwrap();
            let out = cover_crop(&src);
            let n = w.min(h);
            prop_assert_eq!((out.width(), out.height()), (n, n));
            let [ox, oy, ..] = out.pixel(0, 0).map(u32::from);
            for y in 0..n {
                for x in 0..n {
                    prop_assert_eq!(out.pixel(x, y), src.pixel(ox + x, oy + y));
                }
            }
            // cut on the left vs the right, and on the top vs the bottom
            prop_assert!(ox.abs_diff(w - n - ox) <= 1 && oy.abs_diff(h - n - oy) <= 1);
        }

        // Mono turns colours darker than mid-grey dark and brighter ones light.
        // Judged by BT.601 luma; colours within 2 levels of the split are
        // skipped (integer and float luma may disagree there).
        #[test]
        fn mono_splits_at_mid_grey(px in proptest::collection::vec(any::<[u8; 3]>(), 64)) {
            let (dark, light) = ([20, 30, 90, 255], [240, 230, 200, 255]);
            let rgba = px.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
            let mut img = Image::from_rgba(64, 1, rgba).unwrap();
            to_mono(&mut img, dark, light);
            for (x, p) in px.iter().enumerate() {
                let l = 0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64;
                if (l - 128.0).abs() >= 2.0 {
                    let want = if l < 128.0 { dark } else { light };
                    prop_assert_eq!(img.pixel(x as u32, 0), want, "{:?} luma {:.1}", p, l);
                }
            }
        }
    }

    // Every grey below 128 becomes the dark colour, and 128 and above the light colour.
    // For a grey, BT.601 luma is the grey itself: the weights sum to 1.
    #[test]
    fn mono_splits_greys_at_128() {
        let (dark, light) = ([20, 30, 90, 255], [240, 230, 200, 255]);
        let mut img =
            Image::from_rgba(256, 1, (0..=255u8).flat_map(|g| [g, g, g, 255]).collect()).unwrap();
        to_mono(&mut img, dark, light);
        for g in 0..256 {
            assert_eq!(
                img.pixel(g, 0),
                if g < 128 { dark } else { light },
                "grey {g}"
            );
        }
    }
}
