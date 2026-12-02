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
    pub limits: Limits,
}

/// Writes an animated art QR code frame by frame. Frames are drawn and
/// encoded as they arrive, so memory does not grow with the frame count.
///
/// From its first frame until [`GifWriter::finish`], the writer keeps its
/// working buffers: about 8 bytes per output pixel (about 0.7 MB at the
/// default 296 px). With the `parallel` feature, frames are drawn in
/// batches of one per thread and it keeps that much per thread. To cap it,
/// push from inside your own rayon pool (`ThreadPool::install`) or set
/// `RAYON_NUM_THREADS`.
pub struct GifWriter<W: Write> {
    code: Code,
    style: Style,
    art: ArtOptions,
    limits: Limits,
    encoder: gif::Encoder<W>,
    /// Prepared picture layers (code-area size) waiting to be drawn: a batch
    /// holds one per thread. A pushed frame is never kept at full size.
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
        if self.pending.len() >= batch_size() {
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
        let draw = |(layer, delay_ms): &(Image, u32), slot: &mut (Image, Vec<u8>)| {
            compose_into(code, style, art, layer, &mut slot.0);
            let palette = quantize(&slot.0, style, mono, &mut slot.1);
            (palette, *delay_ms)
        };
        // With threads, each frame is also LZW-compressed on the batch's
        // threads instead of the writing one: `make_lzw_pre_encoded` makes
        // the same `lzw_encode` call as `write_frame`, so the bytes match.
        #[cfg(feature = "parallel")]
        let frames: Vec<gif::Frame> = {
            use rayon::prelude::*;
            let slots = self.slots.par_iter_mut();
            (self.pending.par_iter().zip(slots))
                .map(|(item, slot)| {
                    let (palette, delay_ms) = draw(item, slot);
                    let mut frame = gif_frame(side as u16, &slot.1, palette, delay_ms);
                    frame.make_lzw_pre_encoded();
                    frame
                })
                .collect()
        };
        #[cfg(not(feature = "parallel"))]
        let frames: Vec<gif::Frame> = (self.pending.iter().zip(&mut self.slots))
            .map(|(item, slot)| {
                let (palette, delay_ms) = draw(item, slot);
                gif_frame(side as u16, &slot.1, palette, delay_ms)
            })
            .collect();
        let layers = self.pending.drain(..).map(|(layer, _)| layer.into_pixels());
        self.free_layers.extend(layers);
        for frame in frames {
            #[cfg(feature = "parallel")]
            let written = self.encoder.write_lzw_pre_encoded_frame(&frame);
            #[cfg(not(feature = "parallel"))]
            let written = self.encoder.write_frame(&frame);
            written.map_err(|e| Error::Encode(e.to_string()))?;
        }
        Ok(())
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

fn batch_size() -> usize {
    #[cfg(feature = "parallel")]
    return rayon::current_num_threads().max(1);
    #[cfg(not(feature = "parallel"))]
    1
}

/// A local palette for one frame, writing each pixel's palette index into
/// `indices`. The QR colours get reserved slots so dots and patterns never
/// shift colour.
fn quantize(img: &Image, style: &Style, mono: bool, indices: &mut Vec<u8>) -> Vec<u8> {
    let rgb = |c: Rgba| [c[0], c[1], c[2]];
    let pixels = img.pixels().as_chunks::<4>().0;
    indices.clear();
    if mono {
        indices.extend(pixels.iter().map(|p| u8::from(*p != style.dark)));
        return [rgb(style.dark), rgb(style.light)].concat();
    }
    let nq = color_quant::NeuQuant::new(10, 254, img.pixels());
    let mut palette = nq.color_map_rgb();
    palette.extend_from_slice(&rgb(style.dark));
    palette.extend_from_slice(&rgb(style.light));
    indices.extend(pixels.iter().map(|p| match *p {
        p if p == style.dark => 254,
        p if p == style.light => 255,
        p => nq.index_of(&p) as u8,
    }));
    palette
}
