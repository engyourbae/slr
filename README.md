<div align="center">

<img src="static/icons/icon-192.png" alt="Logo SyncLutio Rust" width="96" height="96">

# SyncLutio Rust

**Kirim file antar HP, tablet, laptop, dan iceboard secara langsung. Terenkripsi, tanpa akun, tanpa upload ke server.**

[![Versi](https://img.shields.io/badge/versi-2.2.2-ff5a1f)](#)
[![Lisensi](https://img.shields.io/badge/lisensi-MIT-101216)](LICENSE)
[![PWA](https://img.shields.io/badge/PWA-siap%20dipasang-101216)](#pasang-sebagai-aplikasi)
[![Rust](https://img.shields.io/badge/ditulis%20dengan-Rust%20%2B%20WebAssembly-ff5a1f)](#teknologi)

**[Buka aplikasi: engyourbae.github.io/slr](https://engyourbae.github.io/slr/)**

</div>

---

## Tentang

SyncLutio adalah aplikasi web untuk memindahkan file dan teks antar perangkat tanpa kabel, tanpa login, dan tanpa menitipkan file di server siapa pun. Satu perangkat membuat ruang, perangkat lain bergabung dengan scan QR atau mengetik kode enam karakter, lalu file langsung berpindah dari perangkat ke perangkat lewat WebRTC.

Cocok untuk memindahkan foto dari HP ke laptop, mengirim dokumen ke iceboard kelas, atau berbagi tautan antar tablet dalam satu ruangan.

## Fitur

**Sambungan**
- Buat ruang dengan kode 6 karakter dan QR, atau gabung lewat scan kamera maupun ketik kode.
- Mendukung banyak perangkat dalam satu ruang; semua anggota bisa saling kirim.
- Bisa dipakai di perangkat tanpa kamera, misalnya iceboard, cukup dengan mengetik kode.
- Tautan undangan bisa disalin atau dibagikan langsung dari aplikasi.

**Pengiriman**
- Kirim file dengan tarik dan lepas atau pilih dari penyimpanan.
- Kirim teks dan tautan (hingga 20.000 karakter), tautan otomatis bisa diklik.
- Pratinjau gambar, video, dan jenis file lain yang aman sebelum diunduh.
- Unduh semua file sekaligus dalam satu ZIP.
- Kecepatan dan progres terlihat untuk setiap pengiriman, dengan opsi membatalkan.

**Keamanan dan kendali**
- Data dienkripsi ujung ke ujung oleh WebRTC (DTLS).
- Kode verifikasi 6 digit untuk memastikan tidak ada pihak ketiga di tengah sambungan.
- Perangkat baru harus disetujui host sebelum bisa masuk, dan host bisa mengeluarkan perangkat kapan saja.
- Kode ruang acak dan dibuat baru setiap sesi.
- **Mode lokal ketat**: sambungan hanya di WiFi yang sama, tanpa server STUN. Perangkat di jaringan lain langsung dikembalikan ke menu dengan pesan yang jelas, tanpa menunggu lama.
- Tanpa akun, iklan, cookie, atau analitik. Riwayat sesi hanya ada di perangkatmu dan dihapus permanen saat kamu keluar.

**Kenyamanan**
- Sesi bertahan saat halaman dimuat ulang.
- Tema terang dan gelap mengikuti perangkat.
- Nama perangkat bisa diatur sendiri agar mudah dikenali di daftar.
- Penyimpanan membersihkan dirinya sendiri: riwayat sesi dihapus saat keluar, salinan lama dilepas otomatis bila ruang perangkat menipis (kirim dan terima file tidak pernah dibatasi), dan titipan menu Bagikan yang tidak dibuka hilang setelah 24 jam.
- Buka aplikasi cepat: shell tersimpan di perangkat sehingga tampil instan dan bisa dipakai offline; versi baru terpasang otomatis di latar belakang.
- Lencana pada tiap perangkat menunjukkan jenis sambungan (satu WiFi atau lewat internet).

## Pasang sebagai aplikasi

SyncLutio adalah Progressive Web App, jadi bisa dipasang tanpa toko aplikasi.

| Perangkat | Cara |
|---|---|
| Android, Windows, ChromeOS | Tekan tombol **Pasang** di pojok kanan atas aplikasi |
| iPhone dan iPad | Di Safari, ketuk **Bagikan**, lalu **Tambahkan ke Layar Utama** |

Setelah terpasang, aplikasi terbuka dari layar utama, bisa dimuat tanpa internet, dan di Android bisa menerima file langsung lewat menu **Bagikan** dari aplikasi lain.

## Cara pakai

1. **Perangkat pertama** membuka aplikasi dan memilih **Buat ruang baru**. Kode dan QR muncul.
2. **Perangkat lain** memilih **Gabung ke ruang**, lalu scan QR atau ketik kodenya.
3. Host menekan **Izinkan** setelah mencocokkan kode verifikasi di kedua layar.
4. Tarik file ke kotak kirim, atau tulis teks dan tautan. Penerima bisa melihat pratinjau lalu mengunduh.
5. Tekan **Keluar** setelah selesai. Sambungan ditutup dan seluruh riwayat dihapus dari perangkat.

## Privasi

File tidak pernah melewati server. Server perkenalan publik (PeerJS) hanya mempertemukan dua perangkat; ia melihat kode ruang dan alamat jaringan, tetapi tidak pernah melihat isi file. Rincian lengkap tersedia di dalam aplikasi lewat tautan **keamanan** di bagian bawah halaman.

## Teknologi

- **Rust** dan **WebAssembly** dengan kerangka [Leptos](https://leptos.dev) (client-side rendering)
- **WebRTC** untuk sambungan langsung antar perangkat, dengan [PeerJS](https://peerjs.com) sebagai perantara perkenalan
- **IndexedDB** untuk menyimpan sesi sementara di browser
- **Service Worker** untuk cache offline dan penerima menu Bagikan
- Pemindai QR [jsQR](https://github.com/cozmo/jsQR), pembuat QR crate `qrcode`

## Pengembangan

Prasyarat: Rust (stable) dengan target `wasm32-unknown-unknown`, `wasm-bindgen-cli` dengan versi yang sama dengan `Cargo.lock`, dan opsional binaryen 116 atau lebih baru untuk optimasi.

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version "$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/[^0-9.]/,"",$0); print; exit}' Cargo.lock)" --locked

scripts/build.sh                        # hasil statis ada di dist/
python3 -m http.server -d dist 8080     # buka http://localhost:8080
cargo test                              # tes native
node e2e/sweep-test.mjs                 # tes aturan kedaluwarsa titipan Bagikan
```

Kamera dan fitur PWA membutuhkan HTTPS atau `localhost`.

### Deploy ke GitHub Pages

Push ke cabang `main`. Workflow `.github/workflows/deploy.yml` akan menguji, membangun, dan menerbitkan otomatis. Aktifkan sekali di **Settings → Pages → Source: GitHub Actions**. Semua URL relatif, sehingga aplikasi berjalan di sub-path mana pun; URL kanonik, OG, sitemap, dan 404 disesuaikan oleh `scripts/build.sh` dengan nama repo.

## Struktur proyek

```
src/
  rtc/      sambungan WebRTC, ruang, pesan, transfer file
  ui/       tampilan, dialog, pengaturan, PWA
  store/    penyimpanan sesi (IndexedDB)
  qr/       pembuat dan pemindai QR
  util/     fungsi bantu
static/     CSS, font, ikon, service worker, manifest
docs/       arsitektur dan protokol
```

Penjelasan lebih dalam ada di `docs/ARCHITECTURE.md` dan `docs/PROTOKOL.md`.

## Kredit

Dibuat oleh **:** ([@engyourbae](https://github.com/engyourbae)).

Terima kasih kepada proyek sumber terbuka yang dipakai: Rust, Leptos, wasm-bindgen, qrcode (MIT / Apache-2.0), PeerJS (MIT), jsQR (Apache-2.0), serta font Plus Jakarta Sans, JetBrains Mono, dan Bricolage Grotesque (SIL Open Font License 1.1).

## Lisensi

Dirilis dengan [Lisensi MIT](LICENSE).
