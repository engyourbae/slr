//! Teks galat/notifikasi untuk pengguna (kata-kata sama dengan js/rtc.js lama). Murni.

/// `_explain(e)`: pesan untuk galat membuka peer. `ty` = `err.type` dari PeerJS.
pub fn explain(ty: Option<&str>) -> String {
    match ty {
        Some("timeout" | "network" | "server-error" | "socket-error") => {
            "Tidak bisa menjangkau server perkenalan. Periksa koneksi internet lalu coba lagi.".into()
        }
        Some("unavailable-id") => "Sesi ini masih terbuka di tab lain. Tutup tab itu lalu muat ulang.".into(),
        // baru di versi Rust: pustaka PeerJS (script defer) tidak termuat, mis. diblokir atau offline tanpa cache
        Some("no-peerjs") => "Pustaka perkenalan (PeerJS) gagal dimuat. Muat ulang halaman.".into(),
        Some(t) if !t.is_empty() => format!("Gagal memulai: {t}"),
        _ => "Gagal memulai: kesalahan tidak dikenal".into(),
    }
}

/// `_peerError`: None = ditangani di tempat lain (peer-unavailable), Some = tampilkan sebagai notifikasi.
pub fn peer_error(ty: Option<&str>) -> Option<String> {
    match ty {
        Some("peer-unavailable") => None,
        Some("network" | "socket-error" | "socket-closed" | "server-error") => {
            Some("Sambungan ke server perkenalan terganggu, mencoba lagi…".into())
        }
        Some(t) if !t.is_empty() => Some(format!("Gangguan: {t}")),
        _ => Some("Gangguan: tidak dikenal".into()),
    }
}

/// Notifikasi `iceStateChanged === 'failed'`.
pub fn ice_failed(strict: bool) -> &'static str {
    if strict {
        "Koneksi langsung gagal. Matikan \"Mode lokal ketat\" di Pengaturan atau pastikan satu WiFi."
    } else {
        "Koneksi langsung ke perangkat lain gagal. Pastikan keduanya satu WiFi."
    }
}

/// Notifikasi di host setelah mengeluarkan satu perangkat.
pub fn kicked_peer(name: Option<&str>) -> String {
    let n = name.filter(|s| !s.is_empty()).unwrap_or("Perangkat");
    format!("{n} dikeluarkan dari ruang")
}

/// Notifikasi saat sambungan siap tertutup.
pub fn link_closed(name: Option<&str>, left: bool) -> String {
    let n = name.filter(|s| !s.is_empty()).unwrap_or("Perangkat");
    if left {
        format!("{n} keluar dari ruang")
    } else {
        format!("{n} terputus")
    }
}

pub const NO_PEERS: &str = "Belum ada perangkat terhubung.";
pub const HOST_GONE: &str = "Host keluar. Perangkat yang sudah terhubung tetap bisa saling kirim.";
pub const HOST_NOT_BACK: &str = "Host belum kembali. Perangkat lain yang terhubung tetap bisa dipakai.";
pub const KICKED: &str = "Kamu dikeluarkan dari ruang oleh host.";
pub const DENIED: &str = "Host menolak permintaanmu.";
pub const HOST_CLOSED_EARLY: &str = "Host menutup sambungan sebelum menyetujui.";
pub const DIFF_WIFI: &str = "Perangkat ini tidak satu WiFi dengan host. Sambungkan ke WiFi yang sama lalu coba lagi.";
pub const JOIN_TIMEOUT: &str = "Ruang tidak ditemukan atau tidak terjangkau. Periksa kodenya.";
pub const JOIN_UNAVAILABLE: &str = "Kode ruang tidak ditemukan. Periksa lagi atau minta host membuat ruang baru.";
pub const CODE_FAILED: &str = "Gagal membuat kode ruang. Coba lagi.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts() {
        assert!(explain(Some("timeout")).starts_with("Tidak bisa menjangkau"));
        assert!(explain(Some("unavailable-id")).contains("tab lain"));
        assert_eq!(explain(Some("webrtc")), "Gagal memulai: webrtc");
        assert_eq!(explain(None), "Gagal memulai: kesalahan tidak dikenal");
        assert_eq!(peer_error(Some("peer-unavailable")), None);
        assert!(peer_error(Some("socket-closed")).unwrap().contains("terganggu"));
        assert_eq!(peer_error(Some("webrtc")).as_deref(), Some("Gangguan: webrtc"));
        assert_eq!(peer_error(None).as_deref(), Some("Gangguan: tidak dikenal"));
        assert_eq!(link_closed(Some("HP"), true), "HP keluar dari ruang");
        assert_eq!(link_closed(None, false), "Perangkat terputus");
        assert!(ice_failed(true).contains("Mode lokal ketat"));
        assert_eq!(kicked_peer(Some("HP")), "HP dikeluarkan dari ruang");
        assert_eq!(kicked_peer(None), "Perangkat dikeluarkan dari ruang");
    }
}
