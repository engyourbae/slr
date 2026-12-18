# PROGRESS

## Bagian 1 (tahap 1 sampai 3) — selesai

| Tahap | Isi | Bukti yang SUDAH dijalankan |
|---|---|---|
| 1 | scaffold, CSS apa adanya, shell UI Leptos 1:1, CSP `'wasm-unsafe-eval'`, build statis, CI deploy | `cargo build --release --target wasm32-unknown-unknown` sukses; `scripts/build.sh` sukses (WASM 313 KB, ±119 KB gzip, setelah wasm-opt v121); WASM dijalankan di jsdom: 98 id lama semuanya ada, struktur DOM 13 blok (header, footer, 3 view, 6 dialog, toasts, skeleton) identik node-per-node, teks identik |
| 2 | util (fmt, sanitasi nama/label, MIME allowlist, deteksi perangkat+ikon, kode ruang, acak, storage JSON, tema, timer, dom/toast) | `cargo test`: 29 tes unit + 5 tes diferensial yang membandingkan dengan fungsi ASLI js/util.js lama (fixture dari `scripts/gen_fixtures.mjs`) — semua lulus; di jsdom: tema gelap tersimpan `sl.theme="dark"` dan meta theme-color berubah |
| 3 | IndexedDB (meta/blobs, skema lama), ZIP store + CRC32 sendiri, QR buat (SVG) + scan (BarcodeDetector/jsQR) | ZIP: arsip dibuka `unzip -t` dan hasil ekstrak sama byte-per-byte (file kosong, 3 MB biner, nama kembar, nama UTF-8); QR: pola finder dan versi dites; di jsdom: QR SVG tampil dan Buat ruang → Keluar menghapus tampilan |

## Bagian 2 (4A, 4B, 5A, 5B, 6, 7) — semua kode selesai

| Bagian | Isi | Status |
|---|---|---|
| **4A** | fondasi `src/rtc/`: pesan protokol, SAS, getStats, snapshot, state transfer murni, binding PeerJS, backpressure | **selesai & teruji** (di bawah) |
| **4B** | `Room` (`src/rtc/room.rs`, `room_logic.rs` murni, `room_selftest.rs`, `e2e/room-selftest.mjs`) | **kode selesai; BELUM dikompilasi/dites di host ini** |
| **5A** | `src/ui/room.rs` bagian 1 + `room_pure.rs`: perangkat, target, dirty-set + rAF, kirim file/teks, tempel Ctrl+V/clipboard, drop folder rekursif, kamera | **kode selesai; BELUM dikompilasi/dites di host ini** |
| **5B** | `src/ui/room.rs` bagian 2: preview semua tipe aman, unduh, ZIP, bersihkan, dialog persetujuan host, layar tunggu tamu (SAS), QR scan; **hapus `src/ui/stage1.rs`** | **kode selesai; BELUM dikompilasi/dites di host ini** |
| **6** | resume + keluar + purge: snapshot 3 dtk, `resume_session` + `restore` IDB di `ui::boot`, cabang IDB yatim, dialog keluar ("unduh dulu" + ZIP/teks), `bye`, hapus IDB/sessionStorage/Cache `synclutio-share`/URL blob/wake lock | **kode selesai; BELUM dikompilasi/dites di host ini** |
| **7** | `src/ui/pwa.rs`: SW `sw.js`, `manifest`, Web Share Target `readShared`, wake lock + `visibilitychange` + `beforeunload`, dialog pasang kustom (`beforeinstallprompt` + iOS, hanya beranda), `#join=`/`hashchange`, + `e2e/app-e2e.mjs` | **kode selesai; BELUM dikompilasi/dites di host ini** |

### Bagian 4A — bukti yang SUDAH dijalankan sebelumnya
Toolchain: rustc/cargo 1.100.1 + `rust-std-wasm32` + wasm-bindgen-cli 0.2.130 + binaryen 121.

| Bukti | Hasil |
|---|---|
| `cargo test` (native) | lib 65 tes (29 lama + 36 baru), `diff_js` 5, `diff_rtc` 3, `static_files` 4 — semua lulus |
| `diff_rtc` (diferensial) | `fingerprint`+SAS dan `kind_of` cocok terhadap `sasOf`/`linkKind` asli dari `js/rtc.js` lama |
| `cargo check --target wasm32-unknown-unknown` (+ `--features selftest`) | lolos |
| `cargo build --release --target wasm32-unknown-unknown` + `scripts/build.sh` | lolos; WASM 314.203 B (±119 KB gzip; sebelum `Room` tersambung ke UI) |
| `e2e/smoke-jsdom.mjs` | DOM tetap 1:1 dengan index.html lama setelah penambahan tag PeerJS |
| `e2e/rtc-selftest.mjs` (Chromium nyata, PeerServer lokal, 2x lari) | 8/8 lulus: hello, 25 MiB FNV-1a identik, SAS sama, backpressure <= 1 MiB + 1 chunk, `link_kind=local` |

### Isi zip gabungan delta `synclutio-bagian2-4B-7.zip`
Hanya berkas baru/berubah sejak `SyncLutio--main` (yang sudah memuat 4A). **Saat menggabungkan, HAPUS `src/ui/stage1.rs`!**
- Bagian 4B: `src/rtc/mod.rs`, `src/rtc/room_logic.rs`, `src/rtc/room.rs`, `src/rtc/room_selftest.rs`, `e2e/room-selftest.mjs`
- Bagian 5A + 5B + 6 + 7: `src/ui/room_pure.rs`, `src/ui/room.rs`, `src/ui/pwa.rs`, `src/ui/state.rs`, `src/ui/mod.rs`, `e2e/app-e2e.mjs`, `PROGRESS.md`
- Tidak diubah: `Cargo.toml`, `Cargo.lock`, `index.html`, `static/css/app.css`, `static/sw.js`, `static/manifest.webmanifest`, `src/ui/shell.rs`, dan seluruh modul Bagian 1 & 4A lainnya.

### Status verifikasi 4B sampai 7 (jujur)
Lingkungan pembuatan Bagian 4B–7 tidak memiliki `cargo`/`rustc`, `rust-std-wasm32`, `node`/`npm`, WSL distro, maupun Chromium/Playwright (hanya Windows PowerShell). Karena itu **BELUM dijalankan**:
1. `cargo check`
2. `cargo check --target wasm32-unknown-unknown` dan `cargo check --target wasm32-unknown-unknown --features selftest`
3. `cargo test` (termasuk tes unit baru di `src/rtc/room_logic.rs` dan `src/ui/room_pure.rs`)
4. `cargo build --release --target wasm32-unknown-unknown` dan `scripts/build.sh` (termasuk ukuran WASM akhir)
5. `node e2e/smoke-jsdom.mjs dist ../SyncLutio-main/index.html` (catatan: tes klik `#btn-host` lama di `smoke-jsdom.mjs` akan membuka `#view-wait` bukan `#view-room` karena sekarang benar-benar membuka PeerJS!)
6. `scripts/build-selftest.sh && node e2e/room-selftest.mjs` (3 halaman Chromium, PeerServer lokal, 6 file 0 B..25 MiB SHA-256, mesh, `bye`)
7. `node e2e/app-e2e.mjs` dan `E2E_LIVE=1 node e2e/app-e2e.mjs` (Playwright terhadap `dist/` produksi)

Yang **sudah** dilakukan: audit statis manual (borrow `RefCell`/`RefMut`, `.dup()` vs `.clone()` pada `DataConnection`, 0 `unwrap()`/`expect()` di jalur runtime, 0 `unsafe`, 0 `set_attribute("style")`, tanpa tambahan crate/fitur `web-sys`, keseimbangan kurung `{}`, `()`, `[]`).

### Catatan teknis & langkah penggabungan
```bash
rm -f src/ui/stage1.rs
unzip -o synclutio-bagian2-4B-7.zip -d <folder-repo>/
```
- `Cargo.toml` dan `Cargo.lock` tidak perlu diubah (API `drag`/`clipboard`/`wakeLock`/`serviceWorker`/`beforeinstallprompt`/`matchMedia`/`caches.open`/`File` ctor diakses lewat `js_sys::Reflect` agar tetap ramping dan tidak menambah fitur `web-sys`).
- `static/sw.js` dan `static/manifest.webmanifest` dari Bagian 1 sudah sesuai daftar shell (`pkg/synclutio.js`, `pkg/synclutio_bg.wasm`, `js/vendor/peerjs.min.js`).
- `smoke-jsdom.mjs` baris 59–62 sebelumnya menguji stub `stage1.rs` (yang langsung membuka `#view-room` tanpa jaringan); setelah `stage1.rs` dihapus, perilaku itu digantikan oleh `e2e/app-e2e.mjs` dan `e2e/room-selftest.mjs`.
- GitHub Actions `deploy.yml` dan pengujian lintas-browser (Firefox/Safari) belum pernah dijalankan.
