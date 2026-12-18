//! Logika murni `Room` (tanpa web-sys) agar bisa dites native dengan `cargo test`.
//! Semua perilaku mengikuti `js/rtc.js` lama dan `docs/PROTOKOL.md`.
use super::is_guest_id;
use super::msg::{PeerInfo, Role};
use super::stats::Kind;
use super::REDIAL_HOST_STALE_MS;
use std::collections::HashMap;

/// Status siklus hidup `Room`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoomStatus {
    Idle,
    Connecting,
    Waiting,
    Online,
    Error,
    Closed,
}

impl RoomStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            RoomStatus::Idle => "idle",
            RoomStatus::Connecting => "connecting",
            RoomStatus::Waiting => "waiting",
            RoomStatus::Online => "online",
            RoomStatus::Error => "error",
            RoomStatus::Closed => "closed",
        }
    }
}

/// Asal koneksi `Link` (padanan `via`: `'host' | 'in' | 'out'`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Via {
    Host,
    In,
    Out,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemDir {
    In,
    Out,
}

impl ItemDir {
    pub fn as_str(self) -> &'static str {
        match self {
            ItemDir::In => "in",
            ItemDir::Out => "out",
        }
    }

    pub fn from_str_lossy(s: &str) -> ItemDir {
        if s == "out" { ItemDir::Out } else { ItemDir::In }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemKind {
    File,
    Text,
}

impl ItemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ItemKind::File => "file",
            ItemKind::Text => "text",
        }
    }

    pub fn from_str_lossy(s: &str) -> ItemKind {
        if s == "text" { ItemKind::Text } else { ItemKind::File }
    }
}

/// Entri perangkat siap yang dikirim ke UI (padanan elemen hasil `Room.devices()`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub kind: Option<Kind>,
    pub sas: Option<String>,
}

/// Masukan mentah untuk penomoran perangkat kembar.
#[derive(Clone, Debug)]
pub struct RawDevice {
    pub id: String,
    pub name: String,
    pub is_host: bool,
    pub kind: Option<Kind>,
    pub sas: Option<String>,
}

/// Bedakan nama perangkat kembar dengan akhiran ` 1`, ` 2`, ... (padanan `devices()` di js/rtc.js).
pub fn label_devices(entries: &[RawDevice]) -> Vec<Device> {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for e in entries {
        *count.entry(e.name.as_str()).or_insert(0) += 1;
    }
    let mut seen: HashMap<&str, usize> = HashMap::new();
    entries
        .iter()
        .map(|e| {
            let n = count.get(e.name.as_str()).copied().unwrap_or(0);
            let name = if n > 1 {
                let s = seen.entry(e.name.as_str()).or_insert(0);
                *s += 1;
                format!("{} {}", e.name, *s)
            } else {
                e.name.clone()
            };
            Device {
                id: e.id.clone(),
                name,
                role: if e.is_host { Role::Host } else { Role::Guest },
                kind: e.kind,
                sas: e.sas.clone(),
            }
        })
        .collect()
}

/// Cari label perangkat dari daftar `devices()`; fallback `"Perangkat"`.
pub fn name_from_devices(devs: &[Device], id: &str) -> String {
    devs.iter().find(|d| d.id == id).map(|d| d.name.clone()).unwrap_or_else(|| "Perangkat".into())
}

/// Host melewati dialog persetujuan bila opsi persetujuan mati atau id sudah pernah disetujui.
pub fn should_auto_admit(approve_enabled: bool, already_approved: bool) -> bool {
    !approve_enabled || already_approved
}

/// Host selalu langsung `_wire` koneksi masuk; tamu hanya bila pengirim ada di `known` (sisanya masuk `stray`).
pub fn should_accept_incoming(my_role: Option<Role>, known: bool) -> bool {
    matches!(my_role, Some(Role::Host)) || known
}

/// Saring `peers` pada pesan `welcome`: wajib berawalan id tamu dan bukan diri sendiri.
pub fn welcome_targets(my_id: &str, peers: &[PeerInfo]) -> Vec<PeerInfo> {
    peers.iter().filter(|p| is_guest_id(&p.id) && p.id != my_id).cloned().collect()
}

/// Tamu menyambung sesama tamu hanya bila `my_id > peer_id` (hindari dial ganda) dan belum ada link.
pub fn should_dial_peer(my_id: &str, peer_id: &str, has_link: bool) -> bool {
    !has_link && is_guest_id(peer_id) && my_id > peer_id
}

/// Padanan `!h || (!h.conn.open && Date.now() - h.joinedAt > 8000)` pada `_redial`.
pub fn host_needs_redial(link: Option<(bool, f64)>, now_ms: f64) -> bool {
    match link {
        None => true,
        Some((open, joined_at)) => !open && (now_ms - joined_at) > REDIAL_HOST_STALE_MS,
    }
}

/// Apakah loop `_redial` harus berhenti (sudah hancur, host keluar lewat `bye`, atau link host terbuka & siap).
pub fn should_stop_redial(destroyed: bool, host_gone: bool, host_open_and_ready: bool) -> bool {
    destroyed || host_gone || host_open_and_ready
}

/// Padanan `_targets(ids)`: tanpa filter (atau kosong) => semua link ready; dengan filter => irisan ready.
pub fn select_targets(ready_ids: &[String], filter: Option<&[String]>) -> Vec<String> {
    match filter {
        Some(ids) if !ids.is_empty() => ready_ids.iter().filter(|r| ids.iter().any(|x| x == *r)).cloned().collect(),
        _ => ready_ids.to_vec(),
    }
}

/// Label target di item keluar: nama satu perangkat bila tunggal, selain itu `"N perangkat"`.
pub fn target_peer_name(target_ids: &[String], devs: &[Device]) -> String {
    if target_ids.len() == 1 {
        name_from_devices(devs, &target_ids[0])
    } else {
        format!("{} perangkat", target_ids.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G1: &str = "synclutio-g-0000000000000001";
    const G2: &str = "synclutio-g-0000000000000002";
    const G3: &str = "synclutio-g-0000000000000003";

    #[test]
    fn duplicate_device_names_get_numbered() {
        let raw = vec![
            RawDevice { id: "h".into(), name: "HP".into(), is_host: true, kind: Some(Kind::Local), sas: Some("111 222".into()) },
            RawDevice { id: G1.into(), name: "Laptop".into(), is_host: false, kind: None, sas: None },
            RawDevice { id: G2.into(), name: "HP".into(), is_host: false, kind: Some(Kind::Direct), sas: None },
        ];
        let devs = label_devices(&raw);
        assert_eq!(devs[0].name, "HP 1");
        assert_eq!(devs[0].role, Role::Host);
        assert_eq!(devs[1].name, "Laptop");
        assert_eq!(devs[1].role, Role::Guest);
        assert_eq!(devs[2].name, "HP 2");
        assert_eq!(name_from_devices(&devs, G2), "HP 2");
        assert_eq!(name_from_devices(&devs, "missing"), "Perangkat");
    }

    #[test]
    fn gate_and_incoming_rules() {
        assert!(should_auto_admit(false, false));
        assert!(should_auto_admit(true, true));
        assert!(!should_auto_admit(true, false));

        assert!(should_accept_incoming(Some(Role::Host), false));
        assert!(should_accept_incoming(Some(Role::Guest), true));
        assert!(!should_accept_incoming(Some(Role::Guest), false));
        assert!(!should_accept_incoming(None, false));
    }

    #[test]
    fn welcome_and_redial_rules() {
        let peers = vec![
            PeerInfo { id: G1.into(), name: "A".into() },
            PeerInfo { id: G2.into(), name: "Self".into() },
            PeerInfo { id: "synclutio-ABC234".into(), name: "Host".into() },
            PeerInfo { id: G3.into(), name: "C".into() },
        ];
        let filtered = welcome_targets(G2, &peers);
        let ids: Vec<_> = filtered.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec![G1, G3]);

        assert!(should_dial_peer(G2, G1, false));
        assert!(!should_dial_peer(G1, G2, false));
        assert!(!should_dial_peer(G2, G1, true));
        assert!(!should_dial_peer(G2, "synclutio-ABC234", false));

        assert!(host_needs_redial(None, 10_000.0));
        assert!(!host_needs_redial(Some((true, 0.0)), 100_000.0));
        assert!(!host_needs_redial(Some((false, 2_000.0)), 10_000.0)); // tepat 8000 ms belum stale
        assert!(host_needs_redial(Some((false, 1_999.0)), 10_000.0));

        assert!(should_stop_redial(true, false, false));
        assert!(should_stop_redial(false, true, false));
        assert!(should_stop_redial(false, false, true));
        assert!(!should_stop_redial(false, false, false));
    }

    #[test]
    fn target_selection_and_labels() {
        let ready = vec![G1.to_string(), G2.to_string()];
        assert_eq!(select_targets(&ready, None), ready);
        assert_eq!(select_targets(&ready, Some(&[])), ready);
        assert_eq!(select_targets(&ready, Some(&[G2.into(), G3.into()])), vec![G2.to_string()]);

        let devs = vec![
            Device { id: G1.into(), name: "Tab".into(), role: Role::Guest, kind: None, sas: None },
            Device { id: G2.into(), name: "PC".into(), role: Role::Guest, kind: None, sas: None },
        ];
        assert_eq!(target_peer_name(&[G1.into()], &devs), "Tab");
        assert_eq!(target_peer_name(&[G1.into(), G2.into()], &devs), "2 perangkat");
        assert_eq!(target_peer_name(&["x".into()], &devs), "Perangkat");
    }

    #[test]
    fn status_and_dir_kind_strings() {
        assert_eq!(RoomStatus::Idle.as_str(), "idle");
        assert_eq!(RoomStatus::Waiting.as_str(), "waiting");
        assert_eq!(RoomStatus::Online.as_str(), "online");
        assert_eq!(ItemDir::from_str_lossy("out"), ItemDir::Out);
        assert_eq!(ItemDir::from_str_lossy("in"), ItemDir::In);
        assert_eq!(ItemDir::from_str_lossy("other"), ItemDir::In);
        assert_eq!(ItemKind::from_str_lossy("text"), ItemKind::Text);
        assert_eq!(ItemKind::from_str_lossy("file"), ItemKind::File);
    }
}
