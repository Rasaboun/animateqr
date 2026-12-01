use assert_cmd::Command;
fn cli() -> Command {
    Command::cargo_bin("animateqr").unwrap()
}
#[test]
fn basic_png_then_check() {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("q.png");
    cli()
        .args(["basic", "hello", "-o"])
        .arg(&out)
        .assert()
        .success();
    cli().arg("check").arg(&out).arg("hello").assert().success();
    cli().arg("check").arg(&out).arg("wrong").assert().code(2);
}
#[test]
fn art_svg_and_jpeg() {
    let d = tempfile::tempdir().unwrap();
    let pic = d.path().join("p.png");
    image::RgbaImage::from_fn(64, 48, |x, y| {
        image::Rgba([x as u8 * 4, y as u8 * 5, 100, 255])
    })
    .save(&pic)
    .unwrap();
    for ext in ["svg", "jpg"] {
        cli()
            .args(["art", "hello", "--picture"])
            .arg(&pic)
            .arg("-o")
            .arg(d.path().join(format!("a.{ext}")))
            .assert()
            .success();
    }
}
/// A 32x32 GIF with a black frame then a white frame.
fn two_frame_gif(dir: &std::path::Path) -> std::path::PathBuf {
    let input = dir.join("in.gif");
    let mut e = gif::Encoder::new(
        std::fs::File::create(&input).unwrap(),
        32,
        32,
        &[0, 0, 0, 255, 255, 255],
    )
    .unwrap();
    for i in 0..2u8 {
        e.write_frame(&gif::Frame::from_indexed_pixels(
            32,
            32,
            vec![i; 1024],
            None,
        ))
        .unwrap();
    }
    input
}
#[test]
fn video_gif() {
    let d = tempfile::tempdir().unwrap();
    let input = two_frame_gif(d.path());
    cli()
        .args(["video", "hello", "--gif"])
        .arg(&input)
        .arg("-o")
        .arg(d.path().join("o.gif"))
        .assert()
        .success();
}
#[test]
fn errors_exit_1() {
    let d = tempfile::tempdir().unwrap();
    cli()
        .args(["basic", "hello", "-o"])
        .arg(d.path().join("q.bmp"))
        .assert()
        .code(1);
    cli()
        .args(["basic", "hello", "--module-px", "2", "-o"])
        .arg(d.path().join("q.png"))
        .assert()
        .code(1);
}
#[test]
fn options_reach_the_core() {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("q.png");
    cli()
        .args([
            "basic",
            "hello",
            "--ec",
            "H",
            "--qr-version",
            "5",
            "--module-px",
            "4",
        ])
        .args([
            "--quiet-zone",
            "5",
            "--dark",
            "203040",
            "--light",
            "ffffffff",
            "-o",
        ])
        .arg(&out)
        .assert()
        .success();
    // Version 5 is 37 modules; plus 2 x 5 quiet modules, 4 px each.
    assert_eq!(image::image_dimensions(&out).unwrap(), (188, 188));
    let pic = d.path().join("p.png");
    image::RgbaImage::from_fn(40, 40, |x, y| {
        image::Rgba([x as u8 * 6, y as u8 * 6, 50, 255])
    })
    .save(&pic)
    .unwrap();
    cli()
        .args(["art", "hello", "--picture"])
        .arg(&pic)
        .args([
            "--fit",
            "cover",
            "--contrast",
            "1.2",
            "--brightness",
            "1.1",
            "--mono",
        ])
        .args(["--dot-ratio", "0.6", "-o"])
        .arg(d.path().join("a.png"))
        .assert()
        .success();
}
#[test]
fn usage_errors_exit_1() {
    cli().arg("basic").assert().code(1);
    cli()
        .args(["basic", "hello", "--dark", "zz0000", "-o", "q.png"])
        .assert()
        .code(1);
    cli()
        .args(["basic", "hello", "--ec", "X", "-o", "q.png"])
        .assert()
        .code(1);
    cli().arg("--help").assert().success();
}
#[test]
fn failed_checks_exit_2_and_name_what_failed() {
    let d = tempfile::tempdir().unwrap();
    let stderr = |a: assert_cmd::assert::Assert| {
        String::from_utf8_lossy(&a.code(2).get_output().stderr).into_owned()
    };
    // a code that reads, but as other text
    let png = d.path().join("q.png");
    cli()
        .args(["basic", "hello", "-o"])
        .arg(&png)
        .assert()
        .success();
    let err = stderr(cli().arg("check").arg(&png).arg("goodbye").assert());
    assert!(err.contains(r#"image reads as "hello""#), "{err}");
    // every frame of an animation is checked and named
    let gif = d.path().join("v.gif");
    cli()
        .args(["video", "hello", "--gif"])
        .arg(two_frame_gif(d.path()))
        .arg("-o")
        .arg(&gif)
        .assert()
        .success();
    let err = stderr(cli().arg("check").arg(&gif).arg("goodbye").assert());
    assert!(err.contains(r#"frame 1 reads as "hello""#), "{err}");
    assert!(err.contains(r#"frame 2 reads as "hello""#), "{err}");
    // the same code repainted #7a7a7a on #868686 is too faint to count
    let sharp = image::open(&png).unwrap().to_luma8();
    let faint = image::GrayImage::from_fn(sharp.width(), sharp.height(), |x, y| {
        image::Luma([if sharp.get_pixel(x, y)[0] < 128 {
            0x7a
        } else {
            0x86
        }])
    });
    let faint_png = d.path().join("faint.png");
    faint.save(&faint_png).unwrap();
    let err = stderr(cli().arg("check").arg(&faint_png).arg("hello").assert());
    assert!(err.contains("colours are too close in brightness"), "{err}");
    // a code that fails its own check is still written, then exits 2:
    // tiny dots over noise survive PNG but not JPEG at quality 1
    let mut seed = 7u32;
    let noise = image::GrayImage::from_fn(256, 256, |_, _| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        image::Luma([if seed >> 31 == 1 { 255 } else { 0 }])
    });
    let noise_png = d.path().join("noise.png");
    noise.save(&noise_png).unwrap();
    let lossy = d.path().join("lossy.jpg");
    let art = |out: &std::path::Path| {
        let mut c = cli();
        c.args(["art", "https://example.com/a/fairly/long/path?with=query"])
            .arg("--picture")
            .arg(&noise_png)
            .args([
                "--dot-ratio",
                "0.2",
                "--jpeg-quality",
                "1",
                "--ec",
                "L",
                "-o",
            ])
            .arg(out);
        c
    };
    let err = stderr(art(&lossy).assert());
    assert!(err.contains("image has no readable code"), "{err}");
    assert!(lossy.exists());
    art(&lossy).arg("--no-check").assert().success();
    // and drawing in those colours is refused before any file is written
    let refused = d.path().join("f.png");
    cli()
        .args([
            "basic", "hello", "--dark", "7a7a7a", "--light", "868686", "-o",
        ])
        .arg(&refused)
        .assert()
        .code(1);
    assert!(!refused.exists());
}
#[test]
fn frameless_gif_is_an_error() {
    let d = tempfile::tempdir().unwrap();
    let empty = d.path().join("empty.gif");
    drop(
        gif::Encoder::new(
            std::fs::File::create(&empty).unwrap(),
            8,
            8,
            &[0, 0, 0, 255, 255, 255],
        )
        .unwrap(),
    );
    cli().arg("check").arg(&empty).arg("hello").assert().code(1);
}
#[test]
fn codes_over_4096_px_are_checked() {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("big.png");
    // Version 40 is 177 modules; with the 4-module margins at 23 px that is 4255 px.
    cli()
        .args([
            "basic",
            "hello",
            "--qr-version",
            "40",
            "--module-px",
            "23",
            "-o",
        ])
        .arg(&out)
        .assert()
        .success();
    cli().arg("check").arg(&out).arg("hello").assert().success();
}
