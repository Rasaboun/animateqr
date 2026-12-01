//! Encoding promises checked against ISO/IEC 18004:2015 and two independent
//! decoders: how much text fits in each version and level, which version is
//! picked, and that the level, version and mask really end up in the symbol.
use animateqr::{Code, EcLevel, EncodeOptions, Error, Renderer, Style};

const LEVELS: [EcLevel; 4] = [EcLevel::L, EcLevel::M, EcLevel::Q, EcLevel::H];

// ISO/IEC 18004:2015 Table 7, column "Number of data codewords", per version
// 1..=40 and level L, M, Q, H. Copied from thonky.com's error-correction
// table and checked cell by cell against rxing's own table in
// `data_codewords` below.
const DATA_CODEWORDS: [[usize; 4]; 40] = [
    [19, 16, 13, 9],
    [34, 28, 22, 16],
    [55, 44, 34, 26],
    [80, 64, 48, 36],
    [108, 86, 62, 46],
    [136, 108, 76, 60],
    [156, 124, 88, 66],
    [194, 154, 110, 86],
    [232, 182, 132, 100],
    [274, 216, 154, 122],
    [324, 254, 180, 140],
    [370, 290, 206, 158],
    [428, 334, 244, 180],
    [461, 365, 261, 197],
    [523, 415, 295, 223],
    [589, 453, 325, 253],
    [647, 507, 367, 283],
    [721, 563, 397, 313],
    [795, 627, 445, 341],
    [861, 669, 485, 385],
    [932, 714, 512, 406],
    [1006, 782, 568, 442],
    [1094, 860, 614, 464],
    [1174, 914, 664, 514],
    [1276, 1000, 718, 538],
    [1370, 1062, 754, 596],
    [1468, 1128, 808, 628],
    [1531, 1193, 871, 661],
    [1631, 1267, 911, 701],
    [1735, 1373, 985, 745],
    [1843, 1455, 1033, 793],
    [1955, 1541, 1115, 845],
    [2071, 1631, 1171, 901],
    [2191, 1725, 1231, 961],
    [2306, 1812, 1286, 986],
    [2434, 1914, 1354, 1054],
    [2566, 1992, 1426, 1096],
    [2702, 2102, 1502, 1142],
    [2812, 2216, 1582, 1222],
    [2956, 2334, 1666, 1276],
];

// ISO/IEC 18004:2015 Table 7, character capacities (numeric, alphanumeric,
// byte) for versions 1, 10, 27 and 40, levels L M Q H, from thonky.com's
// capacity table. The `capacity` arithmetic below, applied to the
// data-codeword table above, must reproduce all 48 cells.
const TABLE7_SAMPLES: [(u8, [[usize; 3]; 4]); 4] = [
    (1, [[41, 25, 17], [34, 20, 14], [27, 16, 11], [17, 10, 7]]),
    (
        10,
        [
            [652, 395, 271],
            [513, 311, 213],
            [364, 221, 151],
            [288, 174, 119],
        ],
    ),
    (
        27,
        [
            [3517, 2132, 1465],
            [2701, 1637, 1125],
            [1933, 1172, 805],
            [1501, 910, 625],
        ],
    ),
    (
        40,
        [
            [7089, 4296, 2953],
            [5596, 3391, 2331],
            [3993, 2420, 1663],
            [3057, 1852, 1273],
        ],
    ),
];

#[derive(Clone, Copy, Debug)]
enum Mode {
    Numeric,
    Alphanumeric,
    Byte,
}
const MODES: [Mode; 3] = [Mode::Numeric, Mode::Alphanumeric, Mode::Byte];

// The 45 characters of the alphanumeric set (ISO/IEC 18004:2015 Table 5),
// letters first so even short texts are not all digits.
const ALNUM: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 $%*+-./:";

fn opts(ec: EcLevel, version: Option<u8>) -> EncodeOptions {
    let mut o = EncodeOptions::default();
    o.ec_level = ec;
    o.version = version;
    o
}

fn level_index(ec: EcLevel) -> usize {
    LEVELS.iter().position(|&l| l == ec).unwrap()
}

/// Data codewords from the ISO table, asserted equal to rxing's table
/// (total codewords minus error-correction codewords).
fn data_codewords(v: u8, ec: EcLevel) -> usize {
    use rxing::qrcode::common::{ErrorCorrectionLevel as R, Version};
    let r = match ec {
        EcLevel::L => R::L,
        EcLevel::M => R::M,
        EcLevel::Q => R::Q,
        EcLevel::H => R::H,
        other => panic!("no ISO table for {other:?}"),
    };
    let ver = Version::getVersionForNumber(v as u32).unwrap();
    let theirs = ver.getTotalCodewords() - ver.getECBlocksForLevel(r).getTotalECCodewords();
    let ours = DATA_CODEWORDS[v as usize - 1][level_index(ec)];
    assert_eq!(ours, theirs as usize, "ISO table vs rxing at {v}-{ec:?}");
    ours
}

/// Bits a text of `n` characters needs (ISO/IEC 18004:2015 7.4): a 4-bit mode
/// indicator, a character count whose width comes from Table 3, then 10 bits
/// per 3 digits (4 or 7 for a last 1 or 2), 11 bits per 2 alphanumeric
/// characters (6 for a last one) or 8 bits per byte.
fn bits(mode: Mode, v: u8, n: usize) -> usize {
    let band = match v {
        1..=9 => 0,
        10..=26 => 1,
        _ => 2,
    };
    match mode {
        Mode::Numeric => 4 + [10, 12, 14][band] + 10 * (n / 3) + [0, 4, 7][n % 3],
        Mode::Alphanumeric => 4 + [9, 11, 13][band] + 11 * (n / 2) + 6 * (n % 2),
        Mode::Byte => 4 + [8, 16, 16][band] + 8 * n,
    }
}

/// Largest text that fits: the most characters whose bits fit in
/// 8 x data codewords (the terminator may be cut short, 7.4.9).
/// For bytes this is data codewords - 2 (versions 1-9) or - 3 (10-40).
fn capacity(mode: Mode, v: u8, ec: EcLevel) -> usize {
    let room = 8 * data_codewords(v, ec);
    let mut n = 0;
    while bits(mode, v, n + 1) <= room {
        n += 1;
    }
    n
}

/// A text of exactly `n` bytes that the given mode, and no cheaper one, can carry.
fn text(mode: Mode, n: usize) -> String {
    let pool = match mode {
        Mode::Numeric => "0123456789",
        Mode::Alphanumeric => ALNUM,
        // lowercase letters are outside the alphanumeric set: byte mode
        Mode::Byte => "hello, world! the quick brown fox jumps over 13 lazy dogs? ",
    };
    pool.chars().cycle().take(n).collect()
}

/// (text, version, level indicator, mask) as rqrr reads them.
type RqrrRead = (String, usize, u16, u16);

/// Both decoders' view of a rendered code: rqrr's, and (text, level name or
/// indicator) from rxing.
fn decode(code: &Code) -> (Option<RqrrRead>, Option<(String, String)>) {
    let mut style = Style::default();
    style.module_px = 4;
    let img = Renderer::cpu().render(code, &style).unwrap();
    // black on white: the red channel is the grey level
    let grey: Vec<u8> = img.pixels().iter().step_by(4).copied().collect();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| grey[y * w + x]);
    let rqrr = prepared.detect_grids().iter().find_map(|g| {
        g.decode()
            .ok()
            .map(|(m, t)| (t, m.version.0, m.ecc_level, m.mask))
    });
    let rxing = rxing::helpers::detect_in_luma(
        grey,
        img.width(),
        img.height(),
        Some(rxing::BarcodeFormat::QR_CODE),
    )
    .ok()
    .map(|r| {
        let ec = match r
            .getRXingResultMetadata()
            .get(&rxing::RXingResultMetadataType::ERROR_CORRECTION_LEVEL)
        {
            Some(rxing::RXingResultMetadataValue::ErrorCorrectionLevel(s)) => s.clone(),
            other => panic!("rxing gave no error-correction level: {other:?}"),
        };
        (r.getText().to_string(), ec)
    });
    (rqrr, rxing)
}

// The two-bit level indicator of the format information
// (ISO/IEC 18004:2015 Table 12): L = 01, M = 00, Q = 11, H = 10.
fn level_bits(ec: EcLevel) -> u16 {
    match ec {
        EcLevel::L => 1,
        EcLevel::M => 0,
        EcLevel::Q => 3,
        EcLevel::H => 2,
        other => panic!("no ISO indicator for {other:?}"),
    }
}

// The capacity arithmetic reproduces the published Table 7 numbers, so the
// tests below can use it for every version.
fn check_capacity_formula_against_table7() {
    for (v, rows) in TABLE7_SAMPLES {
        for (ec, row) in LEVELS.iter().zip(rows) {
            for (mode, want) in MODES.iter().zip(row) {
                assert_eq!(capacity(*mode, v, *ec), want, "Table 7 {v}-{ec:?} {mode:?}");
            }
        }
    }
}

// For every version 1-40 and level, a byte text exactly as long as the
// standard allows encodes in that version, and one byte more is refused.
#[test]
fn byte_capacity_matches_the_standard_for_every_version_and_level() {
    check_capacity_formula_against_table7();
    for v in 1..=40u8 {
        for ec in LEVELS {
            let cap = capacity(Mode::Byte, v, ec);
            let c = Code::encode(&text(Mode::Byte, cap), &opts(ec, Some(v)))
                .unwrap_or_else(|e| panic!("{cap} bytes must fit {v}-{ec:?}: {e}"));
            assert_eq!((c.version(), c.ec_level()), (v, ec));
            assert_eq!(
                Code::encode(&text(Mode::Byte, cap + 1), &opts(ec, Some(v))).unwrap_err(),
                Error::DataTooLong,
                "{} bytes must not fit {v}-{ec:?}",
                cap + 1
            );
        }
    }
}

// Digits-only and alphanumeric texts get the standard's larger capacities
// (they are packed 3 digits in 10 bits, 2 characters in 11 bits), in every
// version and level.
#[test]
fn numeric_and_alphanumeric_capacities_match_the_standard() {
    check_capacity_formula_against_table7();
    for v in 1..=40u8 {
        for ec in LEVELS {
            for mode in [Mode::Numeric, Mode::Alphanumeric] {
                let cap = capacity(mode, v, ec);
                let c = Code::encode(&text(mode, cap), &opts(ec, Some(v)))
                    .unwrap_or_else(|e| panic!("{cap} {mode:?} chars must fit {v}-{ec:?}: {e}"));
                assert_eq!(c.version(), v);
                assert_eq!(
                    Code::encode(&text(mode, cap + 1), &opts(ec, Some(v))).unwrap_err(),
                    Error::DataTooLong,
                    "{} {mode:?} chars must not fit {v}-{ec:?}",
                    cap + 1
                );
            }
        }
    }
}

// Without a forced version, the code uses the smallest version the text fits
// in: a text that fills version v exactly, or overflows version v-1 by one
// character, both come out as version v. Too long for version 40 is refused.
#[test]
fn automatic_version_is_the_smallest_that_fits() {
    for ec in LEVELS {
        for mode in MODES {
            for v in 1..=40u8 {
                let mut lengths = vec![capacity(mode, v, ec)];
                if v > 1 {
                    lengths.push(capacity(mode, v - 1, ec) + 1);
                }
                for n in lengths {
                    let c = Code::encode(&text(mode, n), &opts(ec, None)).unwrap();
                    assert_eq!(c.version(), v, "{n} {mode:?} chars at {ec:?}");
                    assert_eq!(c.size(), 17 + 4 * v as usize);
                }
            }
            let too_long = capacity(mode, 40, ec) + 1;
            assert_eq!(
                Code::encode(&text(mode, too_long), &opts(ec, None)).unwrap_err(),
                Error::DataTooLong
            );
        }
    }
}

// A code filled to capacity reads back as the exact text with both decoders,
// and the symbol itself carries the requested level, the requested version
// and the mask the library reports.
#[test]
fn level_version_and_mask_reach_the_symbol() {
    let mut cases: Vec<(Mode, u8)> = [1, 2, 7, 10, 14, 27, 40]
        .into_iter()
        .map(|v| (Mode::Byte, v))
        .collect();
    for v in [1, 10, 27, 40] {
        cases.push((Mode::Numeric, v));
        cases.push((Mode::Alphanumeric, v));
    }
    let cases: Vec<(Mode, u8, EcLevel)> = cases
        .into_iter()
        .flat_map(|(mode, v)| LEVELS.map(|ec| (mode, v, ec)))
        .collect();
    // independent cases, so spread them over threads (each one decodes a
    // full image twice, up to version 40)
    std::thread::scope(|scope| {
        for chunk in cases.chunks(cases.len().div_ceil(8)) {
            scope.spawn(move || {
                chunk.iter().for_each(|&(mode, v, ec)| {
                    let t = text(mode, capacity(mode, v, ec));
                    let code = Code::encode(&t, &opts(ec, Some(v))).unwrap();
                    let (rqrr, rxing) = decode(&code);
                    let what = format!("{mode:?} {v}-{ec:?}");
                    let (text_a, version, ecc, mask) =
                        rqrr.unwrap_or_else(|| panic!("rqrr: {what}"));
                    let (text_b, ec_b) = rxing.unwrap_or_else(|| panic!("rxing: {what}"));
                    assert_eq!(text_a, t, "rqrr text {what}");
                    assert_eq!(text_b, t, "rxing text {what}");
                    assert_eq!(version, v as usize, "rqrr version {what}");
                    assert_eq!(ecc, level_bits(ec), "rqrr level {what}");
                    // rxing names the level ("L") or, from its fallback reader, gives
                    // the indicator in decimal; its own parser accepts both
                    let ec_b: rxing::qrcode::common::ErrorCorrectionLevel = ec_b.parse().unwrap();
                    assert_eq!(
                        ec_b.get_value() as u16,
                        level_bits(ec),
                        "rxing level {what}"
                    );
                    assert_eq!(mask, code.mask() as u16, "mask {what}");
                })
            });
        }
    });
    // automatic version: the symbol's version is the one the code reports
    for t in ["hi", &"automatic version ".repeat(20)] {
        let code = Code::encode(t, &EncodeOptions::default()).unwrap();
        let (rqrr, _) = decode(&code);
        assert_eq!(rqrr.unwrap().1, code.version() as usize, "{t}");
    }
}

// Exactly the 45 characters of the standard's alphanumeric set get the
// compact mode: a text of all 45 fits where only the compact mode fits, and
// swapping in any one character outside the set (such as '?', '=', ',' or a
// lowercase letter) makes it too long.
#[test]
fn the_alphanumeric_set_is_exactly_the_standard_one() {
    // 2-L holds 47 alphanumeric characters but only 32 bytes (Table 7)
    let (v, ec) = (2, EcLevel::L);
    assert_eq!(capacity(Mode::Alphanumeric, v, ec), 47);
    assert_eq!(capacity(Mode::Byte, v, ec), 32);
    let all = format!("{ALNUM}AB");
    assert_eq!(all.len(), 47);
    let code = Code::encode(&all, &opts(ec, Some(v))).unwrap();
    let (rqrr, rxing) = decode(&code);
    assert_eq!(rqrr.unwrap().0, all);
    assert_eq!(rxing.unwrap().0, all);
    for outsider in "?=,;#@!&'\"()<>[]\\^_`{|}~az\t".chars() {
        for at in [0, 23, 46] {
            let mut t: Vec<char> = all.chars().collect();
            t[at] = outsider;
            let t: String = t.into_iter().collect();
            assert_eq!(
                Code::encode(&t, &opts(ec, Some(v))).unwrap_err(),
                Error::DataTooLong,
                "{outsider:?} must not count as alphanumeric"
            );
        }
    }
}
