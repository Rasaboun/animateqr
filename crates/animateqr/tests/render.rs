use animateqr::{Code, EncodeOptions, Error, Renderer, Style};

fn code(t: &str) -> Code {
    Code::encode(t, &EncodeOptions::default()).unwrap()
}

#[test]
fn basic_geometry_and_colours() {
    let c = code("hello");
    let img = Renderer::cpu().render(&c, &Style::default()).unwrap();
    let side = (c.size() as u32 + 8) * 8;
    assert_eq!((img.width(), img.height()), (side, side));
    assert_eq!(img.pixel(0, 0), [255, 255, 255, 255]);
    for y in 0..c.size() {
        for x in 0..c.size() {
            let px = img.pixel((x as u32 + 4) * 8 + 4, (y as u32 + 4) * 8 + 4);
            let want = if c.is_dark(x, y) {
                [0, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            };
            assert_eq!(px, want, "module ({x},{y})");
        }
    }
}

#[test]
fn custom_style_is_used() {
    let mut s = Style::default();
    s.module_px = 4;
    s.quiet_zone = 6;
    s.dark = [20, 40, 120, 255];
    let c = code("hello");
    let img = Renderer::cpu().render(&c, &s).unwrap();
    assert_eq!(img.width(), (c.size() as u32 + 12) * 4);
    // top-left finder corner is dark
    assert_eq!(img.pixel(6 * 4, 6 * 4), [20, 40, 120, 255]);
}

#[test]
fn rejects_bad_style() {
    let bad: [fn(&mut Style); 6] = [
        |s| s.module_px = 3,
        |s| s.module_px = 33,
        |s| s.quiet_zone = 3,
        |s| s.quiet_zone = 17,
        |s| s.light = s.dark,
        |s| std::mem::swap(&mut s.dark, &mut s.light),
    ];
    for f in bad {
        let mut s = Style::default();
        f(&mut s);
        assert!(matches!(
            Renderer::cpu().render(&code("x"), &s),
            Err(Error::InvalidOption(_))
        ));
    }
}

#[test]
fn shared_types_are_send_sync() {
    fn a<T: Send + Sync>() {}
    a::<Renderer>();
    a::<animateqr::Code>();
    a::<animateqr::Image>();
}

// Colours are compared as they look over white: an invisible dark colour
// (e.g. a C caller who leaves alpha at 0) cannot scan, while a transparent
// light background is fine. Faint pairs are covered by the contrast tests below.
#[test]
fn transparent_dark_is_refused_transparent_light_is_allowed() {
    let mut s = Style::default();
    s.dark = [0, 0, 0, 0];
    assert!(matches!(
        Renderer::cpu().render(&code("x"), &s),
        Err(Error::InvalidOption(_))
    ));
    let mut s = Style::default();
    s.light = [255, 255, 255, 0];
    assert!(Renderer::cpu().render(&code("x"), &s).is_ok());
}

// Colour pairs need a brightness gap of at least 20% (51 of 255), the lowest
// passing symbol-contrast grade in ISO/IEC 15415. A grey g has brightness g.
fn grey(g: u8) -> [u8; 4] {
    [g, g, g, 255]
}

#[test]
fn colour_pairs_need_twenty_percent_contrast() {
    let c = code("x");
    let mut s = Style::default();
    s.dark = grey(100);
    s.light = grey(151); // gap 51: allowed
    assert!(Renderer::cpu().render(&c, &s).is_ok());
    s.light = grey(150); // gap 50: refused
    assert!(matches!(
        Renderer::cpu().render(&c, &s),
        Err(Error::InvalidOption(_))
    ));
}

#[test]
fn faint_colours_are_refused_by_every_output() {
    let c = code("x");
    let mut s = Style::default();
    s.dark = [0x7a, 0x7a, 0x7a, 255];
    s.light = [0x86, 0x86, 0x86, 255];
    assert!(matches!(
        Renderer::cpu().render(&c, &s),
        Err(Error::InvalidOption(_))
    ));
    assert!(matches!(
        animateqr::svg(&c, &s),
        Err(Error::InvalidOption(_))
    ));
    assert!(matches!(
        Renderer::cpu().gif_writer(
            &c,
            &s,
            &animateqr::ArtOptions::default(),
            Vec::new(),
            &animateqr::GifOptions::default()
        ),
        Err(Error::InvalidOption(_))
    ));
}
