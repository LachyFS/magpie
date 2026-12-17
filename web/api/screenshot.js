// Captures a whole web page for Magpie's browser version, which can't read
// other sites' pixels itself. GET /api/screenshot?url=https://example.com
// returns a JPEG; failures return a short plain-text message for a toast.
//
// On Vercel this runs the Chromium from @sparticuz/chromium. Elsewhere (the
// Vite dev and preview servers) it uses an installed Chrome: set CHROME_PATH
// to choose one. The desktop app captures pages the same way in
// src/capture/browser.rs; keep the two in step.
import { lookup } from "node:dns/promises";
import { existsSync } from "node:fs";
import { createServer, request as forward } from "node:http";
import { BlockList, connect, isIP } from "node:net";
import puppeteer from "puppeteer-core";

const WIDTH = 1280;
const HEIGHT = 800;
const MAX_HEIGHT = 12_000;
// Chromium on Vercel draws without a GPU and can't make an image taller than
// this: past it, a capture repeats the top of the page. Longer pages shrink to fit.
const MAX_DRAWN_HEIGHT = 8192;
const LOAD_TIMEOUT = 20_000;
// Vercel caps function responses at 4.5 MB.
const MAX_BYTES = 4_200_000;
// Smaller until it fits; very long, busy pages also give up some width.
const ATTEMPTS = [
  { quality: 82, scale: 1 },
  { quality: 65, scale: 1 },
  { quality: 50, scale: 1 },
  { quality: 50, scale: 0.75 },
  { quality: 50, scale: 0.5 },
];

// Pages may only reach the public internet, never this server's network.
const PRIVATE = new BlockList();
for (const [network, prefix] of [
  ["0.0.0.0", 8],
  ["10.0.0.0", 8],
  ["100.64.0.0", 10],
  ["127.0.0.0", 8],
  ["169.254.0.0", 16],
  ["172.16.0.0", 12],
  ["192.0.0.0", 24],
  ["192.0.2.0", 24],
  ["192.168.0.0", 16],
  ["198.18.0.0", 15],
  ["198.51.100.0", 24],
  ["203.0.113.0", 24],
  ["224.0.0.0", 4],
  ["240.0.0.0", 4],
]) {
  PRIVATE.addSubnet(network, prefix, "ipv4");
}
for (const [network, prefix] of [
  // IPv4-mapped addresses (::ffff:a.b.c.d) are checked against the IPv4 rules.
  ["::", 127],
  ["64:ff9b::", 96],
  ["100::", 64],
  ["2001::", 23],
  ["2001:db8::", 32],
  ["2002::", 16],
  ["fc00::", 7],
  ["fe80::", 10],
  ["ff00::", 8],
]) {
  PRIVATE.addSubnet(network, prefix, "ipv6");
}

class Refusal extends Error {
  constructor(message, status = 400) {
    super(message);
    this.status = status;
  }
}

/**
 * The addresses `hostname` resolves to, if all of them are public.
 * `null` if it doesn't resolve, `false` if any address is private.
 */
async function publicAddresses(hostname) {
  const host = hostname.replace(/^\[|\]$/g, "");
  if (host === "localhost" || host.endsWith(".localhost")) return false;
  const addresses = isIP(host)
    ? [{ address: host, family: isIP(host) }]
    : await lookup(host, { all: true, verbatim: true }).catch(() => []);
  if (addresses.length === 0) return null;
  const open = addresses.every(
    ({ address, family }) => !PRIVATE.check(address, family === 6 ? "ipv6" : "ipv4"),
  );
  return open && addresses;
}

/** Connection options that reach `hostname` only at `addresses`, trying each in turn. */
function pinned(hostname, addresses) {
  return {
    host: hostname.replace(/^\[|\]$/g, ""),
    lookup: (_host, options, callback) =>
      options.all
        ? callback(null, addresses)
        : callback(null, addresses[0].address, addresses[0].family),
  };
}

/**
 * A proxy on this machine that the browser sends every connection through.
 * It looks each host up itself and connects only to the addresses it checked, so a
 * page can't reach this server's network through redirects, subresources, or
 * a DNS answer that changes between the check and the connection.
 */
async function startProxy() {
  const proxy = createServer(async (request, response) => {
    // Plain http arrives whole, as GET http://host/path.
    try {
      const url = new URL(request.url);
      const addresses = url.protocol === "http:" && (await publicAddresses(url.hostname));
      // The browser may have given up during the lookup.
      if (!addresses || response.destroyed) return response.destroy();
      const headers = { ...request.headers };
      delete headers["proxy-connection"];
      const upstream = forward(
        {
          ...pinned(url.hostname, addresses),
          port: url.port || 80,
          method: request.method,
          path: url.pathname + url.search,
          headers,
          setHost: false,
          agent: false,
        },
        (reply) => {
          response.writeHead(reply.statusCode, reply.headers);
          reply.pipe(response);
        },
      );
      upstream.on("error", () => response.destroy());
      response.on("close", () => upstream.destroy());
      request.pipe(upstream);
    } catch {
      response.destroy();
    }
  });
  // Everything else, https included, is a tunnel: CONNECT host:443.
  proxy.on("connect", async (request, client, head) => {
    client.on("error", () => {});
    try {
      const { hostname, port } = new URL(`http://${request.url}`);
      const addresses = await publicAddresses(hostname);
      if (client.destroyed) return;
      if (!addresses) return client.end("HTTP/1.1 403 Forbidden\r\n\r\n");
      const upstream = connect({ ...pinned(hostname, addresses), port: Number(port) || 80 }, () => {
        client.write("HTTP/1.1 200 Connection Established\r\n\r\n");
        upstream.write(head);
        upstream.pipe(client);
        client.pipe(upstream);
      });
      upstream.on("error", () => client.destroy());
      upstream.on("close", () => client.destroy());
      client.on("close", () => upstream.destroy());
    } catch {
      client.destroy();
    }
  });
  // Tunnels leave the server's bookkeeping, so it keeps its own to end them all.
  const sockets = new Set();
  proxy.on("connection", (socket) => {
    sockets.add(socket);
    socket.on("close", () => sockets.delete(socket));
  });
  await new Promise((resolve) => proxy.listen(0, "127.0.0.1", resolve));
  return {
    port: proxy.address().port,
    /** Stops the proxy and ends its connections, along with the ones they opened. */
    close() {
      proxy.close();
      for (const socket of sockets) socket.destroy();
    },
  };
}

function siteOf(url) {
  return url.hostname.replace(/^www\./, "");
}

/** The page to capture, from the `url` query parameter. */
function target(request) {
  const raw = new URL(request.url).searchParams.get("url") ?? "";
  let url;
  try {
    url = new URL(raw);
  } catch {
    throw new Refusal("Enter a full web address, like https://example.com.");
  }
  if (raw.length > 2048 || !["http:", "https:"].includes(url.protocol)) {
    throw new Refusal("Only http and https pages can be captured.");
  }
  if (url.username || url.password) {
    throw new Refusal("Addresses with a username or password can't be captured.");
  }
  return url;
}

// Unpacking Chromium writes to /tmp, so requests that start together share one unpacking.
let unpacking;

async function launch(proxy) {
  const args = [
    `--proxy-server=http://127.0.0.1:${proxy.port}`,
    // Without this, the browser skips the proxy for localhost.
    "--proxy-bypass-list=<-loopback>",
    "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
    "--disable-quic",
  ];
  if (process.env.VERCEL) {
    const { default: chromium } = await import("@sparticuz/chromium");
    unpacking ??= chromium.executablePath().catch((error) => {
      unpacking = undefined;
      throw error;
    });
    return puppeteer.launch({
      args: await puppeteer.defaultArgs({ args: [...chromium.args, ...args], headless: "shell" }),
      executablePath: await unpacking,
      headless: "shell",
    });
  }
  const executablePath = [
    process.env.CHROME_PATH,
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
  ].find((path) => path && existsSync(path));
  if (!executablePath) {
    throw new Refusal("Set CHROME_PATH to a Chrome executable to capture pages locally.", 503);
  }
  return puppeteer.launch({ executablePath, headless: true, args });
}

/** Scrolls through the page once to wake lazy images, then waits briefly for them. */
async function settle(page) {
  return page.evaluate(async (maxHeight) => {
    const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
    const end = Math.min(document.documentElement.scrollHeight, maxHeight);
    for (let y = 0; y < end; y += Math.max(innerHeight * 0.75, 200)) {
      scrollTo({ top: y, behavior: "instant" });
      await wait(100);
    }
    scrollTo({ top: 0, behavior: "instant" });
    const loading = [...document.images]
      .filter((image) => !image.complete)
      .map(
        (image) =>
          new Promise((resolve) => {
            image.addEventListener("load", resolve, { once: true });
            image.addEventListener("error", resolve, { once: true });
          }),
      );
    await Promise.race([Promise.all([document.fonts && document.fonts.ready, ...loading]), wait(5000)]);
    await wait(400);
    return document.title;
  }, MAX_HEIGHT);
}

function navigationError(error, site) {
  const message = String(error?.message ?? error);
  const code = message.match(/net::ERR_[A-Z_]+/)?.[0];
  switch (code) {
    case "net::ERR_NAME_NOT_RESOLVED":
    case "net::ERR_NAME_RESOLUTION_FAILED":
      return new Refusal(`Couldn't find ${site}. Check the address.`, 422);
    case "net::ERR_TUNNEL_CONNECTION_FAILED":
    case "net::ERR_EMPTY_RESPONSE":
      return new Refusal(`Couldn't connect to ${site}`, 502);
    case "net::ERR_TIMED_OUT":
    case "net::ERR_CONNECTION_TIMED_OUT":
      return new Refusal(`${site} took too long to respond`, 504);
    default:
      if (code?.startsWith("net::ERR_CERT_") || code?.startsWith("net::ERR_SSL_")) {
        return new Refusal(`${site} has a certificate problem`, 502);
      }
      return new Refusal(`Couldn't open ${site}${code ? ` (${code})` : ""}`, 502);
  }
}

async function capture(url) {
  const site = siteOf(url);
  const open = await publicAddresses(url.hostname);
  if (open === null) throw new Refusal(`Couldn't find ${site}. Check the address.`, 422);
  if (!open) {
    throw new Refusal(`${site} is on a private network, which Magpie's server can't open.`, 422);
  }
  const proxy = await startProxy();
  let browser;
  try {
    browser = await launch(proxy);
    const page = await browser.newPage();
    await page.setBypassServiceWorker(true);
    // Sites often turn away browsers that call themselves headless.
    await page.setUserAgent((await browser.userAgent()).replace("HeadlessChrome", "Chrome"));
    await page.setViewport({ width: WIDTH, height: HEIGHT, deviceScaleFactor: 1 });
    try {
      await page.goto(url.href, { waitUntil: "load", timeout: LOAD_TIMEOUT });
    } catch (error) {
      // Some pages never finish loading; capture what's there.
      if (error?.name !== "TimeoutError") throw navigationError(error, site);
    }
    const title = await settle(page).catch(() => "");
    const session = await page.createCDPSession();
    const metrics = await session.send("Page.getLayoutMetrics");
    const content = metrics.cssContentSize ?? metrics.contentSize;
    const height = Math.min(Math.max(Math.ceil(content?.height ?? HEIGHT), 1), MAX_HEIGHT);
    for (const { quality, scale } of ATTEMPTS) {
      const image = await page.screenshot({
        type: "jpeg",
        quality,
        captureBeyondViewport: true,
        clip: { x: 0, y: 0, width: WIDTH, height, scale: Math.min(scale, MAX_DRAWN_HEIGHT / height) },
      });
      if (image.byteLength <= MAX_BYTES) return { image, title };
    }
    throw new Refusal(`${site} is too big to capture here. The desktop app can capture it.`, 413);
  } finally {
    await browser?.close().catch(() => {});
    proxy.close();
  }
}

function reply(body, status, headers = {}) {
  return new Response(body, {
    status,
    headers: { "x-magpie-capture": "1", "cache-control": "no-store", ...headers },
  });
}

export async function GET(request) {
  // Only Magpie's own pages may ask. Browsers always say where a request came from.
  const from = request.headers.get("sec-fetch-site");
  if (from && from !== "same-origin") {
    return reply("Captures are only available inside Magpie.", 403, { "content-type": "text/plain; charset=utf-8" });
  }
  try {
    const { image, title } = await capture(target(request));
    return reply(image, 200, {
      "content-type": "image/jpeg",
      "x-magpie-title": encodeURIComponent(title.slice(0, 300)),
    });
  } catch (error) {
    if (!(error instanceof Refusal)) console.error(error);
    const message = error instanceof Refusal ? error.message : "Magpie couldn't capture this page.";
    return reply(message, error instanceof Refusal ? error.status : 500, {
      "content-type": "text/plain; charset=utf-8",
    });
  }
}
