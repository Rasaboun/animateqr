#!/usr/bin/env bash
# Builds dist/Animateqr.xcframework (device + simulator static libraries and
# animateqr.h). Needs Xcode and: rustup target add aarch64-apple-ios
# aarch64-apple-ios-sim x86_64-apple-ios
set -euo pipefail
cd "$(dirname "$0")/../../.."

for target in aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios; do
  cargo build -p animateqr-ffi --release --target "$target"
done

work=target/ios-xcframework
rm -rf "$work" dist/Animateqr.xcframework
mkdir -p "$work/device" "$work/simulator" "$work/include" dist
cp target/aarch64-apple-ios/release/libanimateqr_ffi.a "$work/device/libanimateqr.a"
lipo -create \
  target/aarch64-apple-ios-sim/release/libanimateqr_ffi.a \
  target/x86_64-apple-ios/release/libanimateqr_ffi.a \
  -output "$work/simulator/libanimateqr.a"
cp crates/animateqr-ffi/include/animateqr.h "$work/include/"

xcodebuild -create-xcframework \
  -library "$work/device/libanimateqr.a" -headers "$work/include" \
  -library "$work/simulator/libanimateqr.a" -headers "$work/include" \
  -output dist/Animateqr.xcframework
