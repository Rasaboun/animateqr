#!/usr/bin/env bash
# Builds the Swift package in bindings/apple: release static libraries for
# iOS (device and simulator) and macOS, the Swift bindings UniFFI generates
# from them, and animateqrFFI.xcframework, zipped for SwiftPM's binary target as
# dist/animateqrFFI.xcframework.zip. With --zip, also writes the whole package
# as dist/Animateqr-swift.zip for the GitHub release. With --test-slices, builds
# only what the tests run on an Apple-silicon Mac (macOS arm64 and the arm64
# iOS simulator), which keeps CI's macOS minutes down.
# Needs Xcode and: rustup target add aarch64-apple-ios aarch64-apple-ios-sim
#   x86_64-apple-ios aarch64-apple-darwin x86_64-apple-darwin
set -euo pipefail
cd "$(dirname "$0")/../../.."
zip=false
targets=(aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios aarch64-apple-darwin x86_64-apple-darwin)
case "${1:-}" in
  --zip) zip=true ;;
  --test-slices) targets=(aarch64-apple-ios-sim aarch64-apple-darwin) ;;
esac

for target in "${targets[@]}"; do
  cargo build -p animateqr-ffi --release --target "$target"
done
# The generator reads UniFFI's metadata from a host build of the library.
cargo build -p animateqr-ffi --release
cargo build -p animateqr-ffi --release --features bindgen --bin uniffi-bindgen

pkg=bindings/apple
work=target/apple-xcframework
rm -rf "$work" "$pkg/animateqrFFI.xcframework" "$pkg/Sources/Animateqr/Animateqr.swift"
mkdir -p "$work/gen" "$work/headers" "$work/ios-simulator" "$work/macos" "$pkg/Sources/Animateqr"
target/release/uniffi-bindgen generate --library target/release/libanimateqr_ffi.dylib \
  --language swift --out-dir "$work/gen"
cp "$work/gen/Animateqr.swift" "$pkg/Sources/Animateqr/"
cp "$work/gen/animateqrFFI.h" "$work/headers/"
cp "$work/gen/animateqrFFI.modulemap" "$work/headers/module.modulemap"

lib=libanimateqr_ffi.a
# one fat library per platform, from whichever architectures were built
fat() {
  local out=$1; shift
  local inputs=()
  for t in "$@"; do [[ -f target/$t/release/$lib ]] && [[ " ${targets[*]} " == *" $t "* ]] && inputs+=("target/$t/release/$lib"); done
  lipo -create "${inputs[@]}" -output "$out/$lib"
}
fat "$work/ios-simulator" aarch64-apple-ios-sim x86_64-apple-ios
fat "$work/macos" aarch64-apple-darwin x86_64-apple-darwin
slices=(-library "$work/ios-simulator/$lib" -headers "$work/headers"
  -library "$work/macos/$lib" -headers "$work/headers")
if [[ " ${targets[*]} " == *" aarch64-apple-ios "* ]]; then
  slices+=(-library "target/aarch64-apple-ios/release/$lib" -headers "$work/headers")
fi
xcodebuild -create-xcframework "${slices[@]}" -output "$pkg/animateqrFFI.xcframework"

# every requested architecture must have made it into the framework
for t in "${targets[@]}"; do
  case $t in
    aarch64-apple-ios) dir=ios-arm64 arch=arm64 ;;
    aarch64-apple-ios-sim) dir=ios-*simulator arch=arm64 ;;
    x86_64-apple-ios) dir=ios-*simulator arch=x86_64 ;;
    aarch64-apple-darwin) dir=macos-* arch=arm64 ;;
    x86_64-apple-darwin) dir=macos-* arch=x86_64 ;;
  esac
  # shellcheck disable=SC2086 # $dir is a glob on purpose
  lipo -archs "$pkg"/animateqrFFI.xcframework/$dir/$lib | grep -qw "$arch" ||
    { echo "missing $arch in the $dir slice"; exit 1; }
done

# SwiftPM's binary target wants the xcframework at the zip's root
mkdir -p dist
rm -f dist/animateqrFFI.xcframework.zip
(cd "$pkg" && zip -qry "$OLDPWD/dist/animateqrFFI.xcframework.zip" animateqrFFI.xcframework)

if $zip; then
  stage="$work/Animateqr"
  mkdir -p "$stage" dist
  cp -R "$pkg/Sources" "$pkg/animateqrFFI.xcframework" bindings/THIRD-PARTY-NOTICES "$stage/"
  # the tests are not shipped, so neither is their target
  grep -v 'testTarget' "$pkg/Package.swift" > "$stage/Package.swift"
  rm -f dist/Animateqr-swift.zip
  (cd "$work" && zip -qry ../../dist/Animateqr-swift.zip Animateqr)
  echo "wrote dist/Animateqr-swift.zip"
fi
