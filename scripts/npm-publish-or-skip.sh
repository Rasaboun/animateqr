#!/usr/bin/env bash
# Publishes an npm package from the release workflow with npm trusted
# publishing (the workflow's OIDC token, no npm token). npm can only trust a
# workflow for a package that already exists, so while the package is not on
# npm this prints how to publish its first version by hand and succeeds, and
# the rest of the release goes on. Any other npm error fails.
# Usage: scripts/npm-publish-or-skip.sh <package directory or tarball>
set -euo pipefail
target=${1:?usage: $0 <package directory or tarball>}
# npm reads a bare name as a registry package and a/b as a GitHub repo
[[ $target == /* ]] || target=./$target
if [[ -d $target ]]; then
  manifest=$(cat "$target/package.json")
else
  manifest=$(tar -xOzf "$target" package/package.json)
fi
name=$(node -p 'JSON.parse(process.argv[1]).name' "$manifest")

if out=$(npm view "$name" version 2>&1); then
  npm publish "$target" --access public --ignore-scripts
elif grep -q E404 <<< "$out"; then
  echo "::notice::$name is not on npm yet, so this release did not publish it. First publish by hand:" \
    "download the package from this run's artifacts, run" \
    "npm publish <it> --access public --otp=<code> where npm is logged in," \
    "then add this workflow (release.yml, environment release) as the package's trusted publisher on npmjs.com."
else
  echo "$out" >&2
  exit 1
fi
