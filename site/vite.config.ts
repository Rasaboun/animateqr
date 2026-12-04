import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";

// The library's npm package, built in this repo (package.json "file:").
const lib = fileURLToPath(new URL("../crates/animateqr-wasm/pkg", import.meta.url));

export default defineConfig({
  plugins: [react()],
  // the package loads its .wasm relative to its own module; pre-bundling would break that
  optimizeDeps: { exclude: ["animateqr"] },
  server: { fs: { allow: [".", lib] } },
  worker: { format: "es" },
  // the bundled npm packages' licences; scripts/licenses.sh adds what Vite does not see
  build: { license: { fileName: "licenses.txt" } },
});
