#!/usr/bin/env bash
# Membangun paket uji dua-peer (fitur `selftest`) ke target/selftest-pkg untuk e2e/rtc-selftest.mjs. BUKAN untuk produksi.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --features selftest --target wasm32-unknown-unknown
rm -rf target/selftest-pkg && mkdir -p target/selftest-pkg
wasm-bindgen --target web --no-typescript --out-dir target/selftest-pkg --out-name synclutio target/wasm32-unknown-unknown/release/synclutio.wasm
cp static/js/vendor/peerjs.min.js target/selftest-pkg/peerjs.min.js
ls -l target/selftest-pkg
