#!/usr/bin/env bash
# Unpacks the Android part of the package from a release's animateqr.aar
# (crates/animateqr-ffi/scripts/build-android.sh):
#   android/libs/animateqr-bindings.jar            the compiled UniFFI Kotlin
#   android/src/main/jniLibs/<abi>/libanimateqr_ffi.so
#   android/generated-proguard.pro                 the AAR's R8 keep rules for JNA
# A library module cannot depend on a local .aar, hence the unpacking. Only
# libanimateqr_ffi.so is copied: the AAR also carries libfast_qr.so, which
# nothing loads. Takes whichever ABIs the AAR has (CI builds x86_64 only).
# Usage: scripts/vendor-android.sh <animateqr.aar>
set -euo pipefail
aar=$(cd "$(dirname "${1:?usage: $0 <animateqr.aar>}")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

unzip -q "$aar" -d "$work"
for f in classes.jar proguard.txt; do
  [[ -f $work/$f ]] || { echo "$1 has no $f"; exit 1; }
done
compgen -G "$work/jni/*/libanimateqr_ffi.so" > /dev/null || { echo "$1 has no jni/<abi>/libanimateqr_ffi.so"; exit 1; }

# the library must not need libfast_qr.so, since it is left out
needed() {
  if command -v readelf > /dev/null; then readelf -d "$1"
  elif command -v llvm-objdump > /dev/null; then llvm-objdump -p "$1"
  else xcrun llvm-objdump -p "$1"; fi
}
for so in "$work"/jni/*/libanimateqr_ffi.so; do
  deps=$(needed "$so") || { echo "cannot read the dependencies of $so"; exit 1; }
  if grep -q 'NEEDED.*libfast_qr' <<< "$deps"; then echo "$so needs libfast_qr.so"; exit 1; fi
done

rm -rf android/libs android/src/main/jniLibs android/generated-proguard.pro
mkdir -p android/libs
cp "$work/classes.jar" android/libs/animateqr-bindings.jar
cp "$work/proguard.txt" android/generated-proguard.pro
for so in "$work"/jni/*/libanimateqr_ffi.so; do
  abi=$(basename "$(dirname "$so")")
  mkdir -p "android/src/main/jniLibs/$abi"
  cp "$so" "android/src/main/jniLibs/$abi/"
done
echo "vendor-android: wrote $(cd android/src/main/jniLibs && echo */ | tr -d /) and the bindings jar"
