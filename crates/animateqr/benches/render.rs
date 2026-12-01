//! The four scenarios of docs/design.md (Performance targets). The wasm benches mirror these names
//! and inputs; docs/benchmarks.md records the parameters and the numbers.
use animateqr::*;
use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;

#[path = "../tests/common/pictures.rs"]
mod pictures;

const TEXT: &str = "https://example.com/animateqr";
const DELAY_MS: u32 = 40;

fn setup() -> (Renderer, Code, Style, ArtOptions) {
    let code = Code::encode(TEXT, &EncodeOptions::default()).unwrap();
    (
        Renderer::cpu(),
        code,
        Style::default(),
        ArtOptions::default(),
    )
}

/// The 400×300 "dark_photo" fixture.
fn photo() -> Image {
    let (_, p) = pictures::fixture_pictures().swap_remove(0);
    p.as_image().clone()
}

/// `w`×`h` RGBA pixels tiled from `src`, shifted `dx` pixels so frames differ.
fn tile(src: &Image, w: u32, h: u32, dx: u32) -> Vec<u8> {
    (0..h)
        .flat_map(|y| (0..w).flat_map(move |x| src.pixel((x + dx) % src.width(), y % src.height())))
        .collect()
}

fn picture(src: &Image, w: u32, h: u32, dx: u32) -> Picture {
    Picture::from_rgba(w, h, tile(src, w, h, dx), &Limits::default()).unwrap()
}

/// A 100-frame 480×480 GIF, each frame with its own palette.
fn gif_input(src: &Image) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = gif::Encoder::new(&mut out, 480, 480, &[]).unwrap();
    for i in 0..100 {
        let mut f = gif::Frame::from_rgba_speed(480, 480, &mut tile(src, 480, 480, i * 4), 30);
        f.delay = (DELAY_MS / 10) as u16;
        e.write_frame(&f).unwrap();
    }
    drop(e);
    out
}

fn art(c: &mut Criterion) {
    let (r, code, style, art) = setup();
    let src = photo();
    let big = picture(&src, 1200, 1200, 0);
    c.bench_function("art_1200", |b| {
        b.iter(|| r.render_art(&code, &style, black_box(&big), &art).unwrap())
    });
    // Already the code-area size, so fitting is a copy: one live-preview redraw.
    let side = code.size() as u32 * style.module_px;
    let fitted = picture(&src, side, side, 0);
    c.bench_function("art_redraw", |b| {
        b.iter(|| {
            r.render_art(&code, &style, black_box(&fitted), &art)
                .unwrap()
        })
    });
}

fn gif(c: &mut Criterion) {
    let (r, code, style, art) = setup();
    let options = GifOptions::default();
    let src = photo();
    let input = gif_input(&src);
    c.bench_function("gif_100x480", |b| {
        b.iter(|| gif_from_gif(&r, &code, &style, &art, black_box(&input), &options).unwrap())
    });
    // shortcut: 4 frames cycled (300 distinct 720p frames is ~1.1 GB); revisit if push_frame ever caches repeats.
    let frames: Vec<Picture> = (0..4).map(|i| picture(&src, 1280, 720, i * 8)).collect();
    c.bench_function("push_300x720p", |b| {
        b.iter(|| {
            let mut w = r
                .gif_writer(&code, &style, &art, Vec::new(), &options)
                .unwrap();
            for f in frames.iter().cycle().take(300) {
                w.push_frame(black_box(f), DELAY_MS).unwrap();
            }
            w.finish().unwrap()
        })
    });
}

criterion_group!(art_benches, art);
criterion_group! {
    name = gif_benches;
    config = Criterion::default().sample_size(10);
    targets = gif
}
criterion_main!(art_benches, gif_benches);
