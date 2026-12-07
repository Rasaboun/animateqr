#!/usr/bin/env bash
# Unpacks the iOS part of the package from a release's Animateqr-swift.zip
# (crates/animateqr-ffi/scripts/build-apple.sh --zip):
#   ios/vendor/animateqrFFI.xcframework  device and simulator slices only
#   ios/vendor/Animateqr.swift           the UniFFI bindings built with them
# The zip's slices are static libraries; each becomes a static framework with
# a framework module map, which CocoaPods links reliably and Swift imports as
# `animateqrFFI`. Debug symbols are stripped (strip -S): about half the size.
# macOS only (xcodebuild, strip). Usage: scripts/vendor-ios.sh <Animateqr-swift.zip>
set -euo pipefail
zip=$(cd "$(dirname "${1:?usage: $0 <Animateqr-swift.zip>}")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/.."
out=ios/vendor
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

unzip -q "$zip" -d "$work"
src=$work/Animateqr
[[ -f $src/Sources/Animateqr/Animateqr.swift ]] || { echo "$1 has no Sources/Animateqr/Animateqr.swift"; exit 1; }
rm -rf "$out" && mkdir -p "$out"

frameworks=()
for slice in ios-arm64 ios-arm64_x86_64-simulator; do
  lib=$src/animateqrFFI.xcframework/$slice
  [[ -f $lib/libanimateqr_ffi.a ]] || { echo "$1 has no $slice slice"; exit 1; }
  fw=$work/frameworks/$slice/animateqrFFI.framework
  mkdir -p "$fw/Headers" "$fw/Modules"
  cp "$lib/libanimateqr_ffi.a" "$fw/animateqrFFI"
  # Rust already strips some objects; strip warns about each, which is noise
  strip -S "$fw/animateqrFFI" 2> "$work/strip.log" || { cat "$work/strip.log"; exit 1; }
  cp "$lib/Headers/animateqrFFI.h" "$fw/Headers/"
  sed 's/^module animateqrFFI/framework module animateqrFFI/' "$lib/Headers/module.modulemap" > "$fw/Modules/module.modulemap"
  plutil -create xml1 "$fw/Info.plist"
  for kv in CFBundleExecutable:animateqrFFI CFBundleIdentifier:io.github.rasaboun.animateqrFFI \
    CFBundleName:animateqrFFI CFBundlePackageType:FMWK CFBundleVersion:1 \
    CFBundleShortVersionString:1.0 MinimumOSVersion:15.1; do
    plutil -insert "${kv%%:*}" -string "${kv#*:}" "$fw/Info.plist"
  done
  frameworks+=(-framework "$fw")
done
xcodebuild -create-xcframework "${frameworks[@]}" -output "$out/animateqrFFI.xcframework" > /dev/null
cp "$src/Sources/Animateqr/Animateqr.swift" "$out/"
echo "vendor-ios: wrote $out ($(du -sh "$out" | cut -f1))"
