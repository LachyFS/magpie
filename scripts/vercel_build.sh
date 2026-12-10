#!/usr/bin/env bash
# Vercel's build step, for a project whose Root Directory is `web`. Vercel's
# build image has Node but no Rust, so this installs the toolchain pinned in
# rust-toolchain.toml and the matching wasm-bindgen, builds the site with
# build_web.sh, and moves it to web/dist, where web/vercel.json points.
set -euo pipefail
cd "$(dirname "$0")/.."

# Build scripts and proc macros are linked for the build machine.
if ! command -v cc >/dev/null; then
  dnf install -y gcc
fi

export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v rustup >/dev/null; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs |
    sh -s -- -y --profile minimal --default-toolchain none --no-modify-path
fi
rustup toolchain install
rustup target add wasm32-unknown-unknown

wanted="$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/version = |"/, ""); print; exit }' Cargo.lock)"
if [[ "$(wasm-bindgen --version 2>/dev/null | awk '{ print $2 }')" != "$wanted" ]]; then
  cargo install wasm-bindgen-cli --locked --version "$wanted"
fi

./scripts/build_web.sh
rm -rf web/dist
mv dist/web web/dist
