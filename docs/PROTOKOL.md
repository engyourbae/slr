# Kontrak protokol SyncLutio (diturunkan dari js/rtc.js lama; WAJIB identik di versi Rust)

Versi Rust boleh berbicara dengan versi JS lama dan sebaliknya. Jangan ubah nama pesan, field, atau awalan id.

## Signaling (PeerJS, opsi (a): muat static/js/vendor/peerjs.min.js lewat wasm-bindgen extern)
- Broker: `0.peerjs.com:443`, path `/`, secure. `new Peer(id, {host, port, path, secure, config:{iceServers}, debug:0})`.
- ICE: tanpa mode ketat = `stun:stun.l.google.com:19302`, `stun:stun1.l.google.com:19302`; mode ketat = `[]`.
- Id host = `synclutio-` + KODE (6 huruf dari alfabet `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`).
- Id tamu = `synclutio-g-` + 8 byte acak heksadesimal (16 karakter).
- `peer.connect(id, {serialization:'raw', reliable:true})` -> DataChannel. Pesan kontrol = string JSON; data file = ArrayBuffer.
- Timeout buka peer 12 dtk (`{type:'timeout'}`); `unavailable-id` pada host baru => coba kode lain (maks 6x);
  pada resume => ulangi tiap 1,5 dtk sampai 25x. `disconnected` => `reconnect()` setelah 1,5 dtk.
- Tamu: timeout 20 dtk sampai `open`, `peer-unavailable` => "Kode ruang tidak ditemukan...".

## Pesan JSON (`t` = jenis)
| t | arah | field |
|---|---|---|
| hello | dua arah, segera setelah open | `v:1, name, role:'host'|'guest'` (hanya diterima sekali per link) |
| welcome | host -> tamu baru | `peers:[{id,name}] (maks 30), host:<nama host>` |
| denied | host -> tamu | - |
| kick | host -> tamu | - (tamu mengirim `bye` ke perangkat lain, lalu keluar; host menghapusnya dari known/approved) |
| joined | host -> tamu lama | `id, name` (id harus diawali `synclutio-g-`) |
| bye | siapa saja saat keluar | - (penerima: `left=true`, hapus dari known/approved; bila dari host => `hostGone`) |
| file | pengirim -> penerima | `id (<=40 char), name, size, mime` |
| end | pengirim | `id` |
| cancel | pengirim | `id` |
| abort | penerima | `id` (minta pengirim berhenti) |
| text | pengirim | `id, text (maks 20000)` |
Data biner: potongan 64 KB (`CHUNK=65536`), backpressure: tunggu `bufferedAmount <= 1 MiB`, set `bufferedAmountLowThreshold = 256 KiB`, tunggu event `bufferedamountlow` / `close` / timeout 1500 ms.
Penerima menolak bila total byte > `size` (kirim `abort`, status "Data melebihi ukuran yang dijanjikan") dan bila `got != size` saat `end` ("Ukuran tidak cocok"). `size==0` langsung selesai tanpa chunk.

## Alur gabung (mesh)
1. Tamu membuka peer, `connect(host)`, kirim `hello`. Host (role host, via 'in') memanggil `gate`:
   - jika `approve` mati ATAU id ada di `approved` => `admit` langsung (tanpa dialog);
   - selain itu tunggu SAS (`sasP`) lalu emit `request{id,name,sas,approve,deny}` ke UI.
2. `admit`: `approved.set(id,name)`; kirim `joined` ke semua link ready lain; kirim `welcome{peers, host}` ke tamu; tandai ready.
3. Tamu menerima `welcome`: status `online`, untuk tiap peer di `peers` => `known.set` + `_dial(id)` (hanya dial bila id sendiri > ... lihat `_redial`).
4. Tamu hanya menerima koneksi masuk dari id yang ada di `known`; yang belum dikenal ditahan di `stray` (buffer data, 10 dtk) sampai `joined` datang lalu `_adopt`.
5. Perangkat yang sudah `bye` dihapus dari `approved` => harus minta izin lagi.

## Resume setelah refresh (sessionStorage `sl.room`, JSON)
`{v:1, role, code, id, name, known:[[id,name]...], approved:[[id,name]...], hostGone}`; valid bila role host|guest, kode `^[A-Z2-9]{6}$`
dan (host atau id tamu diawali `synclutio-g-`). Disimpan tiap 3 dtk + tiap perubahan peers. Buka ulang id yang SAMA (host: `synclutio-`+kode).
Tamu `_redial`: tiap 5 dtk (maks 60x) dial host bila belum terhubung; setelah 2 percobaan dial juga sesama tamu (`peer.id > id`) agar tidak dobel.

## SAS (kode verifikasi 6 digit)
`fp(sdp)` = grup 1 dari `a=fingerprint:\S+\s+([0-9A-Fa-f:]+)` (HURUF BESAR). Ambil dari `localDescription.sdp` dan `remoteDescription.sdp`
(coba 8x, jeda 250 ms). `[x,y] = sort([a,b])`; `h = SHA-256(utf8(x + '|' + y))`; `n = ((h[0]<<16)|(h[1]<<8)|h[2]) % 1_000_000`;
tampil `ddd ddd` (nol di depan). Harus sama persis dengan JS lama agar lintas-versi cocok.

## Jenis sambungan (getStats)
Ambil pasangan kandidat terpilih (transport.selectedCandidatePairId, atau candidate-pair succeeded+nominated/selected). `relay` jika salah satu relay;
`local` jika keduanya host/prflx; selain itu `direct`. Label: local=`SATU WIFI`, direct=`LANGSUNG`, relay=`RELAY`, belum=`MENGUKUR…`. Probe: 600 ms lalu ulang 900 ms sampai 4x.

## Item riwayat
id masuk = `<linkId>:<msgId>`; id keluar = `rid(8)`. File keluar <= 100 MB disimpan di IDB (`persist` hanya saat state `done`). Status: queue, active, done, partial, error, cancel.
Kecepatan: EMA 0,6/0,4 tiap >= 400 ms. Render dibatch lewat `requestAnimationFrame` (dirty-set).

## Catatan implementasi Rust (4A)
- Urutan field JSON pada pesan keluar tidak dijaga (serde_json mengurutkan abjad); penerima membaca per-nama, jadi aman lintas versi.
- `welcome.peers`: JS memotong 30 entri PERTAMA lebih dulu, baru menyaring id tamu; Rust sama (dites).
- `hello`: role selain "host" dianggap "guest". `text.id` yang hilang menjadi "undefined" (seperti `String(undefined)`).
- Regex fingerprint tidak berjangkar baris: `a=fingerprint:x\r\na=...` menghasilkan "A". Dipertahankan agar SAS lintas-versi tetap sama.
