mod common;
use animateqr::{Code, EncodeOptions, Error, Limits, Picture, Renderer, Style, jpeg, png};

fn hello() -> animateqr::Image {
    Renderer::cpu()
        .render(
            &Code::encode("hello", &EncodeOptions::default()).unwrap(),
            &Style::default(),
        )
        .unwrap()
}

#[test]
fn png_round_trips_exactly() {
    let img = hello();
    let back = Picture::decode(&png(&img).unwrap(), &Limits::default()).unwrap();
    assert_eq!(back.as_image(), &img);
}

#[test]
fn jpeg_validates_quality_and_scans() {
    for q in [0, 101] {
        assert!(matches!(jpeg(&hello(), q), Err(Error::InvalidOption(_))));
    }
    let back = Picture::decode(&jpeg(&hello(), 90).unwrap(), &Limits::default()).unwrap();
    common::assert_scans(back.as_image(), "hello");
}

#[test]
fn outputs_are_stable() {
    common::assert_golden("basic_png", &png(&hello()).unwrap());
    common::assert_golden("basic_jpeg", &jpeg(&hello(), 90).unwrap());
}
