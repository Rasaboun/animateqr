mod common;
use animateqr::*;

fn solid(c: Rgba) -> Picture {
    Picture::from_rgba(300, 300, c.repeat(300 * 300), &Limits::default()).unwrap()
}
fn hello() -> Code {
    Code::encode("hello", &EncodeOptions::default()).unwrap()
}
fn block(img: &Image, mx: usize, my: usize, sx: u32, sy: u32) -> Rgba {
    img.pixel((mx as u32 + 4) * 8 + sx, (my as u32 + 4) * 8 + sy)
}
fn qr(c: &Code, x: usize, y: usize) -> Rgba {
    if c.is_dark(x, y) {
        [0, 0, 0, 255]
    } else {
        [255; 4]
    }
}
fn first_data(c: &Code) -> (usize, usize) {
    (0..c.size())
        .flat_map(|y| (0..c.size()).map(move |x| (x, y)))
        .find(|&(x, y)| c.role(x, y) == ModuleRole::Data)
        .unwrap()
}

#[test]
fn function_modules_are_solid() {
    let c = hello();
    let img = Renderer::cpu()
        .render_art(
            &c,
            &Style::default(),
            &solid([255, 0, 0, 255]),
            &ArtOptions::default(),
        )
        .unwrap();
    for y in 0..c.size() {
        for x in 0..c.size() {
            if c.role(x, y) == ModuleRole::Function {
                for sy in 0..8 {
                    for sx in 0..8 {
                        assert_eq!(block(&img, x, y, sx, sy), qr(&c, x, y));
                    }
                }
            }
        }
    }
}

#[test]
fn data_modules_show_dot_and_picture() {
    let c = hello();
    let img = Renderer::cpu()
        .render_art(
            &c,
            &Style::default(),
            &solid([255, 0, 0, 255]),
            &ArtOptions::default(),
        )
        .unwrap();
    let (x, y) = first_data(&c);
    // default dot: 8 * 0.5 = 4 px, with equal 2 px margins
    for s in 2..6 {
        assert_eq!(block(&img, x, y, s, s), qr(&c, x, y));
    }
    for s in [0, 1, 6, 7] {
        assert_eq!(block(&img, x, y, s, s), [255, 0, 0, 255]);
    }
}

#[test]
fn mono_uses_only_two_colours() {
    let mut a = ArtOptions::default();
    a.color = ColorMode::Mono;
    let pic = &common::pictures::fixture_pictures()[0].1;
    let img = Renderer::cpu()
        .render_art(&hello(), &Style::default(), pic, &a)
        .unwrap();
    assert!(
        img.pixels()
            .chunks(4)
            .all(|p| p == [0, 0, 0, 255] || p == [255; 4])
    );
}

#[test]
fn transparent_picture_renders_as_light() {
    let c = hello();
    let img = Renderer::cpu()
        .render_art(
            &c,
            &Style::default(),
            &solid([9, 9, 9, 0]),
            &ArtOptions::default(),
        )
        .unwrap();
    let (x, y) = first_data(&c);
    assert_eq!(block(&img, x, y, 0, 0), [255; 4]);
}

#[test]
fn rejects_bad_art_options() {
    let bad: [fn(&mut ArtOptions); 7] = [
        |a| a.dot_ratio = 0.19,
        |a| a.dot_ratio = 1.01,
        |a| a.dot_ratio = f32::NAN,
        |a| a.contrast = -0.1,
        |a| a.contrast = 4.1,
        |a| a.brightness = f32::NAN,
        |a| a.brightness = 4.1,
    ];
    for f in bad {
        let mut a = ArtOptions::default();
        f(&mut a);
        assert!(matches!(
            Renderer::cpu().render_art(&hello(), &Style::default(), &solid([0; 4]), &a),
            Err(Error::InvalidOption(_))
        ));
    }
}

/// Runs each case on its own thread (the scan harness is slow) and reports
/// every failure at once.
/// A labelled case: how to draw it, and the text it must read as.
type ScanCase<'a> = (String, Box<dyn Fn() -> Image + Send + Sync + 'a>, &'a str);

fn assert_all_scan(cases: Vec<ScanCase<'_>>) {
    let failures: Vec<String> = std::thread::scope(|s| {
        let running: Vec<_> = cases
            .iter()
            .map(|(name, render, text)| {
                s.spawn(move || {
                    let f = common::scan_failures(&render(), text);
                    (!f.is_empty()).then(|| format!("{name}: {f:?}"))
                })
            })
            .collect();
        running
            .into_iter()
            .filter_map(|h| h.join().unwrap())
            .collect()
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn art_codes_scan() {
    // long enough that the automatic version is > 1
    let long = format!("https://example.com/{}", "abcdefghij".repeat(8));
    let pictures = common::pictures::fixture_pictures();
    let mut cases = Vec::new();
    for (name, pic) in &pictures {
        for color in [ColorMode::Color, ColorMode::Mono] {
            for t in ["hello", long.as_str()] {
                let render = move || {
                    let mut a = ArtOptions::default();
                    a.color = color;
                    let code = Code::encode(t, &EncodeOptions::default()).unwrap();
                    Renderer::cpu()
                        .render_art(&code, &Style::default(), pic, &a)
                        .unwrap()
                };
                let label = format!("{name} {color:?} len {}", t.len());
                cases.push((
                    label,
                    Box::new(render) as Box<dyn Fn() -> Image + Send + Sync>,
                    t,
                ));
            }
        }
    }
    assert_all_scan(cases);
}

#[test]
fn art_outputs_are_stable() {
    let pic = &common::pictures::fixture_pictures()[0].1;
    for (n, color) in [
        ("art_color_png", ColorMode::Color),
        ("art_mono_png", ColorMode::Mono),
    ] {
        let mut a = ArtOptions::default();
        a.color = color;
        let img = Renderer::cpu()
            .render_art(&hello(), &Style::default(), pic, &a)
            .unwrap();
        common::assert_golden(n, &png(&img).unwrap());
    }
}

// Every module size the API accepts for art codes must pass the scan
// harness with default options (see docs/tuning.md).
#[test]
fn art_codes_scan_at_every_module_size() {
    let pictures = common::pictures::fixture_pictures();
    let mut cases = Vec::new();
    for px in (8..=16).chain([20, 24, 28, 32]) {
        for (name, pic) in &pictures {
            for color in [ColorMode::Color, ColorMode::Mono] {
                let render = move || {
                    let mut s = Style::default();
                    s.module_px = px;
                    let mut a = ArtOptions::default();
                    a.color = color;
                    Renderer::cpu().render_art(&hello(), &s, pic, &a).unwrap()
                };
                let label = format!("module_px {px} {name} {color:?}");
                cases.push((
                    label,
                    Box::new(render) as Box<dyn Fn() -> Image + Send + Sync>,
                    "hello",
                ));
            }
        }
    }
    assert_all_scan(cases);
}

// Below 8 px per module, art codes do not survive the scan degradations at
// any dot size, so they are refused.
#[test]
fn art_codes_need_module_px_8() {
    let mut s = Style::default();
    s.module_px = 7;
    let pic = &common::pictures::fixture_pictures()[0].1;
    assert!(matches!(
        Renderer::cpu().render_art(&hello(), &s, pic, &ArtOptions::default()),
        Err(Error::InvalidOption(_))
    ));
    assert!(Renderer::cpu().render(&hello(), &s).is_ok()); // plain codes keep 4..=32
}
