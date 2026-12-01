#![cfg(target_arch = "wasm32")]
use animateqr_wasm::*;
use sha2::{Digest, Sha256};
use wasm_bindgen_test::*;
fn opts(json: &str) -> wasm_bindgen::JsValue {
    js_sys::JSON::parse(json).unwrap()
}
#[wasm_bindgen_test]
async fn generate_png_scans() {
    let png = generate("hello".into(), opts("{}"), "png".into(), None)
        .await
        .unwrap();
    let r = check(png.into(), "hello".into()).await.unwrap();
    assert_eq!(js_sys::Reflect::get(&r, &"passed".into()).unwrap(), true);
}
#[wasm_bindgen_test]
async fn same_bytes_as_native() {
    let png = generate("hello".into(), opts("{}"), "png".into(), None)
        .await
        .unwrap();
    let hex = format!("{:x}", Sha256::digest(png.to_vec()));
    assert_eq!(
        hex,
        include_str!("../../animateqr/tests/golden/basic_png.sha256").trim()
    );
}
#[wasm_bindgen_test]
async fn gif_builder_round_trip() {
    let b = GifBuilder::create("hello".into(), opts("{}"))
        .await
        .unwrap();
    let frame = js_sys::Uint8Array::from(&vec![128u8; 64 * 64 * 4][..]);
    b.push_frame(frame.clone().into(), 64, 64, 100)
        .await
        .unwrap();
    b.push_frame(frame.into(), 64, 64, 100).await.unwrap();
    assert!(b.finish().await.unwrap().length() > 0);
}
#[wasm_bindgen_test]
async fn bad_options_reject() {
    let e = generate(
        "hello".into(),
        opts(r#"{"modulePx":2}"#),
        "png".into(),
        None,
    )
    .await
    .unwrap_err();
    assert!(e.as_string().unwrap().contains("module_px"));
}
