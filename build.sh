#!/usr/bin/env bash
# Build cục bộ: ./build.sh [serve]
set -euo pipefail
cargo run -p gen --release -- dist
cargo build -p site --release --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir dist/pkg --out-name site target/wasm32-unknown-unknown/release/site.wasm
if command -v wasm-opt >/dev/null; then wasm-opt -Oz -all dist/pkg/site_bg.wasm -o dist/pkg/site_bg.opt.wasm && mv dist/pkg/site_bg.opt.wasm dist/pkg/site_bg.wasm; fi
ls -la dist/pkg
[ "${1:-}" = serve ] && python3 -m http.server -d dist 8080
