#!/usr/bin/env bash
# Builds the browser version of Magpie and its download page into dist/web,
# ready for any static host.
#
# Needs the wasm32-unknown-unknown target (rustup target add wasm32-unknown-unknown),
# an LTS release of Node.js, 22.17+, and the wasm-bindgen CLI at the version pinned in Cargo.lock:
#   cargo install wasm-bindgen-cli --locked --version <version>
# wasm-opt from Binaryen is used when it is on PATH.
set -euo pipefail
cd "$(dirname "$0")/.."

wanted="$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/version = |"/, ""); print; exit }' Cargo.lock)"
have="$(wasm-bindgen --version 2>/dev/null | awk '{ print $2 }' || true)"
if [[ "$have" != "$wanted" ]]; then
  echo "wasm-bindgen $wanted is required (found: ${have:-none})." >&2
  echo "Install it with: cargo install wasm-bindgen-cli --locked --version $wanted" >&2
  exit 1
fi

cargo build --locked --profile web --target wasm32-unknown-unknown
pkg=web/src/pkg
rm -rf "$pkg"
wasm-bindgen --target web --no-typescript --out-dir "$pkg" \
  "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/web/magpie.wasm"
if command -v wasm-opt >/dev/null; then
  wasm-opt -Oz --all-features "$pkg/magpie_bg.wasm" -o "$pkg/magpie_bg.wasm"
fi

if [[ ! -d web/node_modules ]]; then
  npm ci --prefix web --ignore-scripts
fi
npm run --prefix web build
echo "Built dist/web ($(du -sh dist/web | cut -f1))"
