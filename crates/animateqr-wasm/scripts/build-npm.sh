#!/usr/bin/env bash
# Builds the npm package `animateqr` into crates/animateqr-wasm/pkg:
# node/ (CommonJS, ready to use) and web/ (ES module: await the default
# export `init()` once before other calls). The version comes from Cargo.
set -euo pipefail
cd "$(dirname "$0")/.."
rm -rf pkg
wasm-pack build --release --target web --out-dir pkg/web
wasm-pack build --release --target nodejs --out-dir pkg/node
# wasm-pack's .gitignore ("*") would hide the files from npm; its package.json
# would name the wrong package. Keep only each folder's module type.
rm -f pkg/web/.gitignore pkg/node/.gitignore
echo '{ "type": "module" }' > pkg/web/package.json
echo '{ "type": "commonjs" }' > pkg/node/package.json
version=$(cargo pkgid | sed 's/.*[#@]//')
sed "s/\"version\": \"0.0.0\"/\"version\": \"$version\"/" package.json > pkg/package.json
cp ../../README.md ../../LICENSE-MIT ../../LICENSE-APACHE THIRD-PARTY-NOTICES pkg/
echo "built npm package animateqr@$version in $(pwd)/pkg"
