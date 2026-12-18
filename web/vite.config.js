import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

const here = (path) => fileURLToPath(new URL(path, import.meta.url));

export default defineConfig({
  // Relative URLs, so the site works from any path (e.g. GitHub Pages' /magpie/).
  base: "./",
  build: {
    outDir: here("dist"),
    emptyOutDir: true,
    target: "es2022",
  },
  server: {
    // The page uses the repository's icon and fonts directly.
    fs: { allow: [here("..")] },
  },
});
