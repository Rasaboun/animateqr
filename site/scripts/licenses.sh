#!/usr/bin/env bash
# Completes dist/licenses.txt, Vite's list of the npm packages in the build
# (build.license in vite.config.ts), with what that list lacks: the licence
# texts the Astryx and StyleX packages don't ship, the fonts the Astryx themes
# bring, and the Rust crates compiled into animateqr's WebAssembly module.
# Fails if the build ships a font whose licence is not in the file.
set -euo pipefail
cd "$(dirname "$0")/.."
out=dist/licenses.txt
covered=(bricolage-grotesque) # @fontsource-variable/bricolage-grotesque: Vite's list has its licence
{
  printf '\n## Licence texts the packages above do not include\n\n'
  printf '@astryxdesign/core, @astryxdesign/theme-butter, @astryxdesign/theme-neutral\n(https://github.com/meta/astryx): MIT License\n\nCopyright (c) 2026 Meta Platforms, Inc.\n\n'
  printf '@stylexjs/stylex (https://github.com/facebook/stylex): MIT License\n\nCopyright (c) Meta Platforms, Inc. and affiliates.\n\n'
  # the MIT permission notice, worded the same in every one of these licences
  sed -n '/^Permission is hereby granted/,$p' node_modules/react/LICENSE
  for f in node_modules/@astryxdesign/theme-*/fonts/*.LICENSE.txt; do
    font=$(basename "$f" .LICENSE.txt)
    compgen -G "dist/assets/$font-*.woff2" > /dev/null || continue # not in this build
    covered+=("$font")
    pkg=${f#node_modules/}
    printf '\n## %s font, from %s (OFL-1.1)\n\n' "$font" "${pkg%%/fonts/*}"
    cat "$f"
  done
  printf '\n## animateqr (MIT OR Apache-2.0)\n\n'
  cat node_modules/animateqr/THIRD-PARTY-NOTICES
} >> "$out"

for woff in dist/assets/*.woff2; do
  name=$(basename "$woff") known=
  for font in "${covered[@]}"; do [[ $name == "$font"-* ]] && known=1; done
  [[ -n $known ]] || { echo "licenses.sh: no licence for the font $name in $out" >&2; exit 1; }
done
