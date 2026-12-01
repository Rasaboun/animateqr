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
