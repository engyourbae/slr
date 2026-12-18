# Arsitektur (Bagian 1)

**Leptos 0.6 CSR dipilih** karena merender DOM nyata tanpa virtual DOM (struktur/class/id bisa dijaga 1:1 dengan CSS lama) dan WASM-nya lebih kecil dari Yew;
reaktivitas halus cukup untuk routing layar dan tab, sedangkan daftar transfer berfrekuensi tinggi diperbarui imperatif (dirty-set + rAF) seperti aslinya.

```
index.html            head SEO/OG/CSP (+'wasm-unsafe-eval'), sprite SVG, #intro, #preboot (header+skeleton), jsqr, js/boot.js
static/js/theme.js    SINKRON di <head>: tema + kelas no-intro (harus JS: berjalan sebelum cat pertama, WASM belum ada)
static/js/boot.js     memuat pkg/synclutio.js (tanpa inline script, patuh CSP)
static/sw.js          service worker (tetap JS)
src/lib.rs            #[wasm_bindgen(start)] -> ui::mount()
src/ui/shell.rs       DIHASILKAN dari index.html lama (scripts/gen_shell.py), lalu diedit tangan; DOM 1:1
src/ui/{state,acc,dialogs,settings,intro,stage1}.rs
src/util/*            fmt, text(sanitasi), mime(allowlist), device, code, rand, storage, theme, timer, dom
src/store/idb.rs      IndexedDB synclutio-session v1 (meta, blobs)
src/zip.rs            ZIP store + CRC32 sendiri
src/qr/{make,scanner}.rs
```
Alur muat: HTML + CSS -> intro & skeleton tampil -> modulepreload/preload WASM -> `init()` -> Leptos mount -> `#preboot` dilepas + `html.app-ready`.

## Hal yang TIDAK bisa/tidak dibuat 1:1 (jujur)
1. `theme.js` dan `sw.js` tetap JavaScript (alasan di atas).
2. `jsqr.js` dan nanti `peerjs.min.js` adalah library JS pihak ketiga yang dipanggil dari Rust lewat extern.
3. `qrcode` crate dan `qrcode.js` lama sama-sama memilih mask terbaik, tetapi pola modul QR bisa berbeda sedikit; keduanya QR valid.
4. Rust `{:.1}` membulatkan tie ke genap, JS `toFixed` ke atas: bisa beda 0,01 pada nilai tie persis (sangat jarang). Diuji diferensial pada 20 nilai, cocok.
5. Pembungkus listener memakai `Closure::forget` untuk listener seumur aplikasi; listener dinamis harus memakai `dom::on_scoped`.
6. Hack build: `[build-dependencies] syn` agar leptos_macro 0.6 bisa dikompilasi dengan crates.io terbaru (lihat Cargo.toml).

## Tambahan Bagian 4A: `src/rtc/`
```
rtc/mod.rs       konstanta (P_HOST, P_GUEST, timeout/percobaan sama dengan rtc.js), host_id(), is_guest_id()
rtc/msg.rs       Msg + parse()/to_json(): semantik String()/Number()/trim JS ditiru; MURNI
rtc/sas.rs       fingerprint(), sas_input(), sas_from_digest() murni; sas_of(pc) memakai SubtleCrypto
rtc/stats.rs     Rec + kind_of() murni (diferensial vs linkKind asli); link_kind(pc) membaca getStats
rtc/snapshot.rs  Snapshot (sl.room): from_json()/to_json()/is_valid() murni
rtc/xfer.rs      State, Speed (EMA), settle(), Incoming (validasi byte), next_range(): murni
rtc/notice.rs    teks galat/notifikasi
rtc/peerjs.rs    extern Peer/DataConnection, Subs (off sebelum drop), open_peer(), connect_raw(), tx(), wait_open()
rtc/chan.rs      drain(dc): backpressure 1 MiB / 256 KiB / 1500 ms
rtc/once.rs      Once: jembatan Promise untuk closure (tanpa crate futures)
rtc/selftest.rs  fitur `selftest` saja: uji dua-peer untuk e2e/rtc-selftest.mjs
```
Aturan: logika yang bisa murni TETAP murni (dites native, diferensial bila ada padanan JS); web-sys hanya di tepi (`sas_of`, `link_kind`, `drain`, `peerjs`).
Listener PeerJS selalu lewat `Subs` (bukan `Closure::forget`) agar tidak bocor dan tidak dipanggil setelah dibuang.
