mod common;
use animateqr::*;
use gif::DisposalMethod::{Any, Background, Previous};

// red, blue, green, white
const PAL: [u8; 12] = [255, 0, 0, 0, 0, 255, 0, 255, 0, 255, 255, 255];

type F = (u16, u16, u16, u16, u8, gif::DisposalMethod, u16);

fn gif(w: u16, h: u16, frames: &[F]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut e = gif::Encoder::new(&mut out, w, h, &PAL).unwrap();
        for &(l, t, fw, fh, idx, dispose, delay) in frames {
            let mut f =
                gif::Frame::from_indexed_pixels(fw, fh, vec![idx; fw as usize * fh as usize], None);
            f.left = l;
            f.top = t;
            f.dispose = dispose;
            f.delay = delay;
            e.write_frame(&f).unwrap();
        }
    }
    out
}

#[test]
fn composites_frames_with_disposal() {
    let g = gif(
        4,
        4,
        &[
            (0, 0, 4, 4, 0, Any, 10),
            (0, 0, 2, 2, 1, Background, 10),
            (3, 3, 1, 1, 2, Previous, 10),
            (2, 2, 1, 1, 3, Any, 7),
        ],
    );
    let f: Vec<_> = GifFrames::new(&g, &Limits::default())
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    let px = |i: usize, x, y| f[i].0.as_image().pixel(x, y);
    assert_eq!(px(1, 0, 0), [0, 0, 255, 255]);
    assert_eq!(px(1, 3, 3), [255, 0, 0, 255]);
    assert_eq!(px(2, 0, 0)[3], 0); // cleared by Background
    assert_eq!(px(2, 3, 3), [0, 255, 0, 255]);
    assert_eq!(px(3, 3, 3), [255, 0, 0, 255]); // restored by Previous
    assert_eq!(px(3, 2, 2), [255, 255, 255, 255]);
    assert_eq!(f[3].1, 70);
}

#[test]
fn huge_screen_is_refused() {
    let g = gif(65535, 65535, &[(0, 0, 1, 1, 0, Any, 10)]);
    assert!(matches!(
        GifFrames::new(&g, &Limits::default()),
        Err(Error::LimitExceeded(_))
    ));
}

#[test]
fn too_many_frames_or_pixels_is_refused() {
    let g = gif(4, 4, &[(0, 0, 4, 4, 0, Any, 10); 3]);
    let mut l = Limits::default();
    l.max_frames = 2;
    assert!(matches!(
        GifFrames::new(&g, &l).unwrap().nth(2),
        Some(Err(Error::LimitExceeded(_)))
    ));
    // each 4x4 frame costs its own 16 pixels plus the 16-pixel screen
    let mut l = Limits::default();
    l.max_total_pixels = 40;
    assert!(matches!(
        GifFrames::new(&g, &l).unwrap().nth(1),
        Some(Err(Error::LimitExceeded(_)))
    ));
}

#[test]
fn bad_input_is_unreadable() {
    assert!(matches!(
        GifFrames::new(b"GIF89a\x04", &Limits::default()),
        Err(Error::UnreadableImage(_))
    ));
    let empty = gif(4, 4, &[]);
    let c = Code::encode("hi", &EncodeOptions::default()).unwrap();
    assert!(matches!(
        gif_from_gif(
            &Renderer::cpu(),
            &c,
            &Style::default(),
            &ArtOptions::default(),
            &empty,
            &GifOptions::default()
        ),
        Err(Error::UnreadableImage(_))
    ));
}

#[test]
fn frame_outside_screen_is_clipped() {
    let g = gif(4, 4, &[(2, 2, 3, 3, 1, Any, 10)]);
    let f = GifFrames::new(&g, &Limits::default())
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    assert_eq!(f.0.as_image().pixel(3, 3), [0, 0, 255, 255]);
}

#[test]
fn gif_from_gif_end_to_end() {
    let g = gif(
        120,
        120,
        &[
            (0, 0, 120, 120, 0, Any, 10),
            (0, 0, 120, 120, 1, Any, 20),
            (0, 0, 120, 120, 3, Any, 30),
        ],
    );
    let c = Code::encode("hello", &EncodeOptions::default()).unwrap();
    let out = gif_from_gif(
        &Renderer::cpu(),
        &c,
        &Style::default(),
        &ArtOptions::default(),
        &g,
        &GifOptions::default(),
    )
    .unwrap();
    let frames: Vec<_> = GifFrames::new(&out, &Limits::default())
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(
        frames.iter().map(|f| f.1).collect::<Vec<_>>(),
        vec![100, 200, 300]
    );
    for (p, _) in &frames {
        common::assert_scans(p.as_image(), "hello");
    }
}

// A frame's own declared size counts against the limits, before it is
// decoded; a tiny screen must not hide huge frames.
#[test]
fn frame_size_counts_against_limits() {
    let g = gif(4, 4, &[(0, 0, 2000, 2000, 1, Any, 10)]);
    let mut l = Limits::default();
    l.max_total_pixels = 1_000_000;
    assert!(matches!(
        GifFrames::new(&g, &l).unwrap().next(),
        Some(Err(Error::LimitExceeded(_)))
    ));
    let mut l = Limits::default();
    l.max_width = 100;
    assert!(matches!(
        GifFrames::new(&g, &l).unwrap().next(),
        Some(Err(Error::LimitExceeded(_)))
    ));
}
