use crate::{ArtOptions, Code, Error, GifOptions, Image, Limits, Picture, Renderer, Result, Style};
use std::num::NonZeroU64;

/// Reads an animated GIF frame by frame. Each item is the full canvas after
/// the frame is drawn (frames only cover part of the screen; GIF "disposal"
/// rules say what happens to that part afterwards) and its delay in ms.
pub struct GifFrames<'a> {
    decoder: gif::Decoder<&'a [u8]>,
    canvas: Image,
    limits: Limits,
    frames: u32,
    pixels: u64,
    done: bool,
    /// The decode buffer, reused for every frame.
    buffer: Vec<u8>,
    /// The canvas before the last "restore to previous" frame, reused.
    saved: Option<Image>,
    /// The last frame's disposal and its on-screen rectangle
    /// `(left, top, right, bottom)`, applied before the next frame is drawn.
    pending_disposal: Option<(gif::DisposalMethod, (u32, u32, u32, u32))>,
}

impl<'a> GifFrames<'a> {
    /// Checks the declared screen size against `limits` before allocating.
    pub fn new(bytes: &'a [u8], limits: &Limits) -> Result<GifFrames<'a>> {
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let frame_bytes = limits.max_width as u64 * limits.max_height as u64 * 4;
        if let Some(n) = NonZeroU64::new(frame_bytes) {
            options.set_memory_limit(gif::MemoryLimit::Bytes(n));
        }
        let decoder = options.read_info(bytes).map_err(unreadable)?;
        let (w, h) = (decoder.width() as u32, decoder.height() as u32);
        if w == 0 || h == 0 {
            return Err(Error::UnreadableImage("GIF screen has zero size".into()));
        }
        limits.check_size(w, h)?;
        Ok(GifFrames {
            decoder,
            canvas: Image::new(w, h, [0; 4]),
            limits: *limits,
            frames: 0,
            pixels: 0,
            done: false,
            buffer: Vec::new(),
            saved: None,
            pending_disposal: None,
        })
    }

    /// Draws the next frame and lends out the canvas, with no copy. The
    /// frame's disposal is applied at the start of the next call.
    pub(crate) fn next_canvas(&mut self) -> Result<Option<(&Image, u32)>> {
        if let Some((dispose, (left, top, x_end, y_end))) = self.pending_disposal.take() {
            match dispose {
                gif::DisposalMethod::Background => {
                    for y in top..y_end {
                        for x in left..x_end {
                            self.canvas.set_pixel(x, y, [0; 4]);
                        }
                    }
                }
                gif::DisposalMethod::Previous => {
                    if let Some(saved) = &self.saved {
                        self.canvas.copy_from(saved);
                    }
                }
                _ => {}
            }
        }
        // Read the frame header first and charge its declared size to the
        // limits before any pixel data is decoded.
        let Some(info) = self.decoder.next_frame_info().map_err(unreadable)? else {
            return Ok(None);
        };
        let (left, top) = (info.left as u32, info.top as u32);
        let (fw, fh) = (info.width as u32, info.height as u32);
        let (dispose, delay) = (info.dispose, info.delay);
        self.frames += 1;
        if self.frames > self.limits.max_frames {
            return Err(Error::LimitExceeded(
                "animation has more frames than the limits allow",
            ));
        }
        self.limits.check_size(fw, fh)?;
        let (w, h) = (self.canvas.width(), self.canvas.height());
        self.pixels += fw as u64 * fh as u64 + w as u64 * h as u64;
        if self.pixels > self.limits.max_total_pixels {
            return Err(Error::LimitExceeded(
                "animation has more pixels than the limits allow",
            ));
        }
        self.buffer.clear();
        self.buffer.resize(self.decoder.buffer_size(), 0);
        self.decoder
            .read_into_buffer(&mut self.buffer)
            .map_err(unreadable)?;
        if dispose == gif::DisposalMethod::Previous {
            match &mut self.saved {
                Some(saved) => saved.copy_from(&self.canvas),
                None => self.saved = Some(self.canvas.clone()),
            }
        }
        // Clip the frame rectangle to the screen.
        let (x_end, y_end) = ((left + fw).min(w), (top + fh).min(h));
        for y in top..y_end {
            for x in left..x_end {
                let i = (((y - top) * fw + (x - left)) * 4) as usize;
                let p = &self.buffer[i..i + 4];
                if p[3] != 0 {
                    self.canvas.set_pixel(x, y, [p[0], p[1], p[2], p[3]]);
                }
            }
        }
        self.pending_disposal = Some((dispose, (left, top, x_end, y_end)));
        Ok(Some((&self.canvas, delay as u32 * 10)))
    }
}

impl Iterator for GifFrames<'_> {
    type Item = Result<(Picture, u32)>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let item = self
            .next_canvas()
            .map(|frame| {
                frame.map(|(canvas, delay_ms)| (Picture::from_image(canvas.clone()), delay_ms))
            })
            .transpose();
        if !matches!(item, Some(Ok(_))) {
            self.done = true;
        }
        item
    }
}

/// Blends every frame of `gif` into an art code and returns the new GIF.
pub fn gif_from_gif(
    renderer: &Renderer,
    code: &Code,
    style: &Style,
    art: &ArtOptions,
    gif: &[u8],
    options: &GifOptions,
) -> Result<Vec<u8>> {
    let mut writer = renderer.gif_writer(code, style, art, Vec::new(), options)?;
    let mut frames = GifFrames::new(gif, &options.limits)?;
    let mut any = false;
    // each frame is drawn from the borrowed canvas, never copied
    while let Some((canvas, delay_ms)) = frames.next_canvas()? {
        writer.push_image(canvas, delay_ms)?;
        any = true;
    }
    if !any {
        return Err(Error::UnreadableImage("GIF has no frames".into()));
    }
    writer.finish()
}

fn unreadable(e: gif::DecodingError) -> Error {
    Error::UnreadableImage(e.to_string())
}

/// Fit an opaque AnimateQR GIF into a byte budget by sampling fewer frames.
/// Kept frames retain their dimensions and colours. Each skipped delay goes
/// to the preceding frame so the timeline and loop count stay intact.
pub fn fit_gif(bytes: &[u8], max_bytes: usize) -> Result<Vec<u8>> {
    let limits = Limits::for_check();
    let mut frames = GifFrames::new(bytes, &limits)?;
    if bytes.len() <= max_bytes {
        return Ok(bytes.to_vec());
    }
    let too_large = Error::LimitExceeded("animation cannot fit this file size");
    let encode_error = |e: gif::EncodingError| Error::Encode(e.to_string());
    // Sample evenly, using the original byte count as a first estimate.
    // Delta frames can cost more as standalone frames. Retry at a lower
    // rate if the actual encoded bytes exceed the budget.
    let mut rate = max_bytes as f64 / bytes.len() as f64;
    loop {
        let mut out = gif::Encoder::new(
            Vec::new(),
            frames.decoder.width(),
            frames.decoder.height(),
            &[],
        )
        .map_err(encode_error)?;
        out.set_repeat(frames.decoder.repeat())
            .map_err(encode_error)?;
        let mut pending: Option<gif::Frame<'static>> = None;
        let mut kept = 0;
        let mut next = 0.0;
        let mut count = 0;
        while let Some((canvas, delay_ms)) = frames.next_canvas()? {
            let delay = (delay_ms / 10) as u16;
            if count as f64 >= next {
                if let Some(frame) = pending.take() {
                    out.write_frame(&frame).map_err(encode_error)?;
                    if out.get_ref().len() >= max_bytes {
                        break;
                    }
                }
                // Decode disposal and transparency before sampling. The
                // displayed QR has at most 256 colours, even for a patch.
                let mut pixels = canvas.pixels().to_vec();
                let mut frame = gif::Frame::from_rgba(
                    canvas.width() as u16,
                    canvas.height() as u16,
                    &mut pixels,
                );
                frame.delay = delay;
                pending = Some(frame);
                kept += 1;
                next += 1.0 / rate;
            } else if let Some(frame) = &mut pending {
                frame.delay = frame.delay.checked_add(delay).ok_or(too_large.clone())?;
            }
            count += 1;
        }
        if let Some(frame) = pending {
            out.write_frame(&frame).map_err(encode_error)?;
            let result = out.into_inner().map_err(encode_error)?;
            if kept >= 2 && result.len() <= max_bytes {
                return Ok(result);
            }
        }
        if kept <= 2 {
            return Err(too_large);
        }
        rate *= 0.8;
        frames = GifFrames::new(bytes, &limits)?;
    }
}
