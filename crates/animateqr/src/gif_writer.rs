use crate::image::{Image, Rgba};
use crate::render::{compose_into, prepare_picture};
use crate::style::ColorMode;
use crate::{ArtOptions, Code, Error, Limits, Picture, Renderer, Result, Style};
use std::borrow::Cow;
use std::io::Write;

/// Options for animated GIF output.
#[non_exhaustive]
#[derive(Clone, Debug, Default)]
pub struct GifOptions {
    /// How many times the animation repeats; `None` loops forever.
    pub repeat: Option<u16>,
    /// Use up to 64 colours and reuse unchanged pixels across frames.
    /// QR colours stay exact.
    pub compact: bool,
    pub limits: Limits,
}

/// Writes an animated art QR code frame by frame. Frames are drawn and
/// encoded as they arrive, so memory does not grow with the frame count.
///
/// From its first frame until [`GifWriter::finish`], the writer keeps its
/// working buffers: about 8 bytes per output pixel for each frame drawn at
/// once (about 0.7 MB at the default 296 px). With the `parallel` feature,
/// frames are drawn in batches of one per thread, but no more than fit in
/// 64 MiB, so large codes are drawn on fewer threads. A batch always holds
/// at least one frame, however large.
pub struct GifWriter<W: Write> {
    code: Code,
    style: Style,
    art: ArtOptions,
    previous: Option<PreviousFrame>,
    limits: Limits,
    encoder: gif::Encoder<W>,
    /// Prepared picture layers (code-area size) waiting to be drawn, up to
    /// [`frames_in_flight`]. A pushed frame is never kept at full size.
    pending: Vec<(Image, u32)>,
    pushed: u32,
    input_pixels: u64,
    /// Buffers reused frame after frame, so a long animation allocates
    /// almost nothing per frame: resize scratch space, spent layers, and
    /// one composed frame plus its palette indices per batch slot.
    spare: Vec<u8>,
    free_layers: Vec<Vec<u8>>,
    slots: Vec<(Image, Vec<u8>)>,
}

impl Renderer {
    /// Starts an animated GIF. Every pushed frame becomes the picture of an
    /// art code drawn with `code`, `style` and `art`.
    pub fn gif_writer<W: Write>(
        &self,
        code: &Code,
        style: &Style,
        art: &ArtOptions,
        out: W,
        options: &GifOptions,
    ) -> Result<GifWriter<W>> {
        style.validate()?;
        art.validate(style)?;
        if style.dark[3] != 255 || style.light[3] != 255 {
            return Err(Error::InvalidOption(
                "GIF output needs opaque dark and light colours",
            ));
        }
        let side = u16::try_from(style.side_px(code.size()))
            .map_err(|_| Error::InvalidOption("GIF frames must be at most 65535 pixels wide"))?;
        let mut encoder =
            gif::Encoder::new(out, side, side, &[]).map_err(|e| Error::Encode(e.to_string()))?;
        encoder
            .set_repeat(match options.repeat {
                None => gif::Repeat::Infinite,
                Some(n) => gif::Repeat::Finite(n),
            })
            .map_err(|e| Error::Encode(e.to_string()))?;
        Ok(GifWriter {
            code: code.clone(),
            style: style.clone(),
            art: art.clone(),
            previous: options.compact.then(PreviousFrame::default),
            limits: options.limits,
            encoder,
            pending: Vec::new(),
            pushed: 0,
            input_pixels: 0,
            spare: Vec::new(),
            free_layers: Vec::new(),
            slots: Vec::new(),
        })
    }
}

impl<W: Write> GifWriter<W> {
    /// Adds a frame shown for `delay_ms` (GIF stores hundredths of a second;
    /// delays under 20 ms become 20 ms because browsers slow them down).
    pub fn push_frame(&mut self, frame: &Picture, delay_ms: u32) -> Result<()> {
        self.push_image(frame.as_image(), delay_ms)
    }

    /// [`Self::push_frame`] for a frame the library already holds as an image.
    pub(crate) fn push_image(&mut self, frame: &Image, delay_ms: u32) -> Result<()> {
        if self.pushed >= self.limits.max_frames {
            return Err(Error::LimitExceeded(
                "animation has more frames than the limits allow",
            ));
        }
        self.input_pixels += frame.width() as u64 * frame.height() as u64;
        if self.input_pixels > self.limits.max_total_pixels {
            return Err(Error::LimitExceeded(
                "animation has more pixels than the limits allow",
            ));
        }
        self.pushed += 1;
        // Shrunk to the code area at once (the resize itself uses every
        // thread with `parallel`), so no frame is kept at full size.
        let buffer = self.free_layers.pop().unwrap_or_default();
        let layer = prepare_picture(
            &self.code,
            &self.style,
            frame,
            &self.art,
            &mut self.spare,
            buffer,
        );
        self.pending.push((layer, delay_ms));
        let side = self.style.side_px(self.code.size());
        let area = self.code.size() as u32 * self.style.module_px;
        if self.pending.len() >= frames_in_flight(threads(), side, area) {
            self.flush()?;
        }
        Ok(())
    }

    /// Writes any buffered frames and the GIF trailer; returns the writer.
    pub fn finish(mut self) -> Result<W> {
        self.flush()?;
        if self.pushed == 0 {
            return Err(Error::InvalidOption("no frames were pushed"));
        }
        self.encoder
            .into_inner()
            .map_err(|e| Error::Encode(e.to_string()))
    }

    /// Draws the pending layers (in parallel with `parallel`) and encodes
    /// them in order.
    fn flush(&mut self) -> Result<()> {
        let side = self.style.side_px(self.code.size());
        while self.slots.len() < self.pending.len() {
            let canvas = Image::new(side, side, self.style.light);
            self.slots.push((canvas, Vec::new()));
        }
        let (code, style, art) = (&self.code, &self.style, &self.art);
        let mono = art.color == ColorMode::Mono;
        let compact = self.previous.is_some();
        let draw = |(layer, delay_ms): &(Image, u32), slot: &mut (Image, Vec<u8>)| {
            compose_into(code, style, art, layer, &mut slot.0);
            let palette = quantize(&slot.0, style, mono, compact, &mut slot.1);
            (palette, *delay_ms)
        };
        // With threads, each frame is also LZW-compressed on the batch's
        // threads instead of the writing one: `make_lzw_pre_encoded` makes
        // the same `lzw_encode` call as `write_frame`, so the bytes match.
        #[cfg(feature = "parallel")]
        let frames: Vec<_> = {
            use rayon::prelude::*;
            let slots = self.slots.par_iter_mut();
            (self.pending.par_iter().zip(slots))
                .map(|(item, slot)| {
                    let (palette, delay_ms) = draw(item, slot);
                    let mut frame = gif_frame(side as u16, &slot.1, palette, delay_ms);
                    frame.make_lzw_pre_encoded();
                    (frame, &slot.1)
                })
                .collect()
        };
        #[cfg(not(feature = "parallel"))]
        let frames: Vec<_> = (self.pending.iter().zip(&mut self.slots))
            .map(|(item, slot)| {
                let (palette, delay_ms) = draw(item, slot);
                let mut frame = gif_frame(side as u16, &slot.1, palette, delay_ms);
                if compact {
                    frame.make_lzw_pre_encoded();
                }
                (frame, &slot.1)
            })
            .collect();
        let layers = self.pending.drain(..).map(|(layer, _)| layer.into_pixels());
        self.free_layers.extend(layers);
        for (frame, indices) in frames {
            let written = if let Some(previous) = &mut self.previous {
                let patch = previous.patch(&frame, indices);
                self.encoder
                    .write_lzw_pre_encoded_frame(patch.as_ref().unwrap_or(&frame))
            } else if cfg!(feature = "parallel") {
                self.encoder.write_lzw_pre_encoded_frame(&frame)
            } else {
                self.encoder.write_frame(&frame)
            };
            written.map_err(|e| Error::Encode(e.to_string()))?;
        }
        Ok(())
    }
}

/// One byte per pixel plus the last local palette. An index can mean a
/// different colour in each frame, so compare RGB before reusing a pixel.
#[derive(Default)]
struct PreviousFrame {
    indices: Vec<u8>,
    palette: Vec<u8>,
}

impl PreviousFrame {
    fn patch(&mut self, full: &gif::Frame<'_>, indices: &[u8]) -> Option<gif::Frame<'static>> {
        let palette = full.palette.as_ref().unwrap();
        let patch = if self.indices.is_empty() {
            self.indices.resize(indices.len(), 0);
            None
        } else {
            self.difference(full, indices, palette)
        };
        self.indices.copy_from_slice(indices);
        self.palette.clone_from(palette);
        patch
    }

    fn difference(
        &mut self,
        full: &gif::Frame<'_>,
        indices: &[u8],
        palette: &[u8],
    ) -> Option<gif::Frame<'static>> {
        let width = full.width as usize;
        let old = self.palette.as_chunks::<3>().0;
        let new = palette.as_chunks::<3>().0;
        let mut used = [false; 64];
        let (mut left, mut top, mut right, mut bottom) = (width, full.height as usize, 0, 0);
        // Reuse the old index buffer as scratch. 255 is outside the compact palette.
        for (i, (prev, &next)) in self.indices.iter_mut().zip(indices).enumerate() {
            if old[*prev as usize] == new[next as usize] {
                *prev = 255;
                continue;
            }
            *prev = next;
            used[next as usize] = true;
            let (x, y) = (i % width, i / width);
            left = left.min(x);
            right = right.max(x + 1);
            top = top.min(y);
            bottom = bottom.max(y + 1);
        }
        // A transparent single pixel carries a duplicate frame's delay.
        if right == 0 {
            let mut hold = gif::Frame {
                width: 1,
                height: 1,
                delay: full.delay,
                transparent: Some(0),
                palette: Some(vec![0; 6]),
                buffer: Cow::Owned(vec![0]),
                ..gif::Frame::default()
            };
            hold.make_lzw_pre_encoded();
            return Some(hold);
        }
        let transparent = used[..new.len()]
            .iter()
            .position(|&x| !x)
            .unwrap_or(new.len());
        let mut colours = palette.to_vec();
        if transparent == new.len() {
            colours.extend_from_slice(&[0; 3]);
        }
        let mut pixels = Vec::with_capacity((right - left) * (bottom - top));
        for y in top..bottom {
            let row = &self.indices[y * width + left..y * width + right];
            pixels.extend(
                row.iter()
                    .map(|&x| if x == 255 { transparent as u8 } else { x }),
            );
        }
        let mut patch = gif::Frame {
            left: left as u16,
            top: top as u16,
            width: (right - left) as u16,
            height: (bottom - top) as u16,
            delay: full.delay,
            transparent: Some(transparent as u8),
            palette: Some(colours),
            buffer: Cow::Owned(pixels),
            ..gif::Frame::default()
        };
        patch.make_lzw_pre_encoded();
        // An extra transparent colour doubles the GIF colour table. On busy
        // scenes the opaque frame can still be cheaper, even after cropping.
        let extra = if transparent == new.len() {
            palette.len()
        } else {
            0
        };
        (patch.buffer.len() + extra < full.buffer.len()).then_some(patch)
    }
}

/// A full-screen GIF frame over borrowed palette indices: the same frame
/// `gif::Frame::from_palette_pixels` builds, without copying the indices.
fn gif_frame(side: u16, indices: &[u8], palette: Vec<u8>, delay_ms: u32) -> gif::Frame<'_> {
    gif::Frame {
        width: side,
        height: side,
        buffer: Cow::Borrowed(indices),
        palette: Some(palette),
        delay: ((delay_ms.saturating_add(5)) / 10).clamp(2, 65535) as u16,
        ..gif::Frame::default()
    }
}

fn threads() -> usize {
    #[cfg(feature = "parallel")]
    return rayon::current_num_threads().max(1);
    #[cfg(not(feature = "parallel"))]
    1
}

/// Most memory the frames drawn at once may take, in bytes.
const FLIGHT_BUDGET: u64 = 64 << 20;

/// How many frames are drawn at once: one per thread, but no more than fit
/// in [`FLIGHT_BUDGET`], and at least one. Each frame in flight holds its
/// picture layer (RGBA, `area` square) and its composed frame (RGBA, `side`
/// square) with one palette index per pixel.
fn frames_in_flight(threads: usize, side: u32, area: u32) -> usize {
    let frame = 4 * u64::from(area).pow(2) + 5 * u64::from(side).pow(2);
    (FLIGHT_BUDGET / frame).clamp(1, threads as u64) as usize
}

/// A local palette for one frame, writing each pixel's palette index into
/// `indices`. The QR colours get reserved slots so dots and patterns never
/// shift colour.
fn quantize(
    img: &Image,
    style: &Style,
    mono: bool,
    compact: bool,
    indices: &mut Vec<u8>,
) -> Vec<u8> {
    let rgb = |c: Rgba| [c[0], c[1], c[2]];
    let pixels = img.pixels().as_chunks::<4>().0;
    indices.clear();
    if mono {
        indices.extend(pixels.iter().map(|p| u8::from(*p != style.dark)));
        return [rgb(style.dark), rgb(style.light)].concat();
    }
    let nq = color_quant::NeuQuant::new(10, if compact { 64 } else { 254 }, img.pixels());
    let mut palette = nq.color_map_rgb();
    let (dark, light) = if compact {
        // 64 is NeuQuant's smallest recommended palette. Pin the two closest
        // entries to the QR colours so the indices still fit in six bits.
        let dark = nq.index_of(&style.dark);
        let mut light = nq.index_of(&style.light);
        if light == dark {
            light = (dark + 1) % 64;
        }
        palette[3 * dark..3 * dark + 3].copy_from_slice(&rgb(style.dark));
        palette[3 * light..3 * light + 3].copy_from_slice(&rgb(style.light));
        (dark as u8, light as u8)
    } else {
        palette.extend_from_slice(&rgb(style.dark));
        palette.extend_from_slice(&rgb(style.light));
        (254, 255)
    };
    indices.extend(pixels.iter().map(|p| match *p {
        p if p == style.dark => dark,
        p if p == style.light => light,
        p => nq.index_of(&p) as u8,
    }));
    palette
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_in_flight_fit_the_budget() {
        // (threads, side, code area) -> frames drawn at once
        let cases = [
            ((11, 296, 232), 11),  // default size: one per thread
            ((6, 1184, 928), 6),   // 1184 px on a 6-core phone: still one per thread
            ((11, 1696, 1440), 2), // 23 MB frames
            ((11, 1952, 1696), 2), // 31 MB frames
            ((11, 6688, 5664), 1), // 352 MB frames: never fewer than one
            ((1, 1952, 1696), 1),  // one thread
        ];
        for ((threads, side, area), want) in cases {
            assert_eq!(frames_in_flight(threads, side, area), want, "{side} px");
        }
    }
}
