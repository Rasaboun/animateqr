#!/usr/bin/env bash
# Builds the Swift package in bindings/apple: release static libraries for
# iOS (device and simulator) and macOS, the Swift bindings UniFFI generates
# from them, and animateqrFFI.xcframework. With --zip, also writes
# dist/Animateqr-swift.zip for the GitHub release.
# Needs Xcode and: rustup target add aarch64-apple-ios aarch64-apple-ios-sim
#   x86_64-apple-ios aarch64-apple-darwin x86_64-apple-darwin
set -euo pipefail
cd "$(dirname "$0")/../../.."
zip=false
[[ "${1:-}" == "--zip" ]] && zip=true

for target in aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios \
  aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build -p animateqr-ffi --release --target "$target"
done
# The generator reads UniFFI's metadata from a host build of the library.
cargo build -p animateqr-ffi --release
cargo build -p animateqr-ffi --release --features bindgen --bin uniffi-bindgen

pkg=bindings/apple
work=target/apple-xcframework
rm -rf "$work" "$pkg/animateqrFFI.xcframework" "$pkg/Sources/Animateqr"
mkdir -p "$work/gen" "$work/headers" "$work/ios-simulator" "$work/macos" "$pkg/Sources/Animateqr"
target/release/uniffi-bindgen generate --library target/release/libanimateqr_ffi.dylib \
  --language swift --out-dir "$work/gen"
cp "$work/gen/Animateqr.swift" "$pkg/Sources/Animateqr/"
cp "$work/gen/animateqrFFI.h" "$work/headers/"
cp "$work/gen/animateqrFFI.modulemap" "$work/headers/module.modulemap"

lib=libanimateqr_ffi.a
lipo -create target/aarch64-apple-ios-sim/release/$lib target/x86_64-apple-ios/release/$lib \
  -output "$work/ios-simulator/$lib"
lipo -create target/aarch64-apple-darwin/release/$lib target/x86_64-apple-darwin/release/$lib \
  -output "$work/macos/$lib"
xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/$lib -headers "$work/headers" \
  -library "$work/ios-simulator/$lib" -headers "$work/headers" \
  -library "$work/macos/$lib" -headers "$work/headers" \
  -output "$pkg/animateqrFFI.xcframework"

if $zip; then
  stage="$work/Animateqr"
  mkdir -p "$stage" dist
  cp -R "$pkg/Package.swift" "$pkg/Sources" "$pkg/animateqrFFI.xcframework" \
    bindings/THIRD-PARTY-NOTICES "$stage/"
  rm -f dist/Animateqr-swift.zip
  (cd "$work" && zip -qry ../../dist/Animateqr-swift.zip Animateqr)
  echo "wrote dist/Animateqr-swift.zip"
fi
