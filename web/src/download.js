// Points the download buttons at the latest GitHub release and highlights the
// visitor's platform. Without the API (offline, rate-limited) every link still
// opens the latest release page.
const REPO = "LachyFS/magpie";
const RELEASES = `https://github.com/${REPO}/releases/latest`;

const PLATFORMS = {
  mac: { label: "Download for macOS", asset: "macos-aarch64.dmg", note: "Apple Silicon" },
  windows: { label: "Download for Windows", asset: "windows-x86_64.zip", note: "Windows 10 or 11, x64" },
  linux: { label: "Download for Linux", asset: "linux-x86_64.deb", note: "Debian package" },
};
const INTEL_MAC = { ...PLATFORMS.mac, asset: "macos-x86_64.dmg", note: "Intel" };

// Every Mac browser reports an Intel user agent. Chromium can say otherwise
// through client hints; elsewhere, Apple Silicon is the likelier guess and the
// other build stays one click away.
const architecture = navigator.userAgentData
  ?.getHighEntropyValues(["architecture"])
  .then((values) => values.architecture)
  .catch(() => undefined);

function detect() {
  const platform = navigator.userAgentData?.platform ?? navigator.platform ?? "";
  const agent = navigator.userAgent;
  if (/Android|iPhone|iPad|iPod/i.test(agent) || navigator.maxTouchPoints > 1 && /Mac/.test(platform)) {
    return null;
  }
  if (/Mac/i.test(platform)) return "mac";
  if (/Win/i.test(platform)) return "windows";
  if (/Linux|X11|CrOS/i.test(platform + agent)) return "linux";
  return null;
}

function megabytes(bytes) {
  return `${(bytes / 1_000_000).toFixed(bytes < 10_000_000 ? 1 : 0)} MB`;
}

async function setup(release) {
  const assets = new Map();
  for (const asset of release?.assets ?? []) {
    const suffix = asset.name.replace(/^magpie-[^-]+-/, "");
    assets.set(suffix, asset);
  }
  for (const link of document.querySelectorAll("[data-asset]")) {
    link.href = assets.get(link.dataset.asset)?.browser_download_url ?? RELEASES;
  }
  if (release?.tag_name) {
    document.getElementById("release-version").textContent = release.tag_name;
  }

  const os = detect();
  const primary = document.getElementById("primary");
  const meta = document.getElementById("primary-meta");
  const intel = os === "mac" && (await architecture) === "x86";
  const choice = intel ? INTEL_MAC : PLATFORMS[os];
  if (!choice) return;
  document.querySelector(`.platform[data-os="${os}"]`)?.classList.add("current");
  const asset = assets.get(choice.asset);
  document.getElementById("primary-label").textContent = choice.label;
  primary.href = asset?.browser_download_url ?? RELEASES;

  const parts = [release?.tag_name, choice.note, asset && megabytes(asset.size)].filter(Boolean);
  meta.replaceChildren(parts.join(" · "));
  if (os === "mac") {
    const other = document.createElement("a");
    const asset = intel ? "macos-aarch64.dmg" : "macos-x86_64.dmg";
    other.href = assets.get(asset)?.browser_download_url ?? RELEASES;
    other.textContent = intel ? "Apple Silicon" : "Intel Mac";
    meta.append(" · ", other);
  }
}

// The hero loops a recording of the real app; respect a request for less motion.
const hero = document.getElementById("hero");
const still = matchMedia("(prefers-reduced-motion: reduce)");
const motion = () => (still.matches ? hero.pause() : hero.play().catch(() => {}));
if (still.matches) hero.removeAttribute("autoplay");
still.addEventListener("change", motion);

setup(null);
fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
  headers: { Accept: "application/vnd.github+json" },
})
  .then((response) => (response.ok ? response.json() : null))
  .then((release) => release && setup(release))
  .catch(() => {});
