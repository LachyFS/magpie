import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

const here = (path) => fileURLToPath(new URL(path, import.meta.url));

/**
 * Serves the website-capture endpoint from `vite` and `vite preview`, as
 * Vercel does from `api/`, so captures work locally with an installed Chrome.
 */
function captureEndpoint() {
  const serve = async (request, response, next) => {
    if (!request.url?.startsWith("/api/screenshot")) return next();
    try {
      const { GET } = await import("./api/screenshot.js");
      const headers = new Headers();
      const from = request.headers["sec-fetch-site"];
      if (typeof from === "string") headers.set("sec-fetch-site", from);
      const reply = await GET(new Request(new URL(request.url, "http://localhost"), { headers }));
      response.statusCode = reply.status;
      reply.headers.forEach((value, name) => response.setHeader(name, value));
      response.end(Buffer.from(await reply.arrayBuffer()));
    } catch (error) {
      next(error);
    }
  };
  return {
    name: "magpie-capture-endpoint",
    configureServer: (server) => void server.middlewares.use(serve),
    configurePreviewServer: (server) => void server.middlewares.use(serve),
  };
}

export default defineConfig({
  plugins: [captureEndpoint()],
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
