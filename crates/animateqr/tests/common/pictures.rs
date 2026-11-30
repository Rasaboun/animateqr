//! Deterministic test pictures (generated, so the repo holds no image files).
use animateqr::{Limits, Picture};

const W: u32 = 400;
const H: u32 = 300;

fn make(mut f: impl FnMut(u32, u32, &mut u32) -> [u8; 4]) -> Picture {
    let mut seed = 0x1234_5678u32;
    let mut px = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        for x in 0..W {
            px.extend_from_slice(&f(x, y, &mut seed));
        }
    }
    Picture::from_rgba(W, H, px, &Limits::default()).unwrap()
}

/// Next pseudo-random byte (LCG).
fn rnd(seed: &mut u32) -> u8 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*seed >> 24) as u8
}

fn noise(seed: &mut u32, base: i32, spread: i32) -> u8 {
    (base + rnd(seed) as i32 * spread / 255 - spread / 2).clamp(0, 255) as u8
}

pub fn fixture_pictures() -> Vec<(&'static str, Picture)> {
    vec![
        (
            "dark_photo",
            make(|x, y, s| {
                let b = 15 + ((x + y) * 70 / (W + H)) as i32;
                [
                    noise(s, b + 10, 24),
                    noise(s, b, 24),
                    noise(s, b + 25, 24),
                    255,
                ]
            }),
        ),
        (
            "light_photo",
            make(|x, y, s| {
                let b = 190 + (x * 50 / W) as i32 - (y * 20 / H) as i32;
                [
                    noise(s, b, 30),
                    noise(s, b - 15, 30),
                    noise(s, b - 40, 30),
                    255,
                ]
            }),
        ),
        ("detailed", make(|_, _, s| [rnd(s), rnd(s), rnd(s), 255])),
        (
            "flat_logo",
            make(|x, y, _| {
                let (dx, dy) = (x as i32 - 200, y as i32 - 150);
                if dx * dx + dy * dy < 80 * 80 {
                    [220, 40, 40, 255]
                } else if x < 120 && y > 60 && y < 240 {
                    [20, 20, 70, 255]
                } else if y > 200 && (x as i32 - 320).abs() < (y as i32 - 200) {
                    [250, 210, 30, 255]
                } else {
                    [200, 220, 255, 255]
                }
            }),
        ),
        (
            "transparent",
            make(|x, y, _| {
                if x < W / 2 {
                    [0, 0, 0, 0]
                } else {
                    [
                        30,
                        60,
                        (y * 255 / H) as u8,
                        ((x - W / 2) * 255 / (W / 2)) as u8,
                    ]
                }
            }),
        ),
    ]
}
