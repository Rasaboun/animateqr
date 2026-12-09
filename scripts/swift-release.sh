#!/usr/bin/env bash
# The Swift package's release commit, made by the release workflow's last job.
# SwiftPM reads a binary target's checksum from the Package.swift at the tag,
# and the zip only exists once the build has run, so the tag comes last: on
# top of the released commit, this commits the root Package.swift with its
# binary target switched from the local build to the release's zip (URL and
# checksum), plus the generated Animateqr.swift, and tags it vX.Y.Z. It never
# pushes. Run again once that tag is on origin with the same zip, it changes
# nothing and succeeds, so a failed release job can be re-run; with another
# zip, it fails. Run from the root of a clone of the repo.
#   scripts/swift-release.sh <X.Y.Z> <animateqrFFI.xcframework.zip> <Animateqr.swift>
#   scripts/swift-release.sh --check-published <X.Y.Z>
#     fails unless the tag's URL serves the bytes its checksum names
set -euo pipefail
base=https://github.com/Rasaboun/animateqr/releases/download
marker='path: "bindings/apple/animateqrFFI.xcframework"'
generated=bindings/apple/Sources/Animateqr/Animateqr.swift

version_ok() { [[ $1 =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "version '$1' is not X.Y.Z" >&2; exit 1; }; }
# the url: and checksum: values in a manifest
field() { sed -nE "s/.*$1: \"([^\"]+)\".*/\1/p" <<< "$2"; }

if [[ ${1:-} == --check-published ]]; then
  version=${2:?usage: $0 --check-published <X.Y.Z>}
  version_ok "$version"
  manifest=$(git show "v$version:Package.swift")
  url=$(field url "$manifest") want=$(field checksum "$manifest")
  got=$(curl -fsSL "$url" | shasum -a 256 | cut -d' ' -f1)
  [[ $got == "$want" ]] || { echo "$url has checksum $got, but v$version's Package.swift says $want" >&2; exit 1; }
  echo "v$version: $url matches its checksum"
  exit 0
fi

version=${1:?usage: $0 <X.Y.Z> <animateqrFFI.xcframework.zip> <Animateqr.swift>}
zip=${2:?usage: $0 <X.Y.Z> <animateqrFFI.xcframework.zip> <Animateqr.swift>}
swift=${3:?usage: $0 <X.Y.Z> <animateqrFFI.xcframework.zip> <Animateqr.swift>}
version_ok "$version"
tag=v$version
sum=$(shasum -a 256 "$zip" | cut -d' ' -f1)

# exit status 2: no such tag on origin; anything else but 0 is an error
status=0
git ls-remote --exit-code --tags origin "refs/tags/$tag" > /dev/null || status=$?
if [[ $status == 0 ]]; then
  git fetch -q origin "refs/tags/$tag:refs/tags/$tag"
  tagged=$(field checksum "$(git show "$tag:Package.swift")")
  [[ $tagged == "$sum" ]] || { echo "$tag is already tagged with checksum $tagged, not this zip's $sum" >&2; exit 1; }
  echo "$tag already tagged with this zip"
  exit 0
fi
[[ $status == 2 ]] || { echo "git ls-remote origin failed ($status)" >&2; exit 1; }

count=$(grep -cF "$marker" Package.swift || true)
[[ $count == 1 ]] || { echo "Package.swift has $count lines with $marker, expected 1" >&2; exit 1; }
sed -i.bak "s|$marker|url: \"$base/$tag/animateqrFFI.xcframework.zip\", checksum: \"$sum\"|" Package.swift
rm Package.swift.bak
mkdir -p "$(dirname "$generated")"
cp "$swift" "$generated"
git add Package.swift
git add -f "$generated"
bot=(-c user.name="github-actions[bot]" -c user.email="41898282+github-actions[bot]@users.noreply.github.com")
git "${bot[@]}" commit -q -m "chore(release): $tag" \
  -m "Package.swift points at this release's animateqrFFI.xcframework.zip, and the generated Swift is committed here only, for Swift Package Manager."
git "${bot[@]}" tag -a "$tag" -m "animateqr $version"
echo "tagged $tag ($sum)"
