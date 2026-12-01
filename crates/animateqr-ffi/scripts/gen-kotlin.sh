#!/usr/bin/env bash
# Generates the Kotlin bindings into bindings/android/src/main/kotlin/generated/
# from a release host build of the library. That host build in target/release
# is also what the JVM tests load (through JNA's jna.library.path).
set -euo pipefail
cd "$(dirname "$0")/../../.."

cargo build -p animateqr-ffi --release
cargo build -p animateqr-ffi --release --features bindgen --bin uniffi-bindgen
case "$(uname -s)" in
  Darwin) lib=target/release/libanimateqr_ffi.dylib ;;
  *) lib=target/release/libanimateqr_ffi.so ;;
esac
out=bindings/android/src/main/kotlin/generated
rm -rf "$out"
target/release/uniffi-bindgen generate --library "$lib" --language kotlin --no-format --out-dir "$out"
echo "generated $(find "$out" -name '*.kt' | head -1)"
