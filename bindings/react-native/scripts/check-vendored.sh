#!/usr/bin/env bash
# Fails unless the native files the package wraps are unpacked and complete.
#   --ios      ios/vendor/animateqrFFI.xcframework with exactly the device
#              (arm64) and simulator (arm64, x86_64) slices, each a framework
#              with its header and module map, and the UniFFI Swift file
#              ios/vendor/Animateqr.swift (macOS only: uses lipo)
#   --android  android/libs/animateqr-bindings.jar, the R8 keep rules, and
#              libanimateqr_ffi.so for at least one ABI, without the
#              libfast_qr.so the AAR also carries
set -euo pipefail
cd "$(dirname "$0")/.."
ios=false android=false
for arg in "$@"; do
  case $arg in
    --ios) ios=true ;;
    --android) android=true ;;
    *) echo "usage: $0 [--ios] [--android]" >&2; exit 2 ;;
  esac
done
fail() { echo "check-vendored: $*" >&2; exit 1; }

if $ios; then
  xc=ios/vendor/animateqrFFI.xcframework
  [[ -d $xc ]] || fail "no $xc (run scripts/vendor-ios.sh)"
  slices=$(find "$xc" -mindepth 1 -maxdepth 1 -type d -exec basename {} \; | sort | xargs)
  [[ $slices == "ios-arm64 ios-arm64_x86_64-simulator" ]] ||
    fail "slices are '$slices', expected ios-arm64 and ios-arm64_x86_64-simulator"
  for slice in ios-arm64:arm64 "ios-arm64_x86_64-simulator:arm64 x86_64"; do
    dir=${slice%%:*} want=${slice#*:}
    fw=$xc/$dir/animateqrFFI.framework
    for f in animateqrFFI Headers/animateqrFFI.h Modules/module.modulemap Info.plist; do
      [[ -f $fw/$f ]] || fail "no $fw/$f"
    done
    grep -q '^framework module animateqrFFI' "$fw/Modules/module.modulemap" || fail "$fw is not a framework module"
    archs=$(lipo -archs "$fw/animateqrFFI" | tr ' ' '\n' | sort | xargs)
    [[ $archs == "$want" ]] || fail "$dir has '$archs', expected '$want'"
  done
  [[ -f ios/vendor/Animateqr.swift ]] || fail "no ios/vendor/Animateqr.swift"
fi

if $android; then
  for f in android/libs/animateqr-bindings.jar android/generated-proguard.pro; do
    [[ -f $f ]] || fail "no $f (run scripts/vendor-android.sh)"
  done
  compgen -G "android/src/main/jniLibs/*/libanimateqr_ffi.so" > /dev/null || fail "no libanimateqr_ffi.so in android/src/main/jniLibs"
  ! compgen -G "android/src/main/jniLibs/*/libfast_qr.so" > /dev/null || fail "libfast_qr.so is not needed and must not ship"
fi
echo "check-vendored: ok"
