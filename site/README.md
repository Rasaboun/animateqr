# Website

The website: one page that makes QR codes with the library's WebAssembly
package, in the browser. React, Vite, [Astryx](https://astryx.atmeta.com/) and
[Motion](https://motion.dev/).

It uses the npm package built from `crates/animateqr-wasm`, so build that first:

```sh
crates/animateqr-wasm/scripts/build-npm.sh   # from the repo root; needs wasm-pack
cd site
npm install
npm run dev
```

`npm run build` type-checks and builds into `dist/`; `npm test` runs the unit tests.
