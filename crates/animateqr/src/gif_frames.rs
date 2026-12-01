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
        })
    }

    fn next_frame(&mut self) -> Result<Option<(Picture, u32)>> {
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
        let mut buffer = vec![0; self.decoder.buffer_size()];
        self.decoder
            .read_into_buffer(&mut buffer)
            .map_err(unreadable)?;
        let before = (dispose == gif::DisposalMethod::Previous).then(|| self.canvas.clone());
        // Clip the frame rectangle to the screen.
        let (x_end, y_end) = ((left + fw).min(w), (top + fh).min(h));
        for y in top..y_end {
            for x in left..x_end {
                let i = (((y - top) * fw + (x - left)) * 4) as usize;
                let p = &buffer[i..i + 4];
                if p[3] != 0 {
                    self.canvas.set_pixel(x, y, [p[0], p[1], p[2], p[3]]);
                }
            }
        }
        let out = Picture::from_image(self.canvas.clone());
        let delay_ms = delay as u32 * 10;
        match dispose {
            gif::DisposalMethod::Background => {
                for y in top..y_end {
                    for x in left..x_end {
                        self.canvas.set_pixel(x, y, [0; 4]);
                    }
                }
            }
            gif::DisposalMethod::Previous => {
                if let Some(before) = before {
                    self.canvas = before;
                }
            }
            _ => {}
        }
        Ok(Some((out, delay_ms)))
    }
}

impl Iterator for GifFrames<'_> {
    type Item = Result<(Picture, u32)>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let item = self.next_frame().transpose();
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
    let mut any = false;
    for frame in GifFrames::new(gif, &options.limits)? {
        let (picture, delay_ms) = frame?;
        writer.push_frame(&picture, delay_ms)?;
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
