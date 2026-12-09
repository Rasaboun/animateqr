# animateqr

Animated, artistic QR codes with the same bytes on every platform. `crates/animateqr` is the core;
`animateqr-cli`; `animateqr-ffi` feeds `bindings/apple`, `bindings/android` and `bindings/react-native`
through UniFFI; `animateqr-wasm` is the npm package. `site/` is the website. Design decisions: `docs/design.md`.

## Commands

- Lint: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`
- Test: `cargo test --workspace`, then `cargo test -p animateqr --features parallel` (cfg-gated code builds in only one)
- npm package: `crates/animateqr-wasm/scripts/build-npm.sh`, then `node crates/animateqr-wasm/test/smoke.mjs`
- Swift: `crates/animateqr-ffi/scripts/build-apple.sh --test-slices && crates/animateqr-ffi/scripts/test-apple.sh`
- Kotlin: `crates/animateqr-ffi/scripts/gen-kotlin.sh`, then `./gradlew testDebugUnitTest` in `bindings/android` (needs `ANDROID_HOME`)
- React Native: `yarn test && yarn typecheck` in `bindings/react-native`; native files come from `scripts/vendor-*.sh`

## Rules

- Same output everywhere: every platform's tests check `tests/cross_platform_hashes.txt`. After an intended
  output change run `ANIMATEQR_BLESS=1 cargo test -p animateqr-wasm --test cross_platform`, then
  `node bindings/react-native/selftest/make-fixtures.mjs` (after build-npm.sh).
- Changed dependencies: run `scripts/notices.sh` (cargo-about 0.9.3); CI runs `--check`.
- README pictures load from `docs/readme/` on main: never rename or delete a file there after a publish.
- CHANGELOG entries go under `## Unreleased`.
- CI skips changes to `*.md`, `docs/` and `site/`; `site/` runs only the Site workflow. macOS Rust tests and
  the React Native iOS build run on pushes to main only.
- Release jobs that can publish (`id-token: write`) run no build code; `bindings/react-native/src/__tests__/release.test.ts` checks it.
- Releases: Actions › Release › Run workflow on main with the version; the workflow pushes the `vX.Y.Z` tag
  itself, last. Never push release tags by hand.
- Commits: `type(scope): summary` with a prose body.
