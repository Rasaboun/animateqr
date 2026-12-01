#!/usr/bin/env bash
# Builds dist/animateqr.aar: the generated Kotlin bindings plus the native
# library for arm64-v8a, armeabi-v7a and x86_64. With --abi <abi>, only that
# ABI (the CI emulator job). Needs the Android NDK (ANDROID_NDK_HOME),
# cargo-ndk, an Android SDK (ANDROID_HOME) and: rustup target add
#   aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
set -euo pipefail
cd "$(dirname "$0")/../../.."
abis=(arm64-v8a armeabi-v7a x86_64)
[[ "${1:-}" == "--abi" ]] && abis=("$2")

# Fails unless dist/animateqr.aar holds a library for every ABI in "$@", and
# every 64-bit one is aligned for 16 KB pages (LOAD segments Align >= 0x4000).
check_aar() {
  local readelf
  # in the NDK, llvm-readelf is a symlink to llvm-readobj
  readelf=$(find "${ANDROID_NDK_HOME:?}" -name llvm-readelf \( -type f -o -type l \) | head -1)
  [[ -n "$readelf" ]] || readelf=$(command -v readelf || true)
  [[ -n "$readelf" ]] || { echo "no llvm-readelf in the NDK and no readelf on PATH"; return 1; }
  for abi in "$@"; do
    unzip -l dist/animateqr.aar "jni/$abi/libanimateqr_ffi.so" > /dev/null ||
      { echo "dist/animateqr.aar has no jni/$abi/libanimateqr_ffi.so"; return 1; }
    [[ "$abi" == arm64-v8a || "$abi" == x86_64 ]] || continue
    local so="${TMPDIR:-/tmp}/check.so" aligns
    unzip -p dist/animateqr.aar "jni/$abi/libanimateqr_ffi.so" > "$so"
    aligns=$("$readelf" -lW "$so" | awk '$1 == "LOAD" { print $NF }')
    [[ -n "$aligns" ]] || { echo "$abi: no LOAD segments found"; return 1; }
    for a in $aligns; do
      (( a >= 16384 )) || { echo "$abi: LOAD segment aligned to $a, needs >= 0x4000"; return 1; }
    done
    echo "$abi: every LOAD segment aligned for 16 KB pages"
  done
}

jni=bindings/android/src/main/jniLibs
rm -rf "$jni"
targets=()
for abi in "${abis[@]}"; do targets+=(-t "$abi"); done
cargo ndk "${targets[@]}" -o "$jni" build -p animateqr-ffi --release
crates/animateqr-ffi/scripts/gen-kotlin.sh
(cd bindings/android && ./gradlew --no-daemon assembleRelease)
mkdir -p dist
cp bindings/android/build/outputs/aar/animateqr-release.aar dist/animateqr.aar
check_aar "${abis[@]}"
echo "wrote dist/animateqr.aar"
