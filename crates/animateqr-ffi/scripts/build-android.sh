#!/usr/bin/env bash
# Builds dist/animateqr.aar: the generated Kotlin bindings plus the native
# library for arm64-v8a, armeabi-v7a and x86_64. With --abi <abi>, only that
# ABI (the CI emulator job). Needs the Android NDK (ANDROID_NDK_HOME),
# cargo-ndk, an Android SDK (ANDROID_HOME) and: rustup target add
#   aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
set -euo pipefail
cd "$(dirname "$0")/../../.."
abis=(-t arm64-v8a -t armeabi-v7a -t x86_64)
[[ "${1:-}" == "--abi" ]] && abis=(-t "$2")

jni=bindings/android/src/main/jniLibs
rm -rf "$jni"
cargo ndk "${abis[@]}" -o "$jni" build -p animateqr-ffi --release
crates/animateqr-ffi/scripts/gen-kotlin.sh
(cd bindings/android && ./gradlew --no-daemon assembleRelease)
mkdir -p dist
cp bindings/android/build/outputs/aar/animateqr-release.aar dist/animateqr.aar
echo "wrote dist/animateqr.aar:"
unzip -l dist/animateqr.aar | grep -E "jni/|classes.jar"
