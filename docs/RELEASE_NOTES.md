Collect what catches your eye. Magpie is a native mood board built with Rust and GPUI, and it now runs in the browser too.

- **Browser version.** The same app compiles to WebAssembly on GPUI 0.3's web platform. Boards and images are stored in the browser's IndexedDB. Images arrive through the file picker, drag and drop, or paste.
- **Website captures.** Paste a link, or press L, to add a screenshot of the whole page. The desktop app captures pages with an installed Chrome, Edge, Brave, or Chromium, hidden and with a fresh profile. The browser version asks the site's capture function, which runs on Vercel.
- **Download page.** A new page shows the app at work and picks the right download for your system. The browser version links to it from the sidebar.
- **Refined interface.** Quieter glass panels with tighter shadows, the bundled Inter typeface, and a full icon set. Menus and the shortcuts panel are nearly opaque, so they stay legible over photos.
- **Boards sidebar.** Collapse it from its header or with Ctrl/Cmd+B. Every board has a **⋯** menu (also on right-click) to rename or delete it, and names can be edited in place.
- **Tidier imports.** New images land in a centred grid, stay selected, and are brought into view.
- **Simpler icon.** The app icon is now just the magpie on its cream tile.
- **GPUI 0.3 and Rust 1.100.** macOS pinch-to-zoom now comes from GPUI itself, replacing Magpie's AppKit bridge.

### Fixes

- An invisible drop target in the middle of the window no longer swallows clicks and scrolling.
- In the browser, reloading the page no longer reports that Magpie is open in another tab.

### Security

All Rust and npm dependencies were audited with `cargo audit` and `npm audit`, and CI now runs both on every change. The update resolves four RustSec advisories in `serde_json` (RUSTSEC-2026-0649, -0650, -0659) and `url` (RUSTSEC-2026-0592), an unsoundness advisory in `rustix` (RUSTSEC-2026-0486), and several yanked crates. Five transitive dependencies of GPUI are flagged as unmaintained with no replacement available yet: `paste`, `ttf-parser`, `zbus_names`, `zvariant`, and `zvariant_derive`. None of them has a known vulnerability.

### Downloads

| Platform | Package |
| --- | --- |
| Linux x86-64 | `.deb` for Ubuntu 22.04+/Debian 12+, or `.tar.gz` for compatible Linux distributions |
| macOS Apple Silicon | `macos-aarch64.dmg` |
| macOS Intel | `macos-x86_64.dmg` |
| Windows x86-64 | `windows-x86_64.zip` — extract and run `magpie.exe` |

Linux requires a Vulkan-capable graphics driver. macOS packages have an ad-hoc signature and are not Apple-notarized. Windows packages are not Authenticode-signed. Your OS may require approval to open a downloaded app. See the README for installation details.

SHA-256 checksums for every download are included in `SHA256SUMS.txt`.
