use animateqr::{Code, EcLevel, EncodeOptions, Error, ModuleRole};

fn opts(ec: EcLevel, version: Option<u8>) -> EncodeOptions {
    let mut o = EncodeOptions::default();
    o.ec_level = ec;
    o.version = version;
    o
}

// Non-function modules per version, from ISO/IEC 18004 (data + EC + remainder bits).
fn raw_data_modules(v: usize) -> usize {
    let mut r = (16 * v + 128) * v + 64;
    if v >= 2 {
        let n = v / 7 + 2;
        r -= (25 * n - 10) * n - 55;
        if v >= 7 {
            r -= 36;
        }
    }
    r
}

#[test]
fn size_matches_version() {
    for v in 1..=40u8 {
        let c = Code::encode("a", &opts(EcLevel::L, Some(v))).unwrap();
        assert_eq!(c.version(), v);
        assert_eq!(c.size(), 17 + 4 * v as usize);
    }
}

#[test]
fn data_module_count_matches_standard() {
    for v in 1..=40u8 {
        let c = Code::encode("a", &opts(EcLevel::L, Some(v))).unwrap();
        let n = (0..c.size())
            .flat_map(|y| (0..c.size()).map(move |x| (x, y)))
            .filter(|&(x, y)| c.role(x, y) == ModuleRole::Data)
            .count();
        assert_eq!(n, raw_data_modules(v as usize), "version {v}");
    }
}

#[test]
fn separators_are_function_and_light() {
    let c = Code::encode("a", &opts(EcLevel::M, Some(5))).unwrap();
    let s = c.size();
    for i in 0..8 {
        for (x, y) in [
            (7, i),
            (i, 7),
            (s - 8, i),
            (s - 1 - i, 7),
            (7, s - 1 - i),
            (i, s - 8),
        ] {
            assert_eq!(c.role(x, y), ModuleRole::Function, "({x},{y})");
            assert!(!c.is_dark(x, y), "({x},{y})");
        }
    }
}

#[test]
fn auto_version_comes_from_generated_code() {
    let text = format!("https://example.com/{}", "abcdefghij".repeat(8));
    let c = Code::encode(&text, &EncodeOptions::default()).unwrap();
    assert!(c.version() > 1);
    // alignment pattern centre
    assert_eq!(c.role(c.size() - 7, c.size() - 7), ModuleRole::Function);
}

#[test]
fn rejects_bad_input() {
    for v in [0, 41] {
        assert!(matches!(
            Code::encode("a", &opts(EcLevel::M, Some(v))),
            Err(Error::InvalidOption(_))
        ));
    }
    assert!(matches!(
        Code::encode("", &EncodeOptions::default()),
        Err(Error::InvalidOption(_))
    ));
    assert_eq!(
        Code::encode(&"9".repeat(8000), &EncodeOptions::default()).unwrap_err(),
        Error::DataTooLong
    );
    assert_eq!(
        Code::encode(&"a".repeat(100), &opts(EcLevel::H, Some(1))).unwrap_err(),
        Error::DataTooLong
    );
}

#[test]
fn reports_mask_and_text() {
    let c = Code::encode("café 🎉 https://x.io/?a=1&b=2", &EncodeOptions::default()).unwrap();
    assert!(c.mask() <= 7);
    assert_eq!(c.text(), "café 🎉 https://x.io/?a=1&b=2");
}
