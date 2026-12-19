#!/usr/bin/env bash
# Build statis ke dist/. Semua URL relatif, jadi jalan di sub-path mana pun (mis. /slr/ di GitHub Pages).
# Syarat: rustup target wasm32-unknown-unknown, wasm-bindgen-cli (versi SAMA dengan crate wasm-bindgen di Cargo.lock),
# opsional binaryen (wasm-opt). Pemakaian: scripts/build.sh [nama-repo]
set -euo pipefail
cd "$(dirname "$0")/.."
REPO="${1:-}"
WB_LOCK="$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/[^0-9.]/,"",$0); print; exit}' Cargo.lock)"
WB_CLI="$(wasm-bindgen --version | awk '{print $2}')"
[ "$WB_LOCK" = "$WB_CLI" ] || { echo "Versi wasm-bindgen-cli ($WB_CLI) != Cargo.lock ($WB_LOCK). Jalankan: cargo install wasm-bindgen-cli --version $WB_LOCK --locked"; exit 1; }

cargo build --release --target wasm32-unknown-unknown
rm -rf dist && mkdir -p dist
wasm-bindgen --target web --no-typescript --out-dir dist/pkg --out-name synclutio target/wasm32-unknown-unknown/release/synclutio.wasm
WO_VER="$(command -v wasm-opt >/dev/null && wasm-opt --version | grep -oE "[0-9]+" | head -1 || echo 0)"
# binaryen < 116 menghasilkan WASM rusak untuk keluaran rustc modern (terbukti: v108 -> CompileError), jadi dilewati.
if [ "$WO_VER" -ge 116 ]; then
  wasm-opt -Oz --all-features dist/pkg/synclutio_bg.wasm -o dist/pkg/synclutio_bg.opt.wasm && mv dist/pkg/synclutio_bg.opt.wasm dist/pkg/synclutio_bg.wasm
else
  echo "peringatan: wasm-opt >= 116 tidak ditemukan (ada: v$WO_VER); WASM tidak dioptimalkan lanjut" >&2
fi
cp index.html dist/index.html
cp -R static/. dist/
# Cap versi+waktu pada nama cache service worker: setiap build otomatis memperbarui shell yang di-cache.
APP_VER="$(awk -F'"' '/^version *=/{print $2; exit}' Cargo.toml)"
sed -i "s#^const V = .*#const V = 'synclutio-shell-v${APP_VER}-$(date +%s)';#" dist/sw.js
# Bila repo bukan "slr", ganti URL absolut kanonik (canonical, OG, sitemap, robots, 404) ke nama repo.
if [ -n "$REPO" ] && [ "$REPO" != "slr" ]; then
  sed -i "s#/slr/#/${REPO}/#g" dist/index.html dist/404.html dist/sitemap.xml dist/robots.txt
fi
ls -l dist/pkg
