//! Inti WebRTC SyncLutio (padanan js/rtc.js). BAGIAN 4A + 4B: fondasi + `Room` lengkap.
//!
//! * `msg`         pesan kontrol JSON (parse/serialisasi persis PROTOKOL.md), murni
//! * `sas`         kode verifikasi 6 digit dari sidik jari DTLS (SubtleCrypto)
//! * `stats`       jenis sambungan dari getStats (SATU WIFI / LANGSUNG / RELAY), murni + pembaca
//! * `snapshot`    snapshot sesi untuk resume (sessionStorage `sl.room`), murni
//! * `xfer`        mesin status transfer: kecepatan EMA, settle, validasi terima, murni
//! * `notice`      teks galat/notifikasi untuk pengguna, murni
//! * `peerjs`      binding extern PeerJS + `Subs` (pelepasan listener) + `open_peer`
//! * `chan`        backpressure DataChannel (`drain`)
//! * `once`        jembatan Promise satu-kali untuk closure
//! * `room_logic`  logika murni `Room` (penomoran perangkat kembar, gate, welcome/redial, target), murni
//! * `room`        kelas `Room` (host/join/resume/exit/leave, mesh, gerbang, kirim/terima, teks, batal, restore)
pub mod chan;
pub mod msg;
pub mod notice;
pub mod once;
pub mod peerjs;
pub mod room;
pub mod room_logic;
pub mod sas;
pub mod snapshot;
pub mod stats;
pub mod xfer;

#[cfg(feature = "selftest")]
pub mod room_selftest;
#[cfg(feature = "selftest")]
pub mod selftest;

pub use room::{Device, Item, ItemDir, ItemKind, JoinRequest, Room, RoomOpts, RoomStatus, SasEvent, Via};

/// Awalan id PeerJS host: `synclutio-` + KODE.
pub const P_HOST: &str = "synclutio-";
/// Awalan id PeerJS tamu: `synclutio-g-` + 16 heksadesimal.
pub const P_GUEST: &str = "synclutio-g-";

/// Batas waktu / percobaan (angka sama dengan js/rtc.js lama).
pub const OPEN_TIMEOUT_MS: i32 = 12_000;
pub const JOIN_TIMEOUT_MS: i32 = 20_000;
/// Mode lokal ketat: host sudah ditemukan tetapi saluran data belum terbuka sesudah selang ini = beda WiFi.
pub const STRICT_CONNECT_MS: i32 = 8_000;
pub const HOST_CODE_TRIES: usize = 6;
pub const RESUME_TRIES: usize = 25;
pub const RETRY_MS: i32 = 1_500;
pub const RECONNECT_MS: i32 = 1_500;
pub const REDIAL_MS: i32 = 5_000;
pub const REDIAL_MAX: usize = 60;
pub const REDIAL_PEERS_AFTER: usize = 2;
pub const REDIAL_HOST_STALE_MS: f64 = 8_000.0;
pub const STRAY_MS: i32 = 10_000;
pub const SAS_TRIES: usize = 8;
pub const SAS_GAP_MS: i32 = 250;
pub const PROBE_FIRST_MS: i32 = 600;
pub const PROBE_NEXT_MS: i32 = 900;
pub const PROBE_MAX: usize = 4;
pub const BYE_FLUSH_MS: i32 = 250;
pub const MAX_WELCOME_PEERS: usize = 30;

pub fn host_id(code: &str) -> String {
    format!("{P_HOST}{code}")
}

pub fn is_guest_id(id: &str) -> bool {
    id.starts_with(P_GUEST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids() {
        assert_eq!(host_id("ABC234"), "synclutio-ABC234");
        assert!(is_guest_id("synclutio-g-0123456789abcdef"));
        // id host TIDAK boleh dianggap id tamu (awalan `synclutio-` saja tidak cukup)
        assert!(!is_guest_id("synclutio-ABC234"));
    }
}
