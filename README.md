# SyncLutio- (Rust/WASM)

Port SyncLutio ke Rust (Leptos 0.6 CSR → WebAssembly). Kirim file HP/tablet/laptop/iceboard lewat WebRTC, QR atau kode ruang 6 karakter.
**Status: BAGIAN 1 dari 2 selesai** (lihat `PROGRESS.md`). Sambungan antar perangkat belum aktif sampai Bagian 2.

## Build & jalankan
```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version "$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/[^0-9.]/,"",$0); print; exit}' Cargo.lock)" --locked
# opsional tapi disarankan: binaryen >= 116 (wasm-opt)
scripts/build.sh                 # hasil statis di dist/
python3 -m http.server -d dist 8080   # buka http://localhost:8080 (kamera/PWA butuh HTTPS atau localhost)
cargo test                       # tes native: util, ZIP (dicocokkan dengan `unzip`), QR, diferensial terhadap JS lama
```
Deploy: push ke `main`; `.github/workflows/deploy.yml` membangun dan memublikasikan ke GitHub Pages. Semua URL relatif, jadi sub-path
`/synclutio-/` (atau `/SyncLutio/`) otomatis benar; URL kanonik/OG/sitemap/404 ditulis ulang oleh `scripts/build.sh` sesuai nama repo.
Aktifkan Settings → Pages → Source: GitHub Actions.

## Struktur
Lihat `docs/ARCHITECTURE.md`. Prompt untuk melanjutkan: **`PROMPT_BAGIAN_2.md`**. Kontrak protokol: `docs/PROTOKOL.md`.
