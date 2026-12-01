use crate::image::{Image, Rgba};
use crate::style::ColorMode;
use crate::{ArtOptions, Code, Error, Limits, Picture, Renderer, Result, Style};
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
pub struct GifWriter<W: Write> {
    renderer: Renderer,
    code: Code,
    style: Style,
    art: ArtOptions,
    limits: Limits,
    encoder: gif::Encoder<W>,
    pending: Vec<(Picture, u32)>,
    pushed: u32,
    input_pixels: u64,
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
            renderer: self.clone(),
            code: code.clone(),
            style: style.clone(),
            art: art.clone(),
            limits: options.limits,
            encoder,
            pending: Vec::new(),
            pushed: 0,
            input_pixels: 0,
        })
    }
}

impl<W: Write> GifWriter<W> {
    /// Adds a frame shown for `delay_ms` (GIF stores hundredths of a second;
    /// delays under 20 ms become 20 ms because browsers slow them down).
    pub fn push_frame(&mut self, frame: &Picture, delay_ms: u32) -> Result<()> {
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
        self.pending.push((frame.clone(), delay_ms));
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

    fn flush(&mut self) -> Result<()> {
        let pending = std::mem::take(&mut self.pending);
        let render = |(picture, delay_ms): &(Picture, u32)| -> Result<gif::Frame<'static>> {
            let img = self
                .renderer
                .render_art(&self.code, &self.style, picture, &self.art)?;
            let (palette, indices) = quantize(&img, &self.style, self.art.color == ColorMode::Mono);
            let side = img.width() as u16;
            let mut frame = gif::Frame::from_palette_pixels(side, side, indices, palette, None);
            frame.delay = ((delay_ms.saturating_add(5)) / 10).clamp(2, 65535) as u16;
            Ok(frame)
        };
        #[cfg(feature = "parallel")]
        let frames: Vec<Result<gif::Frame<'static>>> = {
            use rayon::prelude::*;
            pending.par_iter().map(render).collect()
        };
        #[cfg(not(feature = "parallel"))]
        let frames: Vec<Result<gif::Frame<'static>>> = pending.iter().map(render).collect();
        for frame in frames {
            self.encoder
                .write_frame(&frame?)
                .map_err(|e| Error::Encode(e.to_string()))?;
        }
        Ok(())
    }
}

fn batch_size() -> usize {
    #[cfg(feature = "parallel")]
    return rayon::current_num_threads().max(1);
    #[cfg(not(feature = "parallel"))]
    1
}

/// A local palette for one frame plus each pixel's palette index. The QR
/// colours get reserved slots so dots and patterns never shift colour.
fn quantize(img: &Image, style: &Style, mono: bool) -> (Vec<u8>, Vec<u8>) {
    let rgb = |c: Rgba| [c[0], c[1], c[2]];
    let pixels = img.pixels().as_chunks::<4>().0;
    if mono {
        let palette = [rgb(style.dark), rgb(style.light)].concat();
        let indices = pixels.iter().map(|p| u8::from(*p != style.dark)).collect();
        return (palette, indices);
    }
    let nq = color_quant::NeuQuant::new(10, 254, img.pixels());
    let mut palette = nq.color_map_rgb();
    palette.extend_from_slice(&rgb(style.dark));
    palette.extend_from_slice(&rgb(style.light));
    let indices = pixels
        .iter()
        .map(|p| match *p {
            p if p == style.dark => 254,
            p if p == style.light => 255,
            p => nq.index_of(&p) as u8,
        })
        .collect();
    (palette, indices)
}
