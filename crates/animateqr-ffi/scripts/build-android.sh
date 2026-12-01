#!/usr/bin/env bash
# Builds libanimateqr_ffi.so for Android into dist/android/jniLibs/<abi>/.
# Needs the Android NDK (ANDROID_NDK_HOME), cargo-ndk, and: rustup target add
# aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
set -euo pipefail
cd "$(dirname "$0")/../../.."

cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o dist/android/jniLibs \
  build -p animateqr-ffi --release
