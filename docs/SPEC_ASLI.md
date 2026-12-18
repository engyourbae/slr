# Permintaan asli pemilik proyek (disalin apa adanya; sumber kebenaran untuk Bagian 2)

Kamu adalah engineer Rust/WASM senior. Porting proyek web+PWA "SyncLutio" (HTML/CSS/JS vanilla, tanpa build step) ke Rust, dengan FITUR, PERILAKU, dan TAMPILAN identik. Kode sumber (zip) saya lampirkan. Baca SEMUA file dulu sebelum menulis apa pun, lalu buat rencana singkat dan konfirmasi hal yang ambigu sebelum menulis kode.

## Tujuan
Aplikasi kirim file antar HP/tablet/laptop/iceboard lewat WebRTC DataChannel, dengan QR atau kode ruang 6 karakter. Di-host statis di GitHub Pages (https://engyourbae.github.io/SyncLutio/), tanpa server milik sendiri.

## Stack target
- Rust -> WebAssembly (target wasm32-unknown-unknown), build dengan Trunk atau wasm-bindgen + wasm-pack.
- UI: Leptos (CSR) atau Yew. Pilih salah satu, jelaskan alasannya dalam 2 kalimat.
- Akses API browser lewat web-sys / js-sys / wasm-bindgen-futures. Jangan pakai crate yang butuh OS native.
- Output build harus statis dan bisa di-deploy ke GitHub Pages di sub-path /SyncLutio/ (set base path dengan benar). Sertakan GitHub Actions deploy.

## Wajib dipertahankan 1:1
1. Transport: WebRTC DataChannel (RtcPeerConnection lewat web-sys), mesh antar perangkat, host menerima tamu dan memperkenalkan tamu satu sama lain. Chunk 64 KB dengan backpressure (bufferedAmount + bufferedAmountLowThreshold).
2. Signaling: aplikasi lama memakai PeerJS (broker publik 0.peerjs.com). Pilih dan jelaskan: (a) tetap memuat peerjs.min.js lewat wasm-bindgen extern (paling aman, protokol sama), atau (b) implementasi ulang protokol signaling PeerJS lewat WebSocket. Default ke (a) kecuali ada alasan kuat.
3. Persetujuan host: tamu masuk harus disetujui host. Perangkat yang sudah keluar (pesan "bye") harus minta izin lagi.
4. Kode verifikasi 6 digit (SAS): SHA-256 dari fingerprint DTLS lokal+remote (diurutkan, dari SDP), lewat SubtleCrypto. Tampil di dialog persetujuan, layar tunggu tamu, dan di bawah tiap perangkat.
5. Badge jenis sambungan (SATU WIFI / LANGSUNG / RELAY) dari getStats. Opsi "Mode lokal ketat" (tanpa STUN).
6. Sesi bertahan saat refresh: snapshot di sessionStorage (peran, kode, id, nama, known, approved), buka ulang PeerJS id yang sama dengan retry saat id masih dipakai, tamu menyambung ulang ke host otomatis, tamu yang sudah disetujui masuk tanpa izin ulang.
7. Riwayat tahan refresh lewat IndexedDB (store meta dan blobs, file keluar hanya disimpan jika <=100 MB).
8. Keluar: dialog kustom (Keluar/Batal), peringatan jika ada file belum diunduh ("unduh dulu"), kirim pesan bye, lalu HAPUS PERMANEN: IndexedDB, sessionStorage, Cache Storage "synclutio-share", DOM/URL blob, wake lock. Bersihkan juga sisa IDB yatim saat startup bila tidak ada sesi.
9. Fitur file: kirim banyak file, kirim ke satu perangkat tertentu atau semua, tempel gambar (Ctrl+V), kamera/foto, kirim teks dan tautan, preview (gambar/video/audio/PDF/teks), unduh, "Unduh semua" sebagai ZIP (store-only, tulis builder ZIP sendiri di Rust beserta CRC32), batalkan transfer, hapus item, bersihkan riwayat. File kosong dan file besar (25 MB+) harus identik byte-per-byte (sha256).
10. Keamanan: sanitasi nama file masuk, MIME hanya dari allowlist, preview hanya untuk tipe aman. CSP ketat: tanpa inline script/style (WASM butuh 'wasm-unsafe-eval' di script-src, tambahkan dan jelaskan). Tidak boleh set atribut style inline; gunakan class atau CSSOM.
11. Scan QR dari kamera (BarcodeDetector bila ada, fallback jsQR lewat extern) dan pembuatan QR (port qrcode generator atau pakai crate qrcode, hasil SVG).
12. PWA: manifest, service worker (ditulis dalam JS tipis, boleh tetap JS karena SW tidak bisa dijalankan dari WASM dengan nyaman), Web Share Target (Android, simpan file ke Cache "synclutio-share"), strategi jaringan-dulu dengan fallback cache, wake lock saat transfer.
13. Dialog pasang kustom: tangkap beforeinstallprompt, tampilkan sheet sendiri, panggil prompt() setelah konfirmasi; cabang petunjuk untuk iOS ("Bagikan -> Tambah ke Layar Utama"). Tombol Pasang hanya di beranda.
14. Tema terang (utama) dan gelap, disimpan di localStorage, diterapkan sinkron sebelum cat pertama (skrip kecil di <head>, tanpa flash).
15. Intro animasi (logo, nama, "TERENKRIPSI · LANGSUNG · TANPA AKUN"), tampil setiap buka halaman kecuali saat refresh di dalam ruang. Animasi SELALU aktif, jangan hormati prefers-reduced-motion.
16. Skeleton loading di semua keadaan memuat. Toast di TENGAH layar (maks 3). Accordion eksklusif (buka satu, yang lain menutup) dengan animasi grid-template-rows.
17. Deteksi perangkat dan nama otomatis (termasuk tablet: iPad/iPadOS-as-Mac, Android tanpa "Mobile") dan ikon HP/tablet/laptop/iceboard.
18. Meta tag SEO/OG/Twitter, JSON-LD, robots.txt, sitemap.xml, 404.html, ikon: salin apa adanya.

## Tampilan
- CSS: salin css/app.css APA ADANYA (jangan ditulis ulang, jangan pakai framework CSS). Struktur DOM, class, dan id di Rust harus menghasilkan HTML yang sama dengan index.html lama, sehingga tampilan pixel-identik terang dan gelap, di mobile dan desktop.
- Font self-hosted tetap: Plus Jakarta Sans dan JetBrains Mono.

## Aturan kerja
- Kerjakan bertahap per modul: (1) scaffold + CSS + shell UI statis, (2) util/tema/penyimpanan, (3) IndexedDB + ZIP + QR, (4) rtc + signaling + SAS, (5) UI ruang + transfer + preview, (6) resume + keluar + purge, (7) PWA + install + share target. Berhenti di tiap tahap dan tunjukkan hasil.
- Struktur folder rapi (src/ dibagi modul: rtc, store, zip, qr, sas, ui/…), error handling eksplisit (tanpa unwrap di jalur runtime), tanpa unsafe kecuali terpaksa.
- Beri kode LENGKAP per file dengan path tepat. Jangan kirim ulang file yang tidak berubah.
- Untuk tiap fitur di daftar di atas, tulis tes (wasm-bindgen-test atau Playwright e2e) yang membuktikan fiturnya jalan: kirim 6 file (termasuk kosong dan 25 MB) lalu cek sha256, refresh tamu/host tetap di ruang, keluar menghapus semua sisa, SAS sama di kedua ujung.
- Jujur: jika ada hal yang tidak bisa 1:1 di Rust/WASM (misalnya service worker, skrip tema sinkron, atau library WebRTC), katakan di awal dan sebutkan solusi serta konsekuensinya. Jangan klaim sudah teruji bila belum dijalankan.
- Ukuran WASM dioptimalkan (opt-level="z", lto, wasm-opt) dan waktu muat awal tidak boleh lebih lambat dari versi JS secara kasat mata (intro/skeleton tetap tampil saat WASM dimuat).

Tambahan dari pemilik: versi Rust harus DOMINAN Rust. Repo baru bernama `synclutio-`. Dikerjakan dalam 2 bagian; zip Bagian 1 memuat prompt lanjutan.
