#!/usr/bin/env bash
# Publishes the packed package from the release workflow, with npm trusted
# publishing (the workflow's OIDC token, no npm token). npm can only trust a
# workflow for a package that already exists, so while the package is not on
# npm this prints how to publish the first version by hand and succeeds, and
# the rest of the release goes on. Any other npm error fails.
# Usage: scripts/publish-or-skip.sh <tarball>
set -euo pipefail
tarball=${1:?usage: $0 <tarball>}
name=$(tar -xOzf "$tarball" package/package.json | node -p 'JSON.parse(require("fs").readFileSync(0, "utf8")).name')

if out=$(npm view "$name" version 2>&1); then
  npm publish "$tarball" --access public
elif grep -q E404 <<< "$out"; then
  echo "::notice::$name is not on npm yet, so this release did not publish it. First publish by hand:" \
    "download this run's react-native-tarball artifact, run" \
    "npm publish $(basename "$tarball") --access public --otp=<code> where npm is logged in," \
    "then add this workflow (release.yml, environment release) as the package's trusted publisher on npmjs.com."
else
  echo "$out" >&2
  exit 1
fi
