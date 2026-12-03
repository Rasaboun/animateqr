# Website

The website: one page that makes QR codes with the library's WebAssembly
package, in the browser. React, Vite, [Astryx](https://astryx.atmeta.com/) and
[Motion](https://motion.dev/).

It uses the npm package built from `crates/animateqr-wasm`. With [bun](https://bun.com):

```sh
cd site
bun run wasm   # builds the library's package (needs wasm-pack), then installs
bun run dev
```

bun copies that package into `node_modules`, so run `bun run wasm` again after
changing the library.

`bun run build` type-checks and builds into `dist/`; `bun run test` runs the unit tests
(`bun test` would start bun's own test runner instead).
