import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

const here = (path) => fileURLToPath(new URL(path, import.meta.url));

export default defineConfig({
  // Relative URLs, so the site works from any path (e.g. GitHub Pages' /magpie/).
  base: "./",
  build: {
    outDir: here("../dist/web"),
    emptyOutDir: true,
    target: "es2022",
    // Keep the 12 MB module and fonts as separate cacheable files.
    assetsInlineLimit: 0,
    rolldownOptions: {
      input: {
        app: here("index.html"),
        download: here("download/index.html"),
      },
    },
  },
  server: {
    // The pages use the repository's icon, fonts, and screenshots directly.
    fs: { allow: [here("..")] },
  },
});
