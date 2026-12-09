#!/usr/bin/env bash
# Checks that Swift users can build the package from an xcframework zip,
# before anything is published: the zip's layout, that its checksum is
# SwiftPM's, the manifest scripts/swift-release.sh tags (made here in a
# scratch repo), a build from main's manifest with the zip's xcframework,
# and the privacy manifest in the built product.
# macOS only. Run build-apple.sh first.
# Usage: crates/animateqr-ffi/scripts/check-swift-release.sh <animateqrFFI.xcframework.zip>
set -euo pipefail
zip=$(cd "$(dirname "${1:?usage: $0 <animateqrFFI.xcframework.zip>}")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/../../.."
root=$PWD
src=bindings/apple/Sources/Animateqr
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail() { echo "check-swift-release: $*" >&2; exit 1; }

# the xcframework is the zip's only top-level entry
top=$(unzip -Z1 "$zip" | cut -d/ -f1 | sort -u | xargs)
[[ $top == animateqrFFI.xcframework ]] || fail "the zip's top level is '$top', not animateqrFFI.xcframework"

# the checksum swift-release.sh writes (shasum) is the one SwiftPM checks
sum=$(shasum -a 256 "$zip" | cut -d' ' -f1)
[[ $(swift package compute-checksum "$zip") == "$sum" ]] || fail "swift package compute-checksum disagrees with shasum -a 256"

# the release commit's manifest, as swift-release.sh makes it
repo=$work/repo
mkdir -p "$repo/$src"
cp Package.swift "$repo/"
cp "$src/PrivacyInfo.xcprivacy" "$repo/$src/"
g() { git -C "$repo" -c user.name=check -c user.email=check@localhost "$@"; }
git init -q --bare "$work/origin.git"
g init -q
g remote add origin "$work/origin.git"
g add -A
g commit -q -m main
(cd "$repo" && "$root/scripts/swift-release.sh" 0.0.0 "$zip" "$root/$src/Animateqr.swift") > /dev/null
(cd "$repo" && swift package dump-package) | jq -e --arg sum "$sum" '
  [.targets[] | select(.name == "animateqrFFI") | (.url | endswith("/v0.0.0/animateqrFFI.xcframework.zip")) and .checksum == $sum]
  + [.targets[] | select(.name == "Animateqr") | .path == "bindings/apple/Sources/Animateqr"]
  | . == [true, true]' > /dev/null ||
  fail "the tagged Package.swift does not point at the zip's URL and checksum, or lost the source path"

# build like a user: main's manifest, the xcframework from the zip
g checkout -q HEAD~1 -- Package.swift
unzip -q "$zip" -d "$repo/bindings/apple"
(cd "$repo" && swift build -q) || fail "swift build failed with the zip's xcframework"

# the privacy manifest reaches the built product, valid, with its one reason
privacy=$(find "$repo/.build" -path '*Animateqr_Animateqr.bundle*' -name PrivacyInfo.xcprivacy | head -1)
[[ -n $privacy ]] || fail "no PrivacyInfo.xcprivacy in the built Animateqr_Animateqr.bundle"
plutil -lint -s "$privacy" || fail "$privacy is not a valid property list"
reason=$(plutil -extract NSPrivacyAccessedAPITypes.0.NSPrivacyAccessedAPITypeReasons.0 raw -o - "$privacy")
[[ $reason == C617.1 ]] || fail "the privacy manifest's reason is '$reason', not C617.1"
echo "check-swift-release: OK, checksum $sum"
