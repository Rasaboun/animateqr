mod common;
use animateqr::*;

fn hello() -> Code {
    Code::encode("hello", &EncodeOptions::default()).unwrap()
}

#[test]
fn basic_svg_is_one_path_and_matches_raster() {
    let s = svg(&hello(), &Style::default()).unwrap();
    assert_eq!(s.matches("<path").count(), 1);
    assert_eq!(
        common::rasterize_svg(&s),
        Renderer::cpu().render(&hello(), &Style::default()).unwrap()
    );
}

#[test]
fn art_svg_embeds_picture_once_and_scans() {
    let pic = &common::pictures::fixture_pictures()[1].1;
    let s = svg_art(&hello(), &Style::default(), pic, &ArtOptions::default()).unwrap();
    assert_eq!(s.matches("data:image/png;base64,").count(), 1);
    common::assert_scans(&common::rasterize_svg(&s), "hello");
}

#[test]
fn svg_outputs_are_stable() {
    common::assert_golden(
        "basic_svg",
        svg(&hello(), &Style::default()).unwrap().as_bytes(),
    );
}

// SVG dots follow the raster dot rule: exactly dot_ratio of the module in
// colour, drawn smooth like the raster's blended edges; whole pixels in mono;
// crisp when the edges fall on whole pixels.
#[test]
fn art_svg_dots_follow_the_dot_rule() {
    let pic = &common::pictures::fixture_pictures()[1].1;
    let smooth = r#"shape-rendering="geometricPrecision""#;
    let mut s = Style::default();
    s.module_px = 10;
    let mut a = ArtOptions::default();
    a.dot_ratio = 0.5;
    // colour: 5 px of 10, margins 2.5 px = 0.25 module
    let colour = svg_art(&hello(), &s, pic, &a).unwrap();
    assert!(colour.contains(".25 ") && colour.contains("h0.5v0.5h-0.5z"));
    assert!(colour.contains(smooth));
    // the default 0.55 scans at 10 px (0.5 is below it and need not)
    let default = svg_art(&hello(), &s, pic, &ArtOptions::default()).unwrap();
    common::assert_scans(&common::rasterize_svg(&default), "hello");
    // mono: 5 is as near 4 as 6, so the larger: 6 px of 10, margins 0.2 module
    a.color = ColorMode::Mono;
    let mono = svg_art(&hello(), &s, pic, &a).unwrap();
    assert!(mono.contains(".2 ") && mono.contains("h0.6v0.6h-0.6z"));
    assert!(!mono.contains(smooth));
    // colour, 4 px of 8: edges on whole pixels
    a.color = ColorMode::Color;
    let whole = svg_art(&hello(), &Style::default(), pic, &a).unwrap();
    assert!(whole.contains("h0.5v0.5h-0.5z") && !whole.contains(smooth));
}

/// The largest difference of any channel between `a` and `b`; the colour of
/// a pixel that is fully transparent in both doesn't count.
fn max_difference(a: &Image, b: &Image) -> u8 {
    assert_eq!((a.width(), a.height()), (b.width(), b.height()));
    let mut most = 0;
    for y in 0..a.height() {
        for x in 0..a.width() {
            let (p, q) = (a.pixel(x, y), b.pixel(x, y));
            let channels = if p[3] == 0 && q[3] == 0 { 3..4 } else { 0..4 };
            for c in channels {
                most = most.max(p[c].abs_diff(q[c]));
            }
        }
    }
    most
}

// With see-through colours the raster still draws what the SVG draws: the QR
// colours laid over the picture, which shows through a clear colour. Dot edges
// between pixels may differ by what resvg's smoothing differs for opaque
// colours; a hole in the raster would differ by up to 255.
#[test]
fn art_svg_matches_raster_with_see_through_colours() {
    let pic = &common::pictures::fixture_pictures()[1].1;
    let compare = |s: &Style, a: &ArtOptions| {
        let raster = Renderer::cpu().render_art(&hello(), s, pic, a).unwrap();
        max_difference(
            &raster,
            &common::rasterize_svg(&svg_art(&hello(), s, pic, a).unwrap()),
        )
    };
    let colours: [(Rgba, Rgba); 4] = [
        ([0, 0, 0, 255], [255, 255, 255, 0]),      // dark on clear
        ([255, 255, 255, 255], [0, 0, 0, 0]),      // a light code: white on clear
        ([20, 30, 90, 128], [255, 255, 255, 255]), // half see-through dark
        ([20, 30, 90, 128], [255, 255, 255, 0]),   // half see-through dark on clear
    ];
    // whole-pixel dot edges, then the studio's 0.4 with smoothed ones
    for ratio in [0.5, 0.4] {
        let mut a = ArtOptions::default();
        a.dot_ratio = ratio;
        let smoothing = compare(&Style::default(), &a);
        for (dark, light) in colours {
            let mut s = Style::default();
            (s.dark, s.light) = (dark, light);
            let most = compare(&s, &a);
            assert!(
                most <= smoothing + 1,
                "{dark:?} on {light:?} at {ratio}: differs by {most}, opaque by {smoothing}"
            );
        }
    }
}
