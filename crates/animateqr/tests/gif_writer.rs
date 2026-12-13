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
fn compact_gif_is_smaller_and_keeps_timing_and_qr_colours() {
    let frames: Vec<_> = pics().into_iter().map(|p| (p, 120)).collect();
    let mut opts = GifOptions::default();
    let normal = write(&frames, &opts).unwrap();
    opts.compact = true;
    let compact = write(&frames, &opts).unwrap();
    assert!(compact.len() < normal.len());
    let decoded = GifFrames::new(&compact, &Limits::default())
        .unwrap()
        .collect::<Result<Vec<_>>>()
        .unwrap();
    assert_eq!(decoded.len(), frames.len());
    for (picture, delay) in decoded {
        let img = picture.as_image();
        assert_eq!(delay, 120);
        assert_eq!(img.pixel(35, 35), [0, 0, 0, 255]);
        assert_eq!(img.pixel(0, 0), [255; 4]);
        common::assert_scans(img, "hello");
    }
}

#[test]
fn compact_frames_reuse_unchanged_pixels_without_changing_the_animation() {
    let mut opts = GifOptions::default();
    opts.compact = true;
    let p = pics();
    let single = |i: usize| write(&[(p[i].clone(), 100)], &opts).unwrap();
    let first = single(0);
    let second = single(1);
    let repeated = write(&vec![(p[0].clone(), 100); 10], &opts).unwrap();
    assert!(repeated.len() < first.len() + 1000);
    let mixed = write(
        &[
            (p[0].clone(), 100),
            (p[0].clone(), 200),
            (p[1].clone(), 300),
            (p[0].clone(), 70),
        ],
        &opts,
    )
    .unwrap();
    let a = decode(&first);
    let b = decode(&second);
    let decoded = GifFrames::new(&mixed, &Limits::default())
        .unwrap()
        .collect::<Result<Vec<_>>>()
        .unwrap();
    assert_eq!(decoded.len(), 4);
    for ((frame, ms), (expected, delay)) in decoded.iter().zip([
        (&a[0].0, 100),
        (&a[0].0, 200),
        (&b[0].0, 300),
        (&a[0].0, 70),
    ]) {
        assert_eq!(frame.as_image().pixels(), expected.pixels());
        assert_eq!(*ms, delay);
    }
}

#[cfg(feature = "scan-check")]
#[test]
fn fitting_an_oversize_gif_keeps_the_duration_and_exact_retained_frames() {
    let p = pics();
    let mut opts = GifOptions::default();
    opts.compact = true;
    opts.repeat = Some(3);
    let source: Vec<_> = (0..20)
        .map(|i| (p[i % p.len()].clone(), 40 + i as u32 * 10))
        .collect();
    let original = write(&source, &opts).unwrap();
    let limit = original.len() / 2;
    let fitted = fit_gif(&original, limit).unwrap();
    assert!(fitted.len() <= limit);
    assert_eq!(fit_gif(&original, original.len()).unwrap(), original);
    assert!(fit_gif(&original, 50).is_err());
    assert!(fit_gif(b"bad gif", 1).is_err());
    let frames = |bytes: &[u8]| {
        GifFrames::new(bytes, &Limits::default())
            .unwrap()
            .collect::<Result<Vec<_>>>()
            .unwrap()
    };
    let before = frames(&original);
    let after = frames(&fitted);
    assert!((2..before.len()).contains(&after.len()));
    assert_eq!(
        gif::DecodeOptions::new()
            .read_info(&fitted[..])
            .unwrap()
            .repeat(),
        gif::Repeat::Finite(3)
    );
    let mut original_time = 0;
    let mut elapsed = 0;
    let mut index = 0;
    for (frame, duration) in after {
        while original_time < elapsed {
            original_time += before[index].1;
            index += 1;
        }
        assert_eq!(original_time, elapsed);
        assert_eq!(
            frame.as_image().pixels(),
            before[index].0.as_image().pixels()
        );
        elapsed += duration;
    }
    assert_eq!(elapsed, 2700);
    assert!(check_gif(&fitted, "hello").unwrap().scan.passed);
}

#[cfg(feature = "scan-check")]
#[test]
fn gif_check_catches_a_different_code_after_a_good_first_frame() {
    let mut gif = Vec::new();
    let image = |text| {
        let code = Code::encode(text, &EncodeOptions::default()).unwrap();
        Renderer::cpu().render(&code, &Style::default()).unwrap()
    };
    let side = image("hello").width() as u16;
    {
        let mut writer = gif::Encoder::new(&mut gif, side, side, &[]).unwrap();
        for text in ["hello", "other"] {
            let mut pixels = image(text).pixels().to_vec();
            writer
                .write_frame(&gif::Frame::from_rgba(side, side, &mut pixels))
                .unwrap();
        }
    }
    let report = check_gif(&gif, "hello").unwrap();
    assert!(!report.scan.passed);
    assert_eq!(report.checked_frames, 2);
    assert_eq!(report.scan.decoded_text.as_deref(), Some("other"));
    assert!(!report.failed_at_half_size);
    assert!(check_gif(b"not a GIF", "hello").is_err());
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
