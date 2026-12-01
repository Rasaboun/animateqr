mod common;
use animateqr::*;

fn decode(bytes: &[u8]) -> Vec<(Image, u16)> {
    let mut o = gif::DecodeOptions::new();
    o.set_color_output(gif::ColorOutput::RGBA);
    let mut d = o.read_info(bytes).unwrap();
    let (w, h) = (d.width() as u32, d.height() as u32);
    let mut v = vec![];
    while let Some(f) = d.read_next_frame().unwrap() {
        v.push((Image::from_rgba(w, h, f.buffer.to_vec()).unwrap(), f.delay));
    }
    v
}

fn write(frames: &[(Picture, u32)], opts: &GifOptions) -> Result<Vec<u8>> {
    let c = Code::encode("hello", &EncodeOptions::default()).unwrap();
    let mut w = Renderer::cpu().gif_writer(
        &c,
        &Style::default(),
        &ArtOptions::default(),
        Vec::new(),
        opts,
    )?;
    for (p, d) in frames {
        w.push_frame(p, *d)?;
    }
    w.finish()
}

fn pics() -> Vec<Picture> {
    common::pictures::fixture_pictures()
        .into_iter()
        .map(|(_, p)| p)
        .collect()
}

#[test]
fn one_frame_per_push_with_clamped_delays() {
    let p = pics();
    let out = write(
        &[(p[0].clone(), 15), (p[1].clone(), 5), (p[2].clone(), 1000)],
        &GifOptions::default(),
    )
    .unwrap();
    assert_eq!(
        decode(&out).iter().map(|f| f.1).collect::<Vec<_>>(),
        vec![2, 2, 100]
    );
}

#[test]
fn every_frame_scans_and_keeps_exact_qr_colours() {
    let frames: Vec<_> = pics().into_iter().map(|p| (p, 100)).collect();
    for (img, _) in decode(&write(&frames, &GifOptions::default()).unwrap()) {
        common::assert_scans(&img, "hello");
        // finder corner stays exactly the dark colour
        assert_eq!(img.pixel(4 * 8 + 3, 4 * 8 + 3), [0, 0, 0, 255]);
    }
}

#[test]
fn frames_of_any_size_are_fitted() {
    let l = Limits::default();
    let a = Picture::from_rgba(100, 50, vec![200; 100 * 50 * 4], &l).unwrap();
    let b = Picture::from_rgba(30, 300, vec![50; 30 * 300 * 4], &l).unwrap();
    let f = decode(&write(&[(a, 100), (b, 100)], &GifOptions::default()).unwrap());
    assert_eq!(f[0].0.width(), f[1].0.width());
}

#[test]
fn limits_empty_and_transparent_style() {
    let mut o = GifOptions::default();
    o.limits.max_frames = 2;
    let p = pics();
    assert!(matches!(
        write(
            &[(p[0].clone(), 10), (p[1].clone(), 10), (p[2].clone(), 10)],
            &o
        ),
        Err(Error::LimitExceeded(_))
    ));
    assert!(matches!(
        write(&[], &GifOptions::default()),
        Err(Error::InvalidOption(_))
    ));
    let mut s = Style::default();
    s.light = [255, 255, 255, 0];
    let c = Code::encode("hello", &EncodeOptions::default()).unwrap();
    assert!(matches!(
        Renderer::cpu().gif_writer(
            &c,
            &s,
            &ArtOptions::default(),
            Vec::new(),
            &GifOptions::default()
        ),
        Err(Error::InvalidOption(_))
    ));
}

// Also runs with --features parallel in CI, proving identical bytes.
#[test]
fn gif_output_is_stable() {
    let frames: Vec<_> = pics().into_iter().map(|p| (p, 80)).collect();
    common::assert_golden("art_gif", &write(&frames, &GifOptions::default()).unwrap());
}
