//! Konfigurasi SyncLutio (padanan js/config.js). Signaling (hanya "perkenalan" dua perangkat) memakai
//! broker PeerJS publik. Isi file TIDAK melewati broker: file mengalir langsung antar-perangkat (WebRTC).

pub struct Signal {
    pub host: &'static str,
    pub port: u16,
    pub path: &'static str,
    pub secure: bool,
}

pub const SIGNAL: Signal = Signal { host: "0.peerjs.com", port: 443, path: "/", secure: true };
pub const STUN: [&str; 2] = ["stun:stun.l.google.com:19302", "stun:stun1.l.google.com:19302"];
/// Ukuran potongan kirim (64 KB).
pub const CHUNK: usize = 64 * 1024;
pub const MAX_TEXT: usize = 20_000;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Nama Cache Storage tempat Web Share Target menaruh file (dihapus saat keluar).
pub const SHARE_CACHE: &str = "synclutio-share";
/// File keluar hanya disimpan ke IndexedDB bila <= 100 MB.
pub const MAX_PERSIST_OUT: f64 = 100e6;
/// Lama intro sebelum elemennya dilepas dari DOM (ms sejak halaman mulai dimuat).
pub const INTRO_MS: f64 = 2900.0;
