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

/// The largest difference of any channel between `a` and `b`, colours counted by
/// their alpha: the colour of a pixel that hardly shows hardly counts.
fn max_difference(a: &Image, b: &Image) -> u8 {
    assert_eq!((a.width(), a.height()), (b.width(), b.height()));
    let mut most = 0;
    for y in 0..a.height() {
        for x in 0..a.width() {
            let (p, q) = (a.pixel(x, y), b.pixel(x, y));
            let shown = |c: Rgba, i: usize| (c[i] as u32 * c[3] as u32 / 255) as u8;
            most = most.max(p[3].abs_diff(q[3]));
            for i in 0..3 {
                most = most.max(shown(p, i).abs_diff(shown(q, i)));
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
        a.picture_corners = PictureCorners::Rounded;
        let smoothing = compare(&Style::default(), &a);
        for (dark, light) in colours {
            let mut s = Style::default();
            (s.dark, s.light) = (dark, light);
            let most = compare(&s, &a);
            assert!(
                most <= smoothing + 2,
                "{dark:?} on {light:?} at {ratio}: differs by {most}, opaque by {smoothing}"
            );
        }
    }
}

/// How far resvg's smoothing may be from the exact share: it samples 4 rows per
/// pixel, so the flat top of a circle can be off by an eighth of the range, 32,
/// plus rounding.
const SMOOTHING: u8 = 34;

// Round dots and finder patterns are the raster's in the SVG too: smooth in
// colour, whole pixels in mono. Both scan.
#[test]
fn art_svg_round_shapes_match_the_raster() {
    let pic = &common::pictures::fixture_pictures()[1].1;
    let mut e = EncodeOptions::default();
    e.version = Some(7); // 6 alignment patterns, two of them on timing patterns
    let v7 = Code::encode("hello", &e).unwrap();
    let hello = hello();
    let looks = [
        (&hello, FinderShape::Round, PictureCorners::Square),
        (&v7, FinderShape::Rounded, PictureCorners::Rounded),
    ];
    let modes = [(ColorMode::Color, 0.62), (ColorMode::Mono, 0.7)];
    let cases = looks.into_iter().flat_map(|l| modes.map(|m| (l, m)));
    for ((code, finder, corners), (color, ratio)) in cases {
        for px in [8, 9, 16] {
            let mut s = Style::default();
            s.module_px = px;
            let mut a = ArtOptions::default();
            (a.color, a.dot_ratio) = (color, ratio);
            (s.module_shape, s.finder_shape) = (ModuleShape::Round, finder);
            a.picture_corners = corners;
            let drawn = svg_art(code, &s, pic, &a).unwrap();
            let smooth = drawn.contains("geometricPrecision");
            assert_eq!(smooth, color == ColorMode::Color);
            let raster = Renderer::cpu().render_art(code, &s, pic, &a).unwrap();
            let vector = common::rasterize_svg(&drawn);
            assert_eq!(common::round_scan_failures(&vector, "hello"), [""; 0]);
            if smooth {
                let most = max_difference(&raster, &vector);
                assert!(most <= SMOOTHING, "{px} px: differs by {most}");
                continue;
            }
            // Mono pixels are whole. Some centres lie within a tenth of a pixel
            // of a circle, and which side they fall on depends on how a viewer
            // draws arcs, so a few may differ.
            let off = (0..raster.height())
                .flat_map(|y| (0..raster.width()).map(move |x| (x, y)))
                .filter(|&(x, y)| raster.pixel(x, y) != vector.pixel(x, y))
                .count();
            let n = code.size();
            let dots = (0..n * n).filter(|i| code.role(i % n, i / n) == ModuleRole::Data);
            let most = 4 * dots.count() + (raster.width() * raster.height()) as usize / 100;
            assert!(off <= most, "mono at {px} px: {off} pixels differ");
        }
    }
}

// So are a plain code's, whichever of the two is round.
#[test]
fn plain_svg_round_shapes_match_the_raster() {
    use animateqr::{FinderShape as Finder, ModuleShape as Module};
    for shapes in [
        (Module::Round, Finder::Square),
        (Module::Square, Finder::Round),
        (Module::Round, Finder::Rounded),
    ] {
        for px in [4, 8, 9, 16] {
            let mut s = Style::default();
            (s.module_shape, s.finder_shape) = shapes;
            s.module_px = px;
            let vector = common::rasterize_svg(&svg(&hello(), &s).unwrap());
            assert_eq!(common::round_scan_failures(&vector, "hello"), [""; 0]);
            let raster = Renderer::cpu().render(&hello(), &s).unwrap();
            let most = max_difference(&raster, &vector);
            assert!(
                most <= SMOOTHING,
                "{shapes:?} at {px} px: differs by {most}"
            );
        }
    }
}
