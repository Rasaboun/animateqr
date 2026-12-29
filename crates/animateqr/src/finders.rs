//! Lets rqrr read finder patterns with round corners: it locates a code by the
//! corners of their rings, so [`squared`] gives it a copy where they are square.

/// A dark ring's box: left, top, right and bottom, the last two past the end.
type Ring = [usize; 4];

/// Most finder patterns and codes looked at, so an image full of them stays
/// cheap to check.
const MOST_RINGS: usize = 64;
const MOST_CODES: usize = 8;

/// Copies of `grey`, `w` pixels wide, each with the finder patterns of one
/// upright code drawn with square corners. Every brightness in `thresholds` is
/// tried to tell dark from light.
pub(crate) fn squared(grey: &[u8], w: usize, thresholds: [u8; 2]) -> Vec<Vec<u8>> {
    let mut copies = Vec::new();
    for t in thresholds {
        for code in codes(&rings(grey, w, t)) {
            let mut copy = grey.to_vec();
            let mut split: Vec<u8> = grey.iter().map(|&v| if v < t { 0 } else { 255 }).collect();
            for [left, top, right, bottom] in code {
                // the ring is a module wide, a seventh of the pattern
                let module = ((right - left + 3) / 7).max(1);
                let ink = grey[(top + bottom) / 2 * w + left + module / 2];
                for y in top..bottom {
                    for x in left..right {
                        let edge = (x - left).min(right - 1 - x);
                        if edge.min((y - top).min(bottom - 1 - y)) < module {
                            copy[y * w + x] = ink;
                            split[y * w + x] = 0;
                        }
                    }
                }
            }
            copies.extend([copy, split]);
        }
    }
    copies
}

/// The rings that can be one upright code's: three of a size, one at the top
/// left, one level with it and one as far below it. A picture in an art code
/// can hold finder patterns of its own, which must stay as they are: squaring
/// them would draw over the code's data.
fn codes(rings: &[Ring]) -> Vec<[Ring; 3]> {
    let mut codes = Vec::new();
    for &a in rings {
        let size = a[2] - a[0];
        let near = |v: usize, to: usize| v.abs_diff(to) * 7 <= size;
        let same_size = |r: &&Ring| near(r[2] - r[0], size);
        for &b in rings.iter().filter(same_size) {
            if b[0] < a[2] || !near(b[1], a[1]) {
                continue;
            }
            let below = |c: &&Ring| near(c[0], a[0]) && near(c[1], a[1] + b[0] - a[0]);
            for &c in rings.iter().filter(same_size).filter(below) {
                codes.push([a, b, c]);
                if codes.len() == MOST_CODES {
                    return codes;
                }
            }
        }
    }
    codes
}

/// The finder patterns found by the rhythm of their middle row and column: dark,
/// light, dark, light and dark runs of 1, 1, 3, 1 and 1 modules.
fn rings(grey: &[u8], w: usize, threshold: u8) -> Vec<Ring> {
    let h = grey.len() / w;
    let dark = |x: usize, y: usize| grey[y * w + x] < threshold;
    let mut found: Vec<Ring> = Vec::new();
    for y in 0..h {
        let mut x = 0;
        while x < w {
            let start = x;
            while x < w && dark(x, y) == dark(start, y) {
                x += 1;
            }
            // a dark run that may be a pattern's centre
            let middle = (start + x) / 2;
            let seen = |r: &Ring| (r[0]..r[2]).contains(&middle) && (r[1]..r[3]).contains(&y);
            if !dark(start, y) || found.iter().any(seen) {
                continue;
            }
            let Some((top, bottom)) = across(|y| dark(middle, y), h, y) else {
                continue;
            };
            let centre = (top + bottom) / 2;
            let Some((left, right)) = across(|x| dark(x, centre), w, middle) else {
                continue;
            };
            // as wide as it is high, give or take a module
            let square = (right - left).abs_diff(bottom - top) * 7 <= right - left;
            if square && is_pattern(dark, [left, top, right, bottom]) {
                found.push([left, top, right, bottom]);
                if found.len() == MOST_RINGS {
                    return found;
                }
            }
        }
    }
    found
}

/// Whether every module of the pattern in this box is dark or light as it should
/// be: data can have the rhythm in its middle row and column by chance. The
/// diagonals are left out, as that is where round corners differ.
fn is_pattern(dark: impl Fn(usize, usize) -> bool, [left, top, right, bottom]: Ring) -> bool {
    let centre = |from: usize, to: usize, i: usize| from + (2 * i + 1) * (to - from) / 14;
    (0..49).map(|i| (i % 7, i / 7)).all(|(x, y)| {
        let from_edge = x.min(6 - x).min(y.min(6 - y));
        x == y
            || x + y == 6
            || dark(centre(left, right, x), centre(top, bottom, y)) == (from_edge != 1)
    })
}

/// The start and end of the finder pattern whose centre is at `at`, along a line
/// of `len` pixels, when its five runs have the widths of one. Each may be off
/// by half of what it should be, as in ZXing.
fn across(dark: impl Fn(usize) -> bool, len: usize, at: usize) -> Option<(usize, usize)> {
    // the ends of the centre, the light runs and the ring, walking outwards
    let (mut down, mut up) = ([at; 3], [at; 3]);
    let (mut lo, mut hi) = (at, at);
    for (i, shade) in [true, false, true].into_iter().enumerate() {
        while lo > 0 && dark(lo - 1) == shade {
            lo -= 1;
        }
        while hi < len && dark(hi) == shade {
            hi += 1;
        }
        (down[i], up[i]) = (lo, hi);
    }
    let total = hi - lo;
    // `run` should be `modules` sevenths of the total
    let fits =
        |run: usize, modules: usize| (14 * run).abs_diff(2 * modules * total) <= modules * total;
    let sides = [
        down[0] - down[1],
        down[1] - down[2],
        up[1] - up[0],
        up[2] - up[1],
    ];
    (total >= 7 && fits(up[0] - down[0], 3) && sides.iter().all(|&run| fits(run, 1)))
        .then_some((lo, hi))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 7-module pattern, `px` pixels per module, 2 modules from the edges.
    fn pattern(px: usize, square_corners: bool) -> (Vec<u8>, usize) {
        let w = 11 * px;
        let at = |v: usize| (v / px).wrapping_sub(2);
        let grey = (0..w * w).map(|i| {
            let (x, y) = (at(i % w), at(i / w));
            if x > 6 || y > 6 {
                return 250;
            }
            let ring = x.min(6 - x).min(y.min(6 - y));
            let corner = (x == 0 || x == 6) && (y == 0 || y == 6);
            if ring == 1 || (corner && !square_corners) {
                250
            } else {
                20
            }
        });
        (grey.collect(), w)
    }

    #[test]
    fn finds_a_pattern_once_with_or_without_its_corners() {
        for px in [1, 2, 3, 8] {
            for square in [true, false] {
                let (grey, w) = pattern(px, square);
                let want = [2 * px, 2 * px, 9 * px, 9 * px];
                assert_eq!(rings(&grey, w, 128), [want], "{px} px, square {square}");
            }
        }
    }

    /// The pattern of `pattern` at each of these places, in modules, on a light
    /// square of 40 modules.
    fn placed(px: usize, square_corners: bool, places: &[(usize, usize)]) -> (Vec<u8>, usize) {
        let (one, side) = pattern(px, square_corners);
        let w = 40 * px;
        let mut grey = vec![250; w * w];
        for &(x, y) in places {
            for row in 0..side {
                let at = (y * px + row) * w + x * px;
                grey[at..at + side].copy_from_slice(&one[row * side..(row + 1) * side]);
            }
        }
        (grey, w)
    }

    // Three patterns in the corners of a code are squared exactly. A fourth
    // elsewhere is left alone, and without a corner there is no copy at all.
    #[test]
    fn squares_only_the_three_patterns_of_a_code() {
        let corners = [(0, 0), (20, 0), (0, 20)];
        let (round, w) = placed(4, false, &corners);
        let copies = squared(&round, w, [128, 0]);
        assert_eq!(copies.len(), 2);
        assert_eq!(copies[0], placed(4, true, &corners).0);
        assert!((copies[1].iter().zip(&copies[0])).all(|(s, g)| (*s == 0) == (*g == 20)));

        let (four, _) = placed(4, false, &[(0, 0), (20, 0), (0, 20), (26, 12)]);
        let copies = squared(&four, w, [128, 0]);
        assert_eq!(copies.len(), 2);
        let changed = (0..w * w).filter(|&i| copies[0][i] != four[i]).count();
        assert_eq!(
            changed,
            3 * 4 * 4 * 4,
            "4 corner modules in each of 3 patterns"
        );

        for places in [&corners[..2], &[(0, 0), (20, 0), (0, 28)]] {
            assert!(squared(&placed(4, false, places).0, w, [128, 0]).is_empty());
        }
    }

    // A cross with a pattern's middle row and column, as data can have by chance.
    #[test]
    fn ignores_a_cross_with_the_right_rhythm() {
        let (mut grey, w) = pattern(4, true);
        assert_eq!(rings(&grey, w, 128).len(), 1);
        for (i, v) in grey.iter_mut().enumerate() {
            let (x, y) = (i % w / 4, i / w / 4);
            if x != 5 && y != 5 {
                *v = 250;
            }
        }
        assert!(rings(&grey, w, 128).is_empty());
    }

    #[test]
    fn ignores_other_rhythms_and_empty_images() {
        let stripes: Vec<u8> = (0..40 * 40)
            .map(|i| if i % 40 % 4 < 2 { 0 } else { 255 })
            .collect();
        assert!(rings(&stripes, 40, 128).is_empty());
        for v in [0, 255] {
            assert!(rings(&[v; 100], 10, 128).is_empty());
        }
    }
}
