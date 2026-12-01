//! Behaviour of the generated API beyond "same bytes as the core": defaults,
//! the scan check, the GIF writer's life cycle, misuse, and the rule that no
//! boundary code is written by hand.
use animateqr::{Code, EncodeOptions, Renderer, Style};
use animateqr_ffi::*;
use std::sync::Arc;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/");

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}{name}")).unwrap()
}

fn png_of(text: &str, options: Options) -> Vec<u8> {
    generate(text.into(), options, Format::Png).unwrap()
}

/// The frames of `gif` as the `gif` crate reads them: (count, delays in
/// hundredths of a second).
fn read_gif(gif: &[u8]) -> (usize, Vec<u16>) {
    let mut d = gif::DecodeOptions::new().read_info(gif).unwrap();
    let mut delays = Vec::new();
    while let Some(f) = d.read_next_frame().unwrap() {
        delays.push(f.delay);
    }
    (delays.len(), delays)
}

// Leaving every option out draws exactly what the core draws with its own defaults.
#[test]
fn default_options_draw_what_the_core_draws_by_default() {
    let core = Renderer::cpu()
        .render(
            &Code::encode("hello", &EncodeOptions::default()).unwrap(),
            &Style::default(),
        )
        .unwrap();
    assert!(png_of("hello", Options::default()) == animateqr::png(&core).unwrap());
}

// check() reports low contrast for a mid-tone blue on white, and passes the default colours.
#[test]
fn check_reports_low_contrast() {
    let blue = Options {
        dark: Some(Color {
            r: 0x3b,
            g: 0x82,
            b: 0xf6,
            a: 255,
        }),
        ..Options::default()
    };
    let r = check(png_of("hello", blue), "hello".into()).unwrap();
    assert!(
        !r.passed && r.low_contrast && r.decoded_text.is_none(),
        "{r:?}"
    );
    let r = check(png_of("hello", Options::default()), "hello".into()).unwrap();
    assert!(r.passed && !r.low_contrast, "{r:?}");
    assert_eq!(r.decoded_text.as_deref(), Some("hello"));
}

// check() reads the library's own large codes, which are bigger than the default picture limits (4096 px).
#[test]
fn check_reads_images_larger_than_picture_limits() {
    let text = "a".repeat(100);
    let big = Options {
        version: Some(40),
        module_px: Some(24),
        ..Options::default()
    };
    // (177 + 2 * 4) * 24 = 4440 px a side
    let r = check(png_of(&text, big), text).unwrap();
    assert!(r.passed, "{r:?}");
}

// Frames pushed to a GifWriter come out in order with their delays, as the gif crate reads them.
#[test]
fn gif_writer_round_trip() {
    let w = GifWriter::new("hello".into(), Options::default()).unwrap();
    w.push_frame(fixture("frame0.rgba"), 40, 30, 30).unwrap();
    w.push_frame(fixture("frame1.rgba"), 40, 30, 120).unwrap();
    // design: delay in hundredths = (ms + 5) / 10
    assert_eq!(read_gif(&w.finish().unwrap()), (2, vec![3, 12]));
}

// Using a GifWriter after finish(), including a second finish(), is an InvalidOption error.
#[test]
fn gif_writer_misuse_is_invalid_option() {
    let finished = AnimateqrError::InvalidOption {
        message: "GIF writer is already finished".into(),
    };
    let w = GifWriter::new("hello".into(), Options::default()).unwrap();
    w.push_frame(fixture("frame0.rgba"), 40, 30, 30).unwrap();
    w.finish().unwrap();
    assert_eq!(w.finish().unwrap_err(), finished);
    assert_eq!(
        w.push_frame(fixture("frame0.rgba"), 40, 30, 30)
            .unwrap_err(),
        finished
    );
    // a finish() that fails (no frames) also ends the writer
    let empty = GifWriter::new("hello".into(), Options::default()).unwrap();
    assert!(matches!(
        empty.finish(),
        Err(AnimateqrError::InvalidOption { .. })
    ));
    assert_eq!(empty.finish().unwrap_err(), finished);
}

// Two threads pushing to one GifWriter at once neither crash nor lose a frame.
#[test]
fn gif_writer_survives_two_threads_pushing() {
    let w = Arc::new(GifWriter::new("hello".into(), Options::default()).unwrap());
    std::thread::scope(|s| {
        for k in 0..2 {
            let w = Arc::clone(&w);
            s.spawn(move || {
                for _ in 0..3 {
                    w.push_frame(fixture(&format!("frame{k}.rgba")), 40, 30, 50)
                        .unwrap();
                }
            });
        }
    });
    assert_eq!(read_gif(&w.finish().unwrap()).0, 6);
}

// A frame buffer whose length is not width x height x 4 is a typed error, even when the sizes overflow.
#[test]
fn push_frame_refuses_wrong_buffer_sizes() {
    let w = GifWriter::new("hello".into(), Options::default()).unwrap();
    assert!(matches!(
        w.push_frame(vec![0; 399], 10, 10, 50),
        Err(AnimateqrError::InvalidOption { .. })
    ));
    // within the default limits, a giant frame is refused by the limits
    assert!(matches!(
        w.push_frame(vec![], u32::MAX, 1, 50),
        Err(AnimateqrError::LimitExceeded { .. })
    ));
    // with the limits opened up, u32::MAX x u32::MAX x 4 overflows: still a typed error
    let open = Options {
        limits: Some(Limits {
            max_width: Some(u32::MAX),
            max_height: Some(u32::MAX),
            max_frames: None,
            max_total_pixels: Some(u64::MAX),
        }),
        ..Options::default()
    };
    let w = GifWriter::new("hello".into(), open).unwrap();
    assert!(matches!(
        w.push_frame(vec![], u32::MAX, u32::MAX, 50),
        Err(AnimateqrError::InvalidOption { .. })
    ));
}

// Out-of-range options are InvalidOption errors that name the option, not clamped values.
#[test]
fn out_of_range_options_are_invalid_option() {
    let with_picture = |art: ArtOptions| Options {
        art: Some(ArtOptions {
            picture: Some(fixture("picture.png")),
            ..art
        }),
        ..Options::default()
    };
    let rows: Vec<(&str, Result<Vec<u8>, AnimateqrError>)> = vec![
        (
            "module_px",
            generate(
                "hello".into(),
                Options {
                    module_px: Some(0),
                    ..Options::default()
                },
                Format::Png,
            ),
        ),
        (
            "version",
            generate(
                "hello".into(),
                Options {
                    version: Some(41),
                    ..Options::default()
                },
                Format::Png,
            ),
        ),
        (
            "dot_ratio",
            generate(
                "hello".into(),
                with_picture(ArtOptions {
                    dot_ratio: Some(5.0),
                    ..ArtOptions::default()
                }),
                Format::Png,
            ),
        ),
        (
            "quality",
            generate(
                "hello".into(),
                Options::default(),
                Format::Jpeg { quality: 0 },
            ),
        ),
        (
            "quality",
            generate(
                "hello".into(),
                Options::default(),
                Format::Jpeg { quality: 101 },
            ),
        ),
    ];
    for (name, got) in rows {
        match got {
            Err(AnimateqrError::InvalidOption { message }) => {
                assert!(message.contains(name), "{name}: {message}")
            }
            other => panic!("{name}: {:?}", other.map(|b| b.len())),
        }
    }
}

// Text the old C API could not carry (an embedded NUL) and non-ASCII text read back exactly.
#[test]
fn text_with_nul_and_unicode_reads_back() {
    for text in ["a\u{0}b", "é 🎉 漢字"] {
        let r = check(png_of(text, Options::default()), text.into()).unwrap();
        assert!(r.passed, "{text:?}: {r:?}");
    }
}

// Empty or garbage picture, GIF and image bytes are UnreadableImage errors, not crashes.
#[test]
fn empty_or_garbage_inputs_are_unreadable_image() {
    let unreadable = |r: Result<(), AnimateqrError>| {
        assert!(
            matches!(r, Err(AnimateqrError::UnreadableImage { .. })),
            "{r:?}"
        )
    };
    for bytes in [vec![], b"garbage".to_vec()] {
        let o = Options {
            art: Some(ArtOptions {
                picture: Some(bytes.clone()),
                ..ArtOptions::default()
            }),
            ..Options::default()
        };
        unreadable(generate("hello".into(), o, Format::Png).map(drop));
        unreadable(generate_gif("hello".into(), Options::default(), bytes.clone()).map(drop));
        unreadable(check(bytes, "hello".into()).map(drop));
    }
}

// The crate's source holds no hand-written boundary code: UniFFI generates all of it.
#[test]
fn no_hand_written_boundary_code() {
    let (mut dirs, mut found) = (
        vec![std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src"
        ))],
        Vec::new(),
    );
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for bad in ["unsafe", "extern \"C\"", "no_mangle", "*const ", "*mut "] {
                if text.contains(bad) {
                    found.push(format!("{}: {bad}", path.display()));
                }
            }
        }
    }
    assert!(found.is_empty(), "{found:?}");
}
