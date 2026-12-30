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

// 10 px modules at dot_ratio 0.5: the dot is 5 px wide and centred, so it
// covers pixels 3 to 6 fully and pixels 2 and 7 by half (2.5 px margins).
// Worked by hand with a red picture: weight 128/255 on the edges, 64/255 in
// the corners, (picture * (255 - w) + dot * w + 127) / 255 per channel.
#[test]
fn soft_dot_edges_blend_dot_and_picture() {
    let c = hello();
    let mut s = Style::default();
    s.module_px = 10;
    let red = [255, 0, 0, 255];
    let mut a = ArtOptions::default();
    a.dot_ratio = 0.5;
    let img = Renderer::cpu().render_art(&c, &s, &solid(red), &a).unwrap();
    let at = |mx: usize, my: usize, sx: u32, sy: u32| {
        img.pixel((mx as u32 + 4) * 10 + sx, (my as u32 + 4) * 10 + sy)
    };
    for dark in [true, false] {
        let (x, y) = (0..c.size())
            .flat_map(|y| (0..c.size()).map(move |x| (x, y)))
            .find(|&(x, y)| c.role(x, y) == ModuleRole::Data && c.is_dark(x, y) == dark)
            .unwrap();
        let (edge, corner) = if dark {
            ([127, 0, 0, 255], [191, 0, 0, 255])
        } else {
            ([255, 128, 128, 255], [255, 64, 64, 255])
        };
        for a in 3..7 {
            for b in 3..7 {
                assert_eq!(at(x, y, a, b), qr(&c, x, y), "dark {dark}: core");
            }
            for e in [2, 7] {
                assert_eq!(at(x, y, a, e), edge, "dark {dark}: edge row");
                assert_eq!(at(x, y, e, a), edge, "dark {dark}: edge column");
            }
            for m in [0, 1, 8, 9] {
                assert_eq!(at(x, y, a, m), red, "dark {dark}: margin");
            }
        }
        for (cx, cy) in [(2, 2), (2, 7), (7, 2), (7, 7)] {
            assert_eq!(at(x, y, cx, cy), corner, "dark {dark}: corner");
        }
    }
}

// Every 0.05 step of dot_ratio draws a different colour code at the default
// 8 px module, from 0.2 up to 1.0.
#[test]
fn every_dot_ratio_step_changes_a_colour_code() {
    let c = hello();
    let codes: Vec<Image> = (0..=16)
        .map(|k| {
            let mut a = ArtOptions::default();
            a.dot_ratio = (20 + 5 * k) as f32 / 100.0;
            Renderer::cpu()
                .render_art(&c, &Style::default(), &solid([255, 0, 0, 255]), &a)
                .unwrap()
        })
        .collect();
    for (k, pair) in codes.windows(2).enumerate() {
        let (from, to) = (20 + 5 * k, 25 + 5 * k);
        assert!(pair[0] != pair[1], "0.{from} and 0.{to} draw the same code");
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
    // default dot: 8 * 0.55 = 4.4 px, centred: pixels 2 to 5 inside, pixels 1
    // and 6 covered 0.2 each way, so the diagonal corners weigh 0.04 x 255 = 10
    for s in 2..6 {
        assert_eq!(block(&img, x, y, s, s), qr(&c, x, y));
    }
    let corner = if c.is_dark(x, y) {
        [245, 0, 0, 255]
    } else {
        [255, 10, 10, 255]
    };
    for s in [1, 6] {
        assert_eq!(block(&img, x, y, s, s), corner);
    }
    for s in [0, 7] {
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

/// A labelled case: how to draw it, and the text it must read as.
type ScanCase<'a> = (String, Box<dyn Fn() -> Image + Send + Sync + 'a>, &'a str);

/// The harness for the codes' finder patterns.
type Scan = fn(&Image, &str) -> Vec<String>;

/// Scans the cases on a few threads (the harness is slow) and reports every
/// failure at once. One batch runs at a time across all tests: rxing uses rayon,
/// whose waiting workers start other scans on top of their own stack, and a
/// hundred scans at once can overflow it.
fn assert_all_scan(cases: Vec<ScanCase<'_>>, scan: Scan) {
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let failures: Vec<String> = std::thread::scope(|s| {
        let running: Vec<_> = cases
            .chunks(cases.len().div_ceil(threads))
            .map(|chunk| {
                s.spawn(move || {
                    let run = |(name, render, text): &ScanCase<'_>| {
                        let f = scan(&render(), text);
                        (!f.is_empty()).then(|| format!("{name}: {f:?}"))
                    };
                    chunk.iter().filter_map(run).collect::<Vec<_>>()
                })
            })
            .collect();
        running
            .into_iter()
            .flat_map(|h| h.join().unwrap())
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
    assert_all_scan(cases, common::scan_failures);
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
    scan_at_every_module_size(|_, _| {}, common::scan_failures);
}

// So must round dots, with round finder patterns, at the ratios the docs give
// for them: 0.62 in colour, as much QR colour as a default square dot, and 0.7
// in mono.
#[test]
fn round_shapes_scan_at_every_module_size() {
    scan_at_every_module_size(
        |s, a| {
            (s.module_shape, s.finder_shape) = (ModuleShape::Round, FinderShape::Round);
            a.dot_ratio = match a.color {
                ColorMode::Mono => 0.7,
                _ => 0.62,
            };
        },
        common::round_scan_failures,
    );
}

// So must rounded finder and alignment patterns with rounded picture corners.
#[test]
fn rounded_corners_scan_at_every_module_size() {
    scan_at_every_module_size(set_rounded, common::round_scan_failures);
}

fn set_rounded(s: &mut Style, a: &mut ArtOptions) {
    (s.module_shape, s.finder_shape) = (ModuleShape::Round, FinderShape::Rounded);
    a.picture_corners = PictureCorners::Rounded;
    a.dot_ratio = match a.color {
        ColorMode::Mono => 0.7,
        _ => 0.62,
    };
}

// Larger versions have up to 46 alignment patterns, which readers use to follow
// a bent code: they must scan when those are rounded too.
#[test]
fn rounded_corners_scan_at_every_kind_of_version() {
    let pictures = common::pictures::fixture_pictures();
    let mut cases = Vec::new();
    for version in [1, 2, 6, 7, 10, 14, 21, 32, 40] {
        for (name, pic) in &pictures {
            for color in [ColorMode::Color, ColorMode::Mono] {
                let render = move || {
                    let mut e = EncodeOptions::default();
                    e.version = Some(version);
                    let (mut s, mut a) = (Style::default(), ArtOptions::default());
                    a.color = color;
                    set_rounded(&mut s, &mut a);
                    let code = Code::encode("hello", &e).unwrap();
                    Renderer::cpu().render_art(&code, &s, pic, &a).unwrap()
                };
                cases.push((
                    format!("version {version} {name} {color:?}"),
                    Box::new(render) as Box<dyn Fn() -> Image + Send + Sync>,
                    "hello",
                ));
            }
        }
    }
    assert_all_scan(cases, common::round_scan_failures);
}

/// `set` changes the default options once their colour mode is chosen.
fn scan_at_every_module_size(set: fn(&mut Style, &mut ArtOptions), scan: Scan) {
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
                    set(&mut s, &mut a);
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
    assert_all_scan(cases, scan);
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
