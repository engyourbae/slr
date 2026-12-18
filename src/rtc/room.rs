//! Inti ruang P2P mesh SyncLutio (padanan kelas `Room` di `js/rtc.js`).
//!
//! Aturan penting:
//! * Tidak pernah menahan borrow `RefCell` saat memanggil callback UI, metode PeerJS (`send`/`close`/`destroy`),
//!   atau `drop(Subs)` agar re-entrancy dari UI tidak pernah memicu panic `BorrowMutError`.
//! * Semua listener PeerJS dipegang `Subs` (`off` sebelum closure dibebaskan).
//! * Chunk masuk disimpan sebagai `Vec<ArrayBuffer>` (salinan handle JS saja, tanpa menyalin byte ke heap Rust)
//!   lalu disusun menjadi `Blob` saat `end`.
//! * Tidak ada `unwrap()`/`expect()` di jalur runtime dan tanpa `unsafe`.
pub use super::room_logic::{Device, ItemDir, ItemKind, RoomStatus, Via};

use super::chan::drain;
use super::msg::{self, js_trim, truncate_utf16, utf16_len, Msg, PeerInfo, Role};
use super::once::Once;
use super::peerjs::{connect_raw, open_peer_at, tx, DataConnection, Peer, PeerErr, Subs};
use super::room_logic::{
    host_needs_redial, label_devices, name_from_devices, select_targets, should_accept_incoming,
    should_auto_admit, should_dial_peer, should_stop_redial, target_peer_name, welcome_targets,
    RawDevice,
};
use super::sas::sas_of;
use super::snapshot::Snapshot;
use super::stats::{link_kind, probe_delay_ms, Kind};
use super::xfer::{
    incoming_id, next_range, outgoing_bytes, progress, settle, Chunk, Incoming, Speed, State,
    ERR_CANCEL, ERR_CANCEL_BY_SENDER, ERR_INTERRUPTED, ERR_LINK_LOST, ERR_LINK_REPLACED,
    ERR_OVERSIZE,
};
use super::{
    host_id, is_guest_id, notice, BYE_FLUSH_MS, HOST_CODE_TRIES, JOIN_TIMEOUT_MS, P_GUEST, STRICT_CONNECT_MS,
    RECONNECT_MS, REDIAL_MAX, REDIAL_MS, REDIAL_PEERS_AFTER, RESUME_TRIES, STRAY_MS,
};
use crate::config::{CHUNK, MAX_TEXT, SIGNAL};
use crate::store::{Meta, Stored};
use crate::util::code::gen_code;
use crate::util::mime::classify;
use crate::util::rand::rid;
use crate::util::text::{clean_label, clean_name};
use crate::util::timer::{after_ms, now_ms, perf_now, sleep};
use js_sys::{Array, ArrayBuffer};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{Blob, BlobPropertyBag, File, Url};

/// Opsi pembuatan `Room`.
#[derive(Clone, Copy, Debug)]
pub struct RoomOpts {
    pub strict: bool,
    pub approve: bool,
}

impl Default for RoomOpts {
    fn default() -> Self {
        Self { strict: false, approve: true }
    }
}

/// Konfigurasi broker PeerJS (default: `config::SIGNAL`). Dapat dioverride untuk pengujian lokal.
#[derive(Clone, Debug)]
struct SignalCfg {
    host: String,
    port: u16,
    path: String,
    secure: bool,
}

impl Default for SignalCfg {
    fn default() -> Self {
        Self {
            host: SIGNAL.host.to_string(),
            port: SIGNAL.port,
            path: SIGNAL.path.to_string(),
            secure: SIGNAL.secure,
        }
    }
}

/// Permintaan masuk untuk UI dialog persetujuan host.
#[derive(Clone)]
pub struct JoinRequest {
    pub id: String,
    pub name: String,
    pub sas: Option<String>,
    approve: Rc<dyn Fn()>,
    deny: Rc<dyn Fn()>,
}

impl JoinRequest {
    pub fn approve(&self) {
        (self.approve)();
    }

    pub fn deny(&self) {
        (self.deny)();
    }
}

/// Perubahan SAS pada salah satu koneksi (dipakai layar tunggu tamu).
#[derive(Clone, Debug)]
pub struct SasEvent {
    pub id: String,
    pub is_host: bool,
    pub sas: Option<String>,
}

/// Snapshot item riwayat yang dikirim ke callback UI dan dipakai `ui/room.rs`.
#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub mid: Option<String>,
    pub dir: ItemDir,
    pub kind: ItemKind,
    pub name: String,
    pub size: f64,
    pub mime: String,
    pub file_type: String,
    pub from: Option<String>,
    pub peer_name: String,
    pub targets: Vec<String>,
    pub sent: HashMap<String, f64>,
    pub done: HashSet<String>,
    pub failed: HashSet<String>,
    pub cancelled: bool,
    pub state: State,
    pub progress: f64,
    pub bytes: f64,
    pub speed: f64,
    speed_calc: Speed,
    pub error: Option<String>,
    pub blob: Option<Blob>,
    pub file: Option<Blob>,
    pub text: Option<String>,
    pub at: f64,
    pub ended_at: Option<f64>,
    pub saved: bool,
    pub persisted: bool,
}

impl Item {
    /// Blob isi file (`file` untuk kirim, `blob` untuk terima).
    pub fn blob_ref(&self) -> Option<&Blob> {
        match self.dir {
            ItemDir::Out => self.file.as_ref(),
            ItemDir::In => self.blob.as_ref(),
        }
    }

    /// Konversi ke `Meta` IndexedDB (`store::save`).
    pub fn to_meta(&self) -> Meta {
        Meta {
            id: self.id.clone(),
            dir: self.dir.as_str().to_string(),
            kind: self.kind.as_str().to_string(),
            name: self.name.clone(),
            size: self.size,
            mime: (!self.mime.is_empty()).then(|| self.mime.clone()),
            type_: (!self.file_type.is_empty()).then(|| self.file_type.clone()),
            peer_name: (!self.peer_name.is_empty()).then(|| self.peer_name.clone()),
            at: self.at,
            text: self.text.clone(),
            saved: self.saved,
        }
    }
}

struct Link {
    seq: u64,
    id: String,
    conn: DataConnection,
    subs: Option<Subs>,
    name: Option<String>,
    role: Option<Role>,
    ready: bool,
    via: Via,
    is_host: bool,
    opened: Once,
    sas: Option<String>,
    sas_once: Once,
    kind: Option<Kind>,
    probing: bool,
    abort: HashSet<String>,
    send_queue: VecDeque<String>,
    pumping: bool,
    in_item_id: Option<String>,
    in_mid: Option<String>,
    in_acc: Option<Incoming>,
    in_parts: Vec<ArrayBuffer>,
    joined_at: f64,
    replaced: bool,
    left: bool,
}

impl Link {
    fn clear_incoming(&mut self) -> Option<String> {
        self.in_mid = None;
        self.in_acc = None;
        self.in_parts.clear();
        self.in_item_id.take()
    }
}

struct Stray {
    seq: u64,
    conn: DataConnection,
    subs: Option<Subs>,
    buf: Vec<JsValue>,
}

#[derive(Default)]
struct Callbacks {
    status: Vec<Rc<dyn Fn(RoomStatus, Option<String>)>>,
    peers: Vec<Rc<dyn Fn()>>,
    item: Vec<Rc<dyn Fn(&Item, bool)>>,
    removed: Vec<Rc<dyn Fn(&str)>>,
    notice: Vec<Rc<dyn Fn(&str)>>,
    request: Vec<Rc<dyn Fn(JoinRequest)>>,
    sas: Vec<Rc<dyn Fn(SasEvent)>>,
    gone: Vec<Rc<dyn Fn(&str)>>,
}

struct Inner {
    me_id: Option<String>,
    me_name: String,
    strict: bool,
    approve: bool,
    signal: SignalCfg,
    role: Option<Role>,
    code: Option<String>,
    status: RoomStatus,
    peer: Option<Peer>,
    peer_subs: Option<Subs>,
    links: HashMap<String, Link>,
    link_order: Vec<String>,
    known: HashMap<String, String>,
    known_order: Vec<String>,
    approved: HashMap<String, String>,
    approved_order: Vec<String>,
    stray: HashMap<String, Stray>,
    items: HashMap<String, Item>,
    item_order: Vec<String>,
    urls: HashMap<String, String>,
    host_link_seq: Option<u64>,
    host_gone: bool,
    destroyed: bool,
    redialing: bool,
    join_wait: Option<u64>,
    next_seq: u64,
    cbs: Callbacks,
}

impl Inner {
    fn next_seq(&mut self) -> u64 {
        self.next_seq = self.next_seq.wrapping_add(1);
        self.next_seq
    }

    fn set_known(&mut self, id: String, name: String) {
        if !self.known.contains_key(&id) {
            self.known_order.push(id.clone());
        }
        self.known.insert(id, name);
    }

    fn del_known(&mut self, id: &str) {
        if self.known.remove(id).is_some() {
            self.known_order.retain(|x| x != id);
        }
    }

    fn set_approved(&mut self, id: String, name: String) {
        if !self.approved.contains_key(&id) {
            self.approved_order.push(id.clone());
        }
        self.approved.insert(id, name);
    }

    fn del_approved(&mut self, id: &str) {
        if self.approved.remove(id).is_some() {
            self.approved_order.retain(|x| x != id);
        }
    }

    fn put_item(&mut self, it: Item) {
        if !self.items.contains_key(&it.id) {
            self.item_order.push(it.id.clone());
        }
        self.items.insert(it.id.clone(), it);
    }

    fn ready_devices(&self) -> Vec<Device> {
        let raw: Vec<RawDevice> = self
            .link_order
            .iter()
            .filter_map(|id| self.links.get(id))
            .filter_map(|l| {
                if !l.ready {
                    return None;
                }
                let name = l.name.as_deref().filter(|s| !s.is_empty())?;
                Some(RawDevice {
                    id: l.id.clone(),
                    name: name.to_string(),
                    is_host: l.is_host,
                    kind: l.kind,
                    sas: l.sas.clone(),
                })
            })
            .collect();
        label_devices(&raw)
    }

    fn ready_ids(&self) -> Vec<String> {
        self.link_order
            .iter()
            .filter_map(|id| self.links.get(id))
            .filter(|l| l.ready)
            .map(|l| l.id.clone())
            .collect()
    }

    fn is_current(&self, id: &str, seq: u64) -> bool {
        !self.destroyed && self.links.get(id).map(|l| l.seq) == Some(seq)
    }
}

/// Ruang P2P SyncLutio. `Clone` murah (berbagi state lewat `Rc<RefCell<..>>`).
#[derive(Clone)]
pub struct Room(Rc<RefCell<Inner>>);

impl Room {
    pub fn new(name: &str, opts: RoomOpts) -> Room {
        Room(Rc::new(RefCell::new(Inner {
            me_id: None,
            me_name: clean_label(name, "Perangkat"),
            strict: opts.strict,
            approve: opts.approve,
            signal: SignalCfg::default(),
            role: None,
            code: None,
            status: RoomStatus::Idle,
            peer: None,
            peer_subs: None,
            links: HashMap::new(),
            link_order: Vec::new(),
            known: HashMap::new(),
            known_order: Vec::new(),
            approved: HashMap::new(),
            approved_order: Vec::new(),
            stray: HashMap::new(),
            items: HashMap::new(),
            item_order: Vec::new(),
            urls: HashMap::new(),
            host_link_seq: None,
            host_gone: false,
            destroyed: false,
            redialing: false,
            join_wait: None,
            next_seq: 0,
            cbs: Callbacks::default(),
        })))
    }

    /// Arahkan signaling ke PeerServer lain (dipakai `selftest` / e2e lokal).
    pub fn use_signal(&self, host: &str, port: u16, path: &str, secure: bool) -> Room {
        self.0.borrow_mut().signal = SignalCfg {
            host: host.to_string(),
            port,
            path: path.to_string(),
            secure,
        };
        self.clone()
    }

    /* ---------- registrasi callback ---------- */

    pub fn on_status(&self, f: impl Fn(RoomStatus, Option<String>) + 'static) {
        self.0.borrow_mut().cbs.status.push(Rc::new(f));
    }

    pub fn on_peers(&self, f: impl Fn() + 'static) {
        self.0.borrow_mut().cbs.peers.push(Rc::new(f));
    }

    pub fn on_item(&self, f: impl Fn(&Item, bool) + 'static) {
        self.0.borrow_mut().cbs.item.push(Rc::new(f));
    }

    pub fn on_removed(&self, f: impl Fn(&str) + 'static) {
        self.0.borrow_mut().cbs.removed.push(Rc::new(f));
    }

    pub fn on_notice(&self, f: impl Fn(&str) + 'static) {
        self.0.borrow_mut().cbs.notice.push(Rc::new(f));
    }

    pub fn on_request(&self, f: impl Fn(JoinRequest) + 'static) {
        self.0.borrow_mut().cbs.request.push(Rc::new(f));
    }

    pub fn on_sas(&self, f: impl Fn(SasEvent) + 'static) {
        self.0.borrow_mut().cbs.sas.push(Rc::new(f));
    }

    pub fn on_gone(&self, f: impl Fn(&str) + 'static) {
        self.0.borrow_mut().cbs.gone.push(Rc::new(f));
    }

    /* ---------- emit (selalu tanpa borrow aktif) ---------- */

    fn set_status(&self, s: RoomStatus, info: Option<String>) {
        let cbs = {
            let mut st = self.0.borrow_mut();
            st.status = s;
            st.cbs.status.clone()
        };
        for cb in cbs {
            cb(s, info.clone());
        }
    }

    fn emit_peers(&self) {
        let cbs = self.0.borrow().cbs.peers.clone();
        for cb in cbs {
            cb();
        }
    }

    fn emit_item(&self, it: &Item, created: bool) {
        let cbs = self.0.borrow().cbs.item.clone();
        for cb in cbs {
            cb(it, created);
        }
    }

    fn emit_removed(&self, id: &str) {
        let cbs = self.0.borrow().cbs.removed.clone();
        for cb in cbs {
            cb(id);
        }
    }

    fn emit_notice(&self, msg: &str) {
        let cbs = self.0.borrow().cbs.notice.clone();
        for cb in cbs {
            cb(msg);
        }
    }

    fn emit_request(&self, req: JoinRequest) {
        let cbs = self.0.borrow().cbs.request.clone();
        for cb in cbs {
            cb(req.clone());
        }
    }

    fn emit_sas(&self, ev: SasEvent) {
        let cbs = self.0.borrow().cbs.sas.clone();
        for cb in cbs {
            cb(ev.clone());
        }
    }

    fn emit_gone(&self, id: &str) {
        let cbs = self.0.borrow().cbs.gone.clone();
        for cb in cbs {
            cb(id);
        }
    }

    /* ---------- getter untuk UI & tes ---------- */

    pub fn status(&self) -> RoomStatus {
        self.0.borrow().status
    }

    pub fn role(&self) -> Option<Role> {
        self.0.borrow().role
    }

    pub fn code(&self) -> Option<String> {
        self.0.borrow().code.clone()
    }

    pub fn peer_id(&self) -> Option<String> {
        let st = self.0.borrow();
        st.peer.as_ref().and_then(|p| p.id()).or_else(|| st.me_id.clone())
    }

    pub fn me_name(&self) -> String {
        self.0.borrow().me_name.clone()
    }

    pub fn strict(&self) -> bool {
        self.0.borrow().strict
    }

    pub fn host_gone(&self) -> bool {
        self.0.borrow().host_gone
    }

    pub fn destroyed(&self) -> bool {
        self.0.borrow().destroyed
    }

    pub fn link_is_ready(&self, id: &str) -> bool {
        self.0.borrow().links.get(id).map(|l| l.ready).unwrap_or(false)
    }

    pub fn devices(&self) -> Vec<Device> {
        self.0.borrow().ready_devices()
    }

    pub fn name_of(&self, id: &str) -> String {
        name_from_devices(&self.devices(), id)
    }

    pub fn known_ids(&self) -> Vec<String> {
        self.0.borrow().known_order.clone()
    }

    pub fn approved_ids(&self) -> Vec<String> {
        self.0.borrow().approved_order.clone()
    }

    pub fn has_approved(&self, id: &str) -> bool {
        self.0.borrow().approved.contains_key(id)
    }

    pub fn item(&self, id: &str) -> Option<Item> {
        self.0.borrow().items.get(id).cloned()
    }

    pub fn items(&self) -> Vec<Item> {
        let st = self.0.borrow();
        st.item_order.iter().filter_map(|id| st.items.get(id).cloned()).collect()
    }

    pub fn blob_of(&self, id: &str) -> Option<Blob> {
        self.0.borrow().items.get(id).and_then(|it| it.blob_ref().cloned())
    }

    /// Blob URL untuk preview/unduh: dibuat sekali, dicabut saat `remove(id)` atau `leave()`.
    pub fn url_for(&self, id: &str) -> Option<String> {
        let blob = {
            let st = self.0.borrow();
            if let Some(u) = st.urls.get(id) {
                return Some(u.clone());
            }
            st.items.get(id).and_then(|it| it.blob_ref().cloned())?
        };
        let url = Url::create_object_url_with_blob(&blob).ok()?;
        let mut st = self.0.borrow_mut();
        if !st.items.contains_key(id) {
            drop(st);
            let _ = Url::revoke_object_url(&url);
            return None;
        }
        if let Some(existing) = st.urls.get(id).cloned() {
            drop(st);
            let _ = Url::revoke_object_url(&url);
            return Some(existing);
        }
        st.urls.insert(id.to_string(), url.clone());
        Some(url)
    }

    pub fn mark_saved(&self, id: &str) {
        if let Some(it) = self.0.borrow_mut().items.get_mut(id) {
            it.saved = true;
        }
    }

    /// Tandai item sudah disimpan ke IDB. Mengembalikan `true` jika baru ditandai kali ini.
    pub fn mark_persisted(&self, id: &str) -> bool {
        if let Some(it) = self.0.borrow_mut().items.get_mut(id) {
            if it.persisted {
                return false;
            }
            it.persisted = true;
            true
        } else {
            false
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let st = self.0.borrow();
        let pairs = |order: &[String], map: &HashMap<String, String>| {
            order.iter().filter_map(|i| map.get(i).map(|n| (i.clone(), n.clone()))).collect()
        };
        let id = st.peer.as_ref().and_then(|p| p.id()).or_else(|| st.me_id.clone()).unwrap_or_default();
        Snapshot {
            role: st.role.map(|r| r.as_str().to_string()).unwrap_or_default(),
            code: st.code.clone().unwrap_or_default(),
            id,
            name: st.me_name.clone(),
            known: pairs(&st.known_order, &st.known),
            approved: pairs(&st.approved_order, &st.approved),
            host_gone: st.host_gone,
        }
    }

    /* ---------- membuka peer & siklus hidup ---------- */

    fn peer_handle(&self) -> Option<Peer> {
        self.0.borrow().peer.as_ref().map(|p| p.dup())
    }

    async fn open_peer_bound(&self, id: &str) -> Result<(), PeerErr> {
        let (strict, sig) = {
            let st = self.0.borrow();
            (st.strict, st.signal.clone())
        };
        let (peer, mut subs) = open_peer_at(id, strict, &sig.host, sig.port, &sig.path, sig.secure).await?;
        if self.destroyed() {
            drop(subs);
            let _ = peer.destroy();
            return Err(PeerErr::of("destroyed"));
        }
        {
            let r = self.clone();
            subs.peer(&peer, "connection", move |c| {
                r.incoming(c.unchecked_into());
            });
        }
        {
            let r = self.clone();
            subs.peer(&peer, "disconnected", move |_| {
                if r.destroyed() {
                    return;
                }
                let r2 = r.clone();
                after_ms(RECONNECT_MS, move || {
                    if r2.destroyed() {
                        return;
                    }
                    if let Some(p) = r2.peer_handle() {
                        if p.disconnected() && !p.destroyed() {
                            let _ = p.reconnect();
                        }
                    }
                });
            });
        }
        {
            let r = self.clone();
            subs.peer(&peer, "error", move |e| {
                let err = PeerErr::from_js(&e);
                r.peer_error(err.ty.as_deref());
            });
        }
        let old_peer_subs = {
            let mut st = self.0.borrow_mut();
            if st.destroyed {
                Some((Some(subs), Some(peer)))
            } else {
                st.me_id = peer.id().or_else(|| Some(id.to_string()));
                st.peer = Some(peer);
                let prev = st.peer_subs.replace(subs);
                prev.map(|ps| (Some(ps), None))
            }
        };
        if let Some((ps, p)) = old_peer_subs {
            drop(ps);
            if let Some(p) = p {
                let _ = p.destroy();
                return Err(PeerErr::of("destroyed"));
            }
        }
        Ok(())
    }

    async fn open_retry(&self, id: &str, tries: usize) -> Result<(), PeerErr> {
        let mut i = 0usize;
        loop {
            match self.open_peer_bound(id).await {
                Ok(()) => return Ok(()),
                Err(e) => {
                    if e.ty.as_deref() == Some("unavailable-id") && i < tries && !self.destroyed() {
                        i += 1;
                        sleep(super::RETRY_MS).await;
                        continue;
                    }
                    return Err(e);
                }
            }
        }
    }

    fn peer_error(&self, ty: Option<&str>) {
        if ty == Some("peer-unavailable") {
            let fail = {
                let mut st = self.0.borrow_mut();
                if st.join_wait.take().is_some() {
                    !st.destroyed && st.status != RoomStatus::Online
                } else {
                    false
                }
            };
            if fail {
                self.set_status(RoomStatus::Error, Some(notice::JOIN_UNAVAILABLE.into()));
                self.leave(true);
            }
            return;
        }
        if let Some(msg) = notice::peer_error(ty) {
            self.emit_notice(&msg);
        }
    }

    /// Buka ruang baru sebagai host (maks 6 percobaan kode bila `unavailable-id`).
    pub async fn host(&self) -> Result<String, PeerErr> {
        self.0.borrow_mut().role = Some(Role::Host);
        self.set_status(RoomStatus::Connecting, None);
        for _ in 0..HOST_CODE_TRIES {
            if self.destroyed() {
                return Err(PeerErr::of("destroyed"));
            }
            let code = match gen_code() {
                Ok(c) => c,
                Err(_) => {
                    self.set_status(RoomStatus::Error, Some(notice::CODE_FAILED.into()));
                    return Err(PeerErr::of("code"));
                }
            };
            match self.open_peer_bound(&host_id(&code)).await {
                Ok(()) => {
                    self.0.borrow_mut().code = Some(code.clone());
                    self.set_status(RoomStatus::Online, None);
                    return Ok(code);
                }
                Err(e) if e.ty.as_deref() == Some("unavailable-id") => continue,
                Err(e) => {
                    if !self.destroyed() {
                        self.set_status(RoomStatus::Error, Some(e.explain()));
                    }
                    return Err(e);
                }
            }
        }
        if !self.destroyed() {
            self.set_status(RoomStatus::Error, Some(notice::CODE_FAILED.into()));
        }
        Err(PeerErr::of("code"))
    }

    /// Gabung ruang sebagai tamu dengan kode 6 karakter.
    pub async fn join(&self, code: &str) -> Result<(), PeerErr> {
        {
            let mut st = self.0.borrow_mut();
            st.role = Some(Role::Guest);
            st.code = Some(code.to_string());
        }
        self.set_status(RoomStatus::Connecting, None);
        let suffix = match rid(8) {
            Ok(s) => s,
            Err(_) => {
                let err = PeerErr::of("crypto");
                self.set_status(RoomStatus::Error, Some(err.explain()));
                return Err(err);
            }
        };
        if let Err(e) = self.open_peer_bound(&format!("{P_GUEST}{suffix}")).await {
            if !self.destroyed() {
                self.set_status(RoomStatus::Error, Some(e.explain()));
            }
            return Err(e);
        }
        if self.destroyed() {
            return Err(PeerErr::of("destroyed"));
        }
        let token = {
            let mut st = self.0.borrow_mut();
            let t = st.next_seq();
            st.join_wait = Some(t);
            t
        };
        if self.dial_host().is_none() {
            self.0.borrow_mut().join_wait = None;
            if !self.destroyed() {
                self.set_status(RoomStatus::Error, Some(notice::JOIN_TIMEOUT.into()));
                self.leave(true);
            }
            return Err(PeerErr::of("disconnected"));
        }
        // Mode lokal ketat: host ditemukan tetapi saluran data tak kunjung terbuka = beda WiFi, langsung keluar ke menu.
        if self.strict() {
            let r = self.clone();
            after_ms(STRICT_CONNECT_MS, move || {
                let fail = {
                    let mut st = r.0.borrow_mut();
                    if st.join_wait == Some(token) {
                        st.join_wait = None;
                        !st.destroyed && st.status != RoomStatus::Online
                    } else {
                        false
                    }
                };
                if fail {
                    r.set_status(RoomStatus::Error, Some(notice::DIFF_WIFI.into()));
                    r.leave(true);
                }
            });
        }
        let r = self.clone();
        after_ms(JOIN_TIMEOUT_MS, move || {
            let fail = {
                let mut st = r.0.borrow_mut();
                if st.join_wait == Some(token) {
                    st.join_wait = None;
                    !st.destroyed && st.status != RoomStatus::Online
                } else {
                    false
                }
            };
            if fail {
                r.set_status(RoomStatus::Error, Some(notice::JOIN_TIMEOUT.into()));
                r.leave(true);
            }
        });
        Ok(())
    }

    /// Lanjutkan sesi dari snapshot `sessionStorage` setelah refresh.
    pub async fn resume(&self, snap: &Snapshot) -> Result<(), PeerErr> {
        let role = if snap.role == "host" { Role::Host } else { Role::Guest };
        {
            let mut st = self.0.borrow_mut();
            st.role = Some(role);
            st.code = Some(snap.code.clone());
            st.host_gone = snap.host_gone;
            for (i, n) in &snap.known {
                if is_guest_id(i) {
                    st.set_known(i.clone(), clean_label(n, "Perangkat"));
                }
            }
            for (i, n) in &snap.approved {
                if is_guest_id(i) {
                    st.set_approved(i.clone(), clean_label(n, "Perangkat"));
                }
            }
        }
        self.set_status(RoomStatus::Connecting, None);
        let id = if role == Role::Host { host_id(&snap.code) } else { snap.id.clone() };
        if let Err(e) = self.open_retry(&id, RESUME_TRIES).await {
            if !self.destroyed() {
                self.set_status(RoomStatus::Error, Some(e.explain()));
            }
            return Err(e);
        }
        if self.destroyed() {
            return Err(PeerErr::of("destroyed"));
        }
        self.set_status(RoomStatus::Online, None);
        if role == Role::Guest {
            self.redial();
        }
        Ok(())
    }

    /// Tamu yang belum online dan sambungan ke host gagal (ICE failed): keluar paksa ke menu. `true` bila ditangani.
    fn fail_wrong_wifi(&self, seq: u64) -> bool {
        let hit = {
            let mut st = self.0.borrow_mut();
            let hit = !st.destroyed && st.host_link_seq == Some(seq) && st.status != RoomStatus::Online;
            if hit {
                st.join_wait = None;
            }
            hit
        };
        if hit {
            // ditunda satu putaran agar langganan event tidak dilepas saat callback-nya masih berjalan
            let r = self.clone();
            spawn_local(async move {
                sleep(0).await;
                r.set_status(RoomStatus::Error, Some(notice::DIFF_WIFI.into()));
                r.leave(true);
            });
        }
        hit
    }

    fn dial_host(&self) -> Option<u64> {
        let (peer, code) = {
            let st = self.0.borrow();
            (st.peer.as_ref()?.dup(), st.code.clone()?)
        };
        let target = host_id(&code);
        let conn = connect_raw(&peer, &target)?;
        let seq = self.wire(conn, Via::Host);
        let mut st = self.0.borrow_mut();
        let mut matched = false;
        if let Some(l) = st.links.get_mut(&target) {
            if l.seq == seq {
                l.is_host = true;
                matched = true;
            }
        }
        if matched {
            st.host_link_seq = Some(seq);
        }
        Some(seq)
    }

    fn dial(&self, id: &str, name: &str) -> Option<u64> {
        let peer = {
            let st = self.0.borrow();
            if let Some(ex) = st.links.get(id) {
                if ex.conn.open() {
                    return Some(ex.seq);
                }
            }
            st.peer.as_ref()?.dup()
        };
        let conn = connect_raw(&peer, id)?;
        let seq = self.wire(conn, Via::Out);
        if let Some(l) = self.0.borrow_mut().links.get_mut(id) {
            if l.seq == seq {
                l.name = Some(name.to_string());
            }
        }
        Some(seq)
    }

    /// Tamu: sambung ulang ke host (dan ke sesama tamu setelah 2 percobaan bila host belum kembali).
    fn redial(&self) {
        {
            let mut st = self.0.borrow_mut();
            if st.redialing || st.role != Some(Role::Guest) || st.destroyed {
                return;
            }
            st.redialing = true;
        }
        let r = self.clone();
        spawn_local(async move {
            let mut n = 0usize;
            loop {
                let (stop, need_host, peers_to_dial, expired) = {
                    let mut st = r.0.borrow_mut();
                    let code = st.code.clone().unwrap_or_default();
                    let h_info = st.links.get(&host_id(&code)).map(|l| (l.conn.open(), l.ready, l.joined_at));
                    let h_ok = h_info.map(|(open, ready, _)| open && ready).unwrap_or(false);
                    if should_stop_redial(st.destroyed, st.host_gone, h_ok) {
                        st.redialing = false;
                        (true, false, Vec::new(), false)
                    } else {
                        let need_host = host_needs_redial(h_info.map(|(open, _, at)| (open, at)), now_ms());
                        let mut peers_to_dial = Vec::new();
                        if n >= REDIAL_PEERS_AFTER {
                            let my_id = st.peer.as_ref().and_then(|p| p.id()).or_else(|| st.me_id.clone()).unwrap_or_default();
                            for id in &st.known_order {
                                if should_dial_peer(&my_id, id, st.links.contains_key(id)) {
                                    if let Some(name) = st.known.get(id) {
                                        peers_to_dial.push((id.clone(), name.clone()));
                                    }
                                }
                            }
                        }
                        let expired = n >= REDIAL_MAX;
                        if expired {
                            st.redialing = false;
                        }
                        (false, need_host, peers_to_dial, expired)
                    }
                };
                if stop {
                    return;
                }
                if need_host {
                    r.dial_host();
                }
                for (id, name) in peers_to_dial {
                    r.dial(&id, &name);
                }
                if expired {
                    r.emit_notice(notice::HOST_NOT_BACK);
                    return;
                }
                n += 1;
                sleep(REDIAL_MS).await;
            }
        });
    }

    /// Keluar sungguhan: kirim `bye` ke semua perangkat siap, tunggu 250 ms, lalu `leave(true)`.
    pub async fn exit(&self) {
        let conns: Vec<DataConnection> = {
            let st = self.0.borrow();
            st.links.values().filter(|l| l.ready).map(|l| l.conn.dup()).collect()
        };
        for c in conns {
            tx(&c, &Msg::Bye);
        }
        sleep(BYE_FLUSH_MS).await;
        self.leave(true);
    }

    /// Putus semua koneksi dan bersihkan memori. `silent = true` tidak memicu event status `closed`.
    pub fn leave(&self, silent: bool) {
        let (peer_subs, peer, links, strays, urls) = {
            let mut st = self.0.borrow_mut();
            st.destroyed = true;
            st.redialing = false;
            st.join_wait = None;
            st.host_link_seq = None;
            let peer_subs = st.peer_subs.take();
            let peer = st.peer.take();
            let mut links = Vec::with_capacity(st.links.len());
            for (_, mut l) in st.links.drain() {
                l.replaced = true;
                l.clear_incoming();
                links.push((l.subs.take(), l.conn, l.opened, l.sas_once));
            }
            st.link_order.clear();
            let mut strays = Vec::with_capacity(st.stray.len());
            for (_, mut s) in st.stray.drain() {
                s.buf.clear();
                strays.push((s.subs.take(), s.conn));
            }
            let urls: Vec<String> = st.urls.drain().map(|(_, u)| u).collect();
            for it in st.items.values_mut() {
                it.blob = None;
                it.file = None;
            }
            st.items.clear();
            st.item_order.clear();
            st.known.clear();
            st.known_order.clear();
            st.approved.clear();
            st.approved_order.clear();
            (peer_subs, peer, links, strays, urls)
        };
        drop(peer_subs);
        for (s, c, opened, sas_once) in links {
            opened.resolve(&JsValue::FALSE);
            sas_once.resolve(&JsValue::NULL);
            drop(s);
            let _ = c.close();
        }
        for (s, c) in strays {
            drop(s);
            let _ = c.close();
        }
        if let Some(p) = peer {
            let _ = p.destroy();
        }
        for u in urls {
            let _ = Url::revoke_object_url(&u);
        }
        if !silent {
            self.set_status(RoomStatus::Closed, None);
        }
    }

    /// Pulihkan riwayat dari IndexedDB (dipanggil setelah refresh sebelum/saat resume).
    pub fn restore(&self, list: Vec<Stored>) {
        for s in list {
            let m = s.meta;
            let dir = ItemDir::from_str_lossy(&m.dir);
            let kind = ItemKind::from_str_lossy(&m.kind);
            let (blob, file) = match (kind, dir) {
                (ItemKind::File, ItemDir::Out) => (None, s.blob),
                (ItemKind::File, ItemDir::In) => (s.blob, None),
                (ItemKind::Text, _) => (None, None),
            };
            let it = Item {
                id: m.id,
                mid: None,
                dir,
                kind,
                name: m.name,
                size: m.size,
                mime: m.mime.unwrap_or_default(),
                file_type: m.type_.unwrap_or_default(),
                from: None,
                peer_name: m.peer_name.unwrap_or_default(),
                targets: Vec::new(),
                sent: HashMap::new(),
                done: HashSet::new(),
                failed: HashSet::new(),
                cancelled: false,
                state: State::Done,
                progress: 1.0,
                bytes: m.size,
                speed: 0.0,
                speed_calc: Speed::default(),
                error: None,
                blob,
                file,
                text: m.text,
                at: m.at,
                ended_at: None,
                saved: m.saved,
                persisted: true,
            };
            self.0.borrow_mut().put_item(it.clone());
            self.emit_item(&it, false);
        }
    }

    /* ---------- kabel koneksi ---------- */

    fn wire(&self, conn: DataConnection, via: Via) -> u64 {
        let peer_id = conn.peer();
        let opened = Once::new();
        let sas_once = Once::new();
        let (seq, old) = {
            let mut st = self.0.borrow_mut();
            let old = st.links.remove(&peer_id).map(|mut l| {
                l.replaced = true;
                let in_id = l.clear_incoming();
                (l.subs.take(), l.conn, in_id, l.opened, l.sas_once)
            });
            let seq = st.next_seq();
            if !st.link_order.iter().any(|x| x == &peer_id) {
                st.link_order.push(peer_id.clone());
            }
            let link = Link {
                seq,
                id: peer_id.clone(),
                conn: conn.dup(),
                subs: None,
                name: None,
                role: None,
                ready: false,
                via,
                is_host: via == Via::Host,
                opened: opened.clone(),
                sas: None,
                sas_once: sas_once.clone(),
                kind: None,
                probing: false,
                abort: HashSet::new(),
                send_queue: VecDeque::new(),
                pumping: false,
                in_item_id: None,
                in_mid: None,
                in_acc: None,
                in_parts: Vec::new(),
                joined_at: now_ms(),
                replaced: false,
                left: false,
            };
            st.links.insert(peer_id.clone(), link);
            (seq, old)
        };
        if let Some((old_subs, old_conn, old_in_id, old_opened, old_sas_once)) = old {
            old_opened.resolve(&JsValue::FALSE);
            old_sas_once.resolve(&JsValue::NULL);
            if let Some(in_id) = old_in_id {
                self.finish_item(&in_id, State::Error, Some(ERR_LINK_REPLACED.into()));
            }
            drop(old_subs);
            let _ = old_conn.close();
        }

        let hello_sent = Rc::new(Cell::new(false));
        let on_open: Rc<dyn Fn()> = {
            let (r, pid, c, o, hs) = (self.clone(), peer_id.clone(), conn.dup(), opened.clone(), hello_sent.clone());
            Rc::new(move || {
                if hs.replace(true) {
                    return;
                }
                let (is_active, my_name, my_role, mark_out, wait_to_waiting) = {
                    let mut st = r.0.borrow_mut();
                    if !st.is_current(&pid, seq) {
                        (false, String::new(), Role::Guest, false, false)
                    } else {
                        let mut mark_out = false;
                        if via == Via::Out {
                            if let Some(l) = st.links.get_mut(&pid) {
                                l.ready = true;
                                if l.role.is_none() {
                                    l.role = Some(Role::Guest);
                                }
                                mark_out = true;
                            }
                        }
                        let mut wait_to_waiting = false;
                        if via == Via::Host && st.join_wait.take().is_some() {
                            wait_to_waiting = st.status != RoomStatus::Online;
                        }
                        (true, st.me_name.clone(), st.role.unwrap_or(Role::Guest), mark_out, wait_to_waiting)
                    }
                };
                if !is_active {
                    o.resolve(&JsValue::FALSE);
                    return;
                }
                o.resolve(&JsValue::TRUE);
                tx(&c, &Msg::Hello { name: my_name, role: my_role });
                if wait_to_waiting {
                    r.set_status(RoomStatus::Waiting, None);
                }
                if mark_out {
                    r.mark_ready(&pid, seq);
                }
            })
        };

        let mut subs = Subs::new();
        {
            let oo = on_open.clone();
            subs.conn(&conn, "open", move |_| oo());
        }
        {
            let (r, pid) = (self.clone(), peer_id.clone());
            subs.conn(&conn, "data", move |d| r.rx(&pid, seq, &d));
        }
        {
            let (r, pid, o) = (self.clone(), peer_id.clone(), opened.clone());
            subs.conn(&conn, "close", move |_| {
                o.resolve(&JsValue::FALSE);
                r.closed(&pid, seq);
            });
        }
        {
            let (r, pid, o) = (self.clone(), peer_id.clone(), opened.clone());
            subs.conn(&conn, "error", move |_| {
                o.resolve(&JsValue::FALSE);
                r.closed(&pid, seq);
            });
        }
        {
            let r = self.clone();
            subs.conn(&conn, "iceStateChanged", move |v| {
                if v.as_string().as_deref() == Some("failed") && !r.fail_wrong_wifi(seq) {
                    r.emit_notice(notice::ice_failed(r.strict()));
                }
            });
        }

        let discarded = {
            let mut st = self.0.borrow_mut();
            if st.is_current(&peer_id, seq) {
                if let Some(l) = st.links.get_mut(&peer_id) {
                    l.subs = Some(subs);
                }
                None
            } else {
                Some(subs)
            }
        };
        drop(discarded);

        if conn.open() {
            on_open();
        }

        // Hitung SAS setelah kanal terbuka.
        let (r, pid, c) = (self.clone(), peer_id, conn);
        spawn_local(async move {
            let is_open = opened.wait().await.ok().and_then(|v| v.as_bool()).unwrap_or(false);
            let sas = if is_open {
                match c.peer_connection() {
                    Some(pc) => sas_of(&pc).await,
                    None => None,
                }
            } else {
                None
            };
            let ev = {
                let mut st = r.0.borrow_mut();
                if !st.is_current(&pid, seq) {
                    None
                } else if let Some(l) = st.links.get_mut(&pid) {
                    l.sas = sas.clone();
                    Some(SasEvent { id: pid.clone(), is_host: l.is_host, sas: sas.clone() })
                } else {
                    None
                }
            };
            sas_once.resolve(&sas.as_deref().map(JsValue::from_str).unwrap_or(JsValue::NULL));
            if let Some(ev) = ev {
                r.emit_sas(ev);
                r.emit_peers();
            }
        });

        seq
    }

    fn incoming(&self, conn: DataConnection) {
        let peer_id = conn.peer();
        let (accept, known_name, stray_seq) = {
            let mut st = self.0.borrow_mut();
            if st.destroyed {
                return;
            }
            let accept = should_accept_incoming(st.role, st.known.contains_key(&peer_id));
            if accept {
                (true, st.known.get(&peer_id).cloned(), 0)
            } else {
                (false, None, st.next_seq())
            }
        };
        if accept {
            let seq = self.wire(conn, Via::In);
            if let Some(name) = known_name {
                if let Some(l) = self.0.borrow_mut().links.get_mut(&peer_id) {
                    if l.seq == seq {
                        l.name = Some(name);
                    }
                }
            }
            return;
        }
        // Tamu: koneksi dari id yang belum dikenal ditahan di `stray` hingga `joined` atau 10 dtk.
        let mut subs = Subs::new();
        subs.conn(&conn, "error", |_| {});
        {
            let (r, pid) = (self.clone(), peer_id.clone());
            subs.conn(&conn, "data", move |d| {
                let mut st = r.0.borrow_mut();
                if let Some(s) = st.stray.get_mut(&pid) {
                    if s.seq == stray_seq {
                        s.buf.push(d);
                    }
                }
            });
        }
        let old_stray = {
            let mut st = self.0.borrow_mut();
            if st.destroyed {
                return;
            }
            st.stray.insert(
                peer_id.clone(),
                Stray { seq: stray_seq, conn: conn.dup(), subs: Some(subs), buf: Vec::new() },
            )
        };
        if let Some(mut os) = old_stray {
            os.buf.clear();
            drop(os.subs.take());
            let _ = os.conn.close();
        }
        let r = self.clone();
        after_ms(STRAY_MS, move || {
            let expired = {
                let mut st = r.0.borrow_mut();
                if st.stray.get(&peer_id).map(|s| s.seq) == Some(stray_seq) {
                    st.stray.remove(&peer_id)
                } else {
                    None
                }
            };
            if let Some(mut e) = expired {
                e.buf.clear();
                drop(e.subs.take());
                let _ = e.conn.close();
            }
        });
    }

    fn adopt(&self, id: &str) {
        let entry = self.0.borrow_mut().stray.remove(id);
        let Some(mut e) = entry else { return };
        drop(e.subs.take());
        let seq = self.wire(e.conn, Via::In);
        {
            let mut st = self.0.borrow_mut();
            let known_name = st.known.get(id).cloned();
            if let (Some(name), Some(l)) = (known_name, st.links.get_mut(id)) {
                if l.seq == seq {
                    l.name = Some(name);
                }
            }
        }
        for d in e.buf {
            self.rx(id, seq, &d);
        }
    }

    fn closed(&self, link_id: &str, seq: u64) {
        struct ClosedInfo {
            subs: Option<Subs>,
            opened: Once,
            sas_once: Once,
            in_id: Option<String>,
            failed_outs: Vec<String>,
            ready: bool,
            left: bool,
            name: Option<String>,
            is_host_link: bool,
            status: RoomStatus,
        }
        let info = {
            let mut st = self.0.borrow_mut();
            if st.destroyed {
                return;
            }
            match st.links.get(link_id) {
                Some(l) if l.seq == seq && !l.replaced => {}
                _ => return,
            }
            let Some(mut l) = st.links.remove(link_id) else { return };
            st.link_order.retain(|x| x != link_id);
            let is_host_link = st.host_link_seq == Some(seq);
            if is_host_link {
                st.host_link_seq = None;
            }
            let in_id = l.clear_incoming();
            let mut failed_outs = Vec::new();
            for it in st.items.values_mut() {
                if it.dir == ItemDir::Out
                    && it.kind == ItemKind::File
                    && it.targets.iter().any(|t| t == link_id)
                    && !it.done.contains(link_id)
                    && !it.failed.contains(link_id)
                {
                    it.failed.insert(link_id.to_string());
                    failed_outs.push(it.id.clone());
                }
            }
            ClosedInfo {
                subs: l.subs.take(),
                opened: l.opened,
                sas_once: l.sas_once,
                in_id,
                failed_outs,
                ready: l.ready,
                left: l.left,
                name: l.name,
                is_host_link,
                status: st.status,
            }
        };
        info.opened.resolve(&JsValue::FALSE);
        info.sas_once.resolve(&JsValue::NULL);
        drop(info.subs);
        self.emit_gone(link_id);
        if let Some(in_id) = info.in_id {
            self.finish_item(&in_id, State::Error, Some(ERR_LINK_LOST.into()));
        }
        for out_id in info.failed_outs {
            self.settle_item(&out_id);
        }
        if info.ready {
            self.emit_notice(&notice::link_closed(info.name.as_deref(), info.left));
        }
        if info.is_host_link && info.status != RoomStatus::Online {
            self.set_status(RoomStatus::Error, Some(notice::HOST_CLOSED_EARLY.into()));
        } else if info.is_host_link {
            if info.left {
                self.emit_notice(notice::HOST_GONE);
            } else {
                self.redial();
            }
        }
        self.emit_peers();
    }

    /* ---------- penerimaan pesan ---------- */

    fn rx(&self, link_id: &str, seq: u64, data: &JsValue) {
        let Some(raw) = data.as_string() else {
            self.chunk(link_id, seq, data);
            return;
        };
        let Some(m) = msg::parse(&raw) else { return };
        match m {
            Msg::Hello { name, role } => self.on_hello(link_id, seq, name, role),
            Msg::Welcome { peers, .. } => self.on_welcome(link_id, seq, peers),
            Msg::Denied => {
                let from_host = {
                    let st = self.0.borrow();
                    st.role == Some(Role::Guest) && st.host_link_seq == Some(seq) && st.is_current(link_id, seq)
                };
                if from_host {
                    self.set_status(RoomStatus::Error, Some(notice::DENIED.into()));
                    self.leave(true);
                }
            }
            Msg::Kick => {
                let from_host = {
                    let st = self.0.borrow();
                    st.role == Some(Role::Guest) && st.host_link_seq == Some(seq) && st.is_current(link_id, seq)
                };
                if from_host {
                    // Pamit ke perangkat lain dulu supaya mereka tidak mencoba menyambung ulang, baru keluar.
                    let conns: Vec<DataConnection> = {
                        let mut st = self.0.borrow_mut();
                        st.known.clear();
                        st.known_order.clear();
                        st.approved.clear();
                        st.approved_order.clear();
                        st.links.values().filter(|l| l.ready).map(|l| l.conn.dup()).collect()
                    };
                    let r = self.clone();
                    spawn_local(async move {
                        for c in &conns {
                            tx(c, &Msg::Bye);
                        }
                        sleep(BYE_FLUSH_MS).await;
                        if !r.destroyed() {
                            r.set_status(RoomStatus::Error, Some(notice::KICKED.into()));
                            r.leave(true);
                        }
                    });
                }
            }
            Msg::Joined { id, name } => {
                let from_host = {
                    let mut st = self.0.borrow_mut();
                    if st.role == Some(Role::Guest) && st.host_link_seq == Some(seq) && st.is_current(link_id, seq) {
                        st.set_known(id.clone(), name);
                        true
                    } else {
                        false
                    }
                };
                if from_host {
                    self.adopt(&id);
                }
            }
            Msg::Bye => {
                let mut st = self.0.borrow_mut();
                if !st.is_current(link_id, seq) {
                    return;
                }
                let (ready, is_host) = match st.links.get_mut(link_id) {
                    Some(l) if l.ready => {
                        l.left = true;
                        (true, l.is_host)
                    }
                    _ => (false, false),
                };
                if ready {
                    st.del_known(link_id);
                    st.del_approved(link_id);
                    if is_host {
                        st.host_gone = true;
                    }
                }
            }
            Msg::File { id, name, size, mime } => self.file_start(link_id, seq, id, name, size, mime),
            Msg::End { id } => self.file_end(link_id, seq, &id),
            Msg::Cancel { id } => self.on_cancel_msg(link_id, seq, &id),
            Msg::Abort { id } => {
                let mut st = self.0.borrow_mut();
                if let Some(l) = st.links.get_mut(link_id) {
                    if l.seq == seq && l.ready {
                        l.abort.insert(id);
                    }
                }
            }
            Msg::Text { id, text } => self.text_in(link_id, seq, id, text),
        }
    }

    fn on_hello(&self, link_id: &str, seq: u64, name: String, role: Role) {
        enum Action {
            None,
            Gate,
            Ready,
        }
        let action = {
            let mut st = self.0.borrow_mut();
            if !st.is_current(link_id, seq) {
                return;
            }
            let my_role = st.role;
            let Some(l) = st.links.get_mut(link_id) else { return };
            if l.role.is_some() {
                return;
            }
            l.role = Some(role);
            l.name = Some(name);
            match (my_role, l.via) {
                (Some(Role::Host), Via::In) => Action::Gate,
                (Some(Role::Guest), Via::In) => {
                    l.ready = true;
                    Action::Ready
                }
                _ => Action::None,
            }
        };
        match action {
            Action::Gate => self.gate(link_id, seq),
            Action::Ready => self.mark_ready(link_id, seq),
            Action::None => {}
        }
    }

    fn on_welcome(&self, link_id: &str, seq: u64, peers: Vec<PeerInfo>) {
        let (go_online, targets) = {
            let mut st = self.0.borrow_mut();
            if st.role != Some(Role::Guest) || st.host_link_seq != Some(seq) || !st.is_current(link_id, seq) {
                return;
            }
            st.join_wait = None;
            let my_id = st.peer.as_ref().and_then(|p| p.id()).or_else(|| st.me_id.clone()).unwrap_or_default();
            st.me_id = Some(my_id.clone());
            if let Some(l) = st.links.get_mut(link_id) {
                l.ready = true;
            }
            let targets = welcome_targets(&my_id, &peers);
            for p in &targets {
                st.set_known(p.id.clone(), p.name.clone());
            }
            (st.status != RoomStatus::Online, targets)
        };
        if go_online {
            self.set_status(RoomStatus::Online, None);
        }
        for p in targets {
            self.dial(&p.id, &p.name);
        }
        self.mark_ready(link_id, seq);
    }

    /* ---------- host: gerbang persetujuan ---------- */

    fn gate(&self, link_id: &str, seq: u64) {
        let (auto, sas_once, name) = {
            let st = self.0.borrow();
            if !st.is_current(link_id, seq) {
                return;
            }
            let Some(l) = st.links.get(link_id) else { return };
            (
                should_auto_admit(st.approve, st.approved.contains_key(link_id)),
                l.sas_once.clone(),
                l.name.clone().unwrap_or_else(|| "Perangkat".into()),
            )
        };
        if auto {
            self.admit(link_id, seq);
            return;
        }
        let (r, pid) = (self.clone(), link_id.to_string());
        spawn_local(async move {
            let sas = sas_once.wait().await.ok().and_then(|v| v.as_string());
            let still_pending = {
                let st = r.0.borrow();
                st.is_current(&pid, seq) && st.links.get(&pid).map(|l| !l.ready).unwrap_or(false)
            };
            if !still_pending {
                return;
            }
            let (ra, pa) = (r.clone(), pid.clone());
            let (rd, pd) = (r.clone(), pid.clone());
            r.emit_request(JoinRequest {
                id: pid,
                name,
                sas,
                approve: Rc::new(move || ra.admit(&pa, seq)),
                deny: Rc::new(move || rd.deny(&pd, seq)),
            });
        });
    }

    fn admit(&self, link_id: &str, seq: u64) {
        let (guest_name, guest_conn, existing, host_name) = {
            let mut st = self.0.borrow_mut();
            if !st.is_current(link_id, seq) {
                return;
            }
            let Some(l) = st.links.get(link_id) else { return };
            if l.ready {
                return;
            }
            let guest_name = l.name.clone().unwrap_or_else(|| "Perangkat".into());
            let guest_conn = l.conn.dup();
            st.set_approved(link_id.to_string(), guest_name.clone());
            let existing: Vec<(DataConnection, PeerInfo)> = st
                .link_order
                .iter()
                .filter_map(|id| st.links.get(id))
                .filter(|l| l.ready && l.seq != seq)
                .map(|l| {
                    (
                        l.conn.dup(),
                        PeerInfo { id: l.id.clone(), name: l.name.clone().unwrap_or_else(|| "Perangkat".into()) },
                    )
                })
                .collect();
            if let Some(l) = st.links.get_mut(link_id) {
                l.ready = true;
            }
            (guest_name, guest_conn, existing, st.me_name.clone())
        };
        let joined = Msg::Joined { id: link_id.to_string(), name: guest_name };
        let mut peers = Vec::with_capacity(existing.len());
        for (c, info) in existing {
            tx(&c, &joined);
            peers.push(info);
        }
        tx(&guest_conn, &Msg::Welcome { peers, host: host_name });
        self.mark_ready(link_id, seq);
    }

    /// Hak host: keluarkan satu perangkat yang sudah terhubung. Hanya host; host sendiri tidak bisa dikeluarkan.
    /// Perangkat itu dilupakan (known/approved) sehingga bila mencoba masuk lagi harus minta izin ulang.
    pub fn kick(&self, id: &str) -> bool {
        let (conn, name) = {
            let mut st = self.0.borrow_mut();
            if st.destroyed || st.role != Some(Role::Host) {
                return false;
            }
            let Some(l) = st.links.get_mut(id) else { return false };
            if !l.ready || l.is_host || l.via != Via::In {
                return false;
            }
            // tidak lagi "siap": hilang dari daftar dan target kirim seketika, dan penutupan nanti tidak memunculkan notifikasi ganda
            l.ready = false;
            l.left = true;
            let conn = l.conn.dup();
            let name = l.name.clone();
            st.del_known(id);
            st.del_approved(id);
            (conn, name)
        };
        tx(&conn, &Msg::Kick);
        after_ms(300, move || {
            let _ = conn.close();
        });
        self.emit_notice(&notice::kicked_peer(name.as_deref()));
        self.emit_peers();
        true
    }

    fn deny(&self, link_id: &str, seq: u64) {
        let conn = {
            let st = self.0.borrow();
            if !st.is_current(link_id, seq) {
                return;
            }
            st.links.get(link_id).map(|l| l.conn.dup())
        };
        if let Some(c) = conn {
            tx(&c, &Msg::Denied);
            after_ms(300, move || {
                let _ = c.close();
            });
        }
    }

    fn mark_ready(&self, link_id: &str, seq: u64) {
        let start_probe = {
            let mut st = self.0.borrow_mut();
            let Some(l) = st.links.get_mut(link_id) else { return };
            if l.seq != seq || !l.ready {
                return;
            }
            if l.probing {
                false
            } else {
                l.probing = true;
                true
            }
        };
        self.emit_peers();
        if !start_probe {
            return;
        }
        let (r, pid) = (self.clone(), link_id.to_string());
        spawn_local(async move {
            let mut attempt = 0usize;
            loop {
                let Some(delay) = probe_delay_ms(attempt) else { break };
                sleep(delay).await;
                let pc = {
                    let st = r.0.borrow();
                    if !st.is_current(&pid, seq) {
                        break;
                    }
                    st.links.get(&pid).and_then(|l| l.conn.peer_connection())
                };
                let Some(pc) = pc else { break };
                if let Some(k) = link_kind(&pc).await {
                    let updated = {
                        let mut st = r.0.borrow_mut();
                        if st.is_current(&pid, seq) {
                            if let Some(l) = st.links.get_mut(&pid) {
                                l.kind = Some(k);
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    };
                    if updated {
                        r.emit_peers();
                    }
                    break;
                }
                attempt += 1;
            }
        });
    }

    /* ---------- item & status transfer ---------- */

    fn tick_item(&self, id: &str, link_id: Option<(&str, f64)>) {
        let snap = {
            let mut st = self.0.borrow_mut();
            let Some(it) = st.items.get_mut(id) else { return };
            if let Some((lid, off)) = link_id {
                it.sent.insert(lid.to_string(), off);
            }
            let bytes = match it.dir {
                ItemDir::Out => outgoing_bytes(it.sent.values().copied(), it.targets.len()),
                ItemDir::In => it.bytes,
            };
            it.bytes = bytes;
            it.progress = progress(bytes, it.size);
            it.speed_calc.tick(perf_now(), bytes);
            it.speed = it.speed_calc.bps;
            it.clone()
        };
        self.emit_item(&snap, false);
    }

    fn finish_item(&self, id: &str, state: State, err: Option<String>) {
        let snap = {
            let mut st = self.0.borrow_mut();
            let Some(it) = st.items.get_mut(id) else { return };
            it.state = state;
            it.error = err;
            it.speed = 0.0;
            it.speed_calc.reset();
            if state == State::Done {
                it.progress = 1.0;
                it.bytes = it.size;
            }
            it.ended_at = Some(now_ms());
            it.clone()
        };
        self.emit_item(&snap, false);
    }

    fn settle_item(&self, id: &str) {
        let outcome = {
            let st = self.0.borrow();
            let Some(it) = st.items.get(id) else { return };
            settle(it.done.len(), it.failed.len(), it.targets.len(), it.cancelled).outcome()
        };
        if let Some((state, err)) = outcome {
            self.finish_item(id, state, err);
        }
    }

    pub fn cancel(&self, id: &str) {
        enum Action {
            Out(Vec<(DataConnection, String)>),
            In(Option<(DataConnection, String)>),
        }
        let action = {
            let mut st = self.0.borrow_mut();
            let Some(it) = st.items.get_mut(id) else { return };
            if !it.state.is_running() {
                return;
            }
            match it.dir {
                ItemDir::Out => {
                    it.cancelled = true;
                    let targets = it.targets.clone();
                    let done = it.done.clone();
                    let failed = it.failed.clone();
                    let item_id = it.id.clone();
                    let mut out = Vec::new();
                    for t in targets {
                        if !done.contains(&t) && !failed.contains(&t) {
                            if let Some(l) = st.links.get(&t) {
                                out.push((l.conn.dup(), item_id.clone()));
                            }
                        }
                    }
                    Action::Out(out)
                }
                ItemDir::In => {
                    let from = it.from.clone();
                    let mid = it.mid.clone();
                    let msg = from.and_then(|fid| {
                        let l = st.links.get_mut(&fid)?;
                        let conn = l.conn.dup();
                        if l.in_item_id.as_deref() == Some(id) {
                            l.clear_incoming();
                        }
                        Some((conn, mid?))
                    });
                    Action::In(msg)
                }
            }
        };
        match action {
            Action::Out(list) => {
                for (c, item_id) in list {
                    tx(&c, &Msg::Cancel { id: item_id });
                }
            }
            Action::In(msg) => {
                if let Some((c, mid)) = msg {
                    tx(&c, &Msg::Abort { id: mid });
                }
                self.finish_item(id, State::Cancel, Some(ERR_CANCEL.into()));
            }
        }
    }

    pub fn remove(&self, id: &str) {
        let is_running = self.0.borrow().items.get(id).map(|it| it.state.is_running()).unwrap_or(false);
        if is_running {
            self.cancel(id);
        }
        let (removed, url) = {
            let mut st = self.0.borrow_mut();
            let Some(mut it) = st.items.remove(id) else { return };
            it.blob = None;
            it.file = None;
            st.item_order.retain(|x| x != id);
            (true, st.urls.remove(id))
        };
        if let Some(u) = url {
            let _ = Url::revoke_object_url(&u);
        }
        if removed {
            self.emit_removed(id);
        }
    }

    /* ---------- kirim ---------- */

    fn resolve_targets(&self, ids: Option<&[String]>) -> Vec<(String, u64)> {
        let st = self.0.borrow();
        let ready = st.ready_ids();
        let chosen = select_targets(&ready, ids);
        chosen
            .into_iter()
            .filter_map(|id| st.links.get(&id).map(|l| (id, l.seq)))
            .collect()
    }

    pub fn send_files(&self, files: Vec<File>, ids: Option<&[String]>) -> Vec<Item> {
        let targets = self.resolve_targets(ids);
        if targets.is_empty() {
            self.emit_notice(notice::NO_PEERS);
            return Vec::new();
        }
        let devs = self.devices();
        let target_ids: Vec<String> = targets.iter().map(|(id, _)| id.clone()).collect();
        let peer_name = target_peer_name(&target_ids, &devs);
        let mut out = Vec::new();
        for f in files {
            let Ok(id) = rid(8) else {
                self.emit_notice("Gagal membuat id transfer.");
                continue;
            };
            let name = clean_name(&f.name(), "file");
            let size = f.size();
            let c = classify(&name, &f.type_());
            let blob: Blob = f.into();
            let it = Item {
                id: id.clone(),
                mid: None,
                dir: ItemDir::Out,
                kind: ItemKind::File,
                name,
                size,
                mime: c.mime,
                file_type: c.kind.to_string(),
                from: None,
                peer_name: peer_name.clone(),
                targets: target_ids.clone(),
                sent: HashMap::new(),
                done: HashSet::new(),
                failed: HashSet::new(),
                cancelled: false,
                state: State::Queue,
                progress: 0.0,
                bytes: 0.0,
                speed: 0.0,
                speed_calc: Speed::default(),
                error: None,
                blob: None,
                file: Some(blob),
                text: None,
                at: now_ms(),
                ended_at: None,
                saved: false,
                persisted: false,
            };
            self.0.borrow_mut().put_item(it.clone());
            self.emit_item(&it, true);
            for (tid, tseq) in &targets {
                self.enqueue_pump(tid, *tseq, &id);
            }
            out.push(it);
        }
        out
    }

    fn enqueue_pump(&self, link_id: &str, link_seq: u64, item_id: &str) {
        let should_spawn = {
            let mut st = self.0.borrow_mut();
            if !st.is_current(link_id, link_seq) {
                false
            } else if let Some(l) = st.links.get_mut(link_id) {
                l.send_queue.push_back(item_id.to_string());
                if l.pumping {
                    false
                } else {
                    l.pumping = true;
                    true
                }
            } else {
                false
            }
        };
        if !should_spawn {
            return;
        }
        let (r, lid) = (self.clone(), link_id.to_string());
        spawn_local(async move {
            loop {
                let next = {
                    let mut st = r.0.borrow_mut();
                    if !st.is_current(&lid, link_seq) {
                        None
                    } else if let Some(l) = st.links.get_mut(&lid) {
                        let n = l.send_queue.pop_front();
                        if n.is_none() {
                            l.pumping = false;
                        }
                        n
                    } else {
                        None
                    }
                };
                let Some(item_id) = next else { break };
                r.pump(&lid, link_seq, &item_id).await;
            }
        });
    }

    fn fail_target(&self, link_id: &str, item_id: &str) {
        let changed = {
            let mut st = self.0.borrow_mut();
            let Some(it) = st.items.get_mut(item_id) else { return };
            if !it.failed.contains(link_id) && !it.done.contains(link_id) {
                it.failed.insert(link_id.to_string());
                true
            } else {
                false
            }
        };
        if changed {
            self.settle_item(item_id);
        }
    }

    async fn pump(&self, link_id: &str, link_seq: u64, item_id: &str) {
        let start = {
            let mut st = self.0.borrow_mut();
            if !st.is_current(link_id, link_seq) {
                None
            } else {
                let conn = st.links.get(link_id).map(|l| l.conn.dup());
                let it = st.items.get_mut(item_id);
                match (conn, it) {
                    (Some(c), Some(it)) if !it.cancelled && c.open() => {
                        let Some(file) = it.file.clone() else {
                            return;
                        };
                        it.sent.insert(link_id.to_string(), 0.0);
                        it.state = State::Active;
                        let snap = it.clone();
                        Some((c, file, snap))
                    }
                    _ => None,
                }
            }
        };
        let Some((conn, file, meta)) = start else {
            self.fail_target(link_id, item_id);
            return;
        };
        self.emit_item(&meta, false);
        let size = meta.size;
        let dc = conn.data_channel();
        tx(&conn, &Msg::File { id: meta.id.clone(), name: meta.name, size, mime: meta.mime });

        let mut off = 0.0f64;
        let mut ok = true;
        while let Some((a, b)) = next_range(off, size, CHUNK) {
            let stopped = {
                let st = self.0.borrow();
                !st.is_current(link_id, link_seq)
                    || !conn.open()
                    || st.links.get(link_id).map(|l| l.abort.contains(item_id)).unwrap_or(true)
                    || st.items.get(item_id).map(|it| it.cancelled).unwrap_or(true)
            };
            if stopped {
                ok = false;
                break;
            }
            let Some(ref dc) = dc else {
                ok = false;
                break;
            };
            drain(dc).await;
            let slice = match file.slice_with_f64_and_f64(a, b) {
                Ok(s) => s,
                Err(_) => {
                    ok = false;
                    break;
                }
            };
            let buf = match JsFuture::from(slice.array_buffer()).await {
                Ok(v) => v,
                Err(_) => {
                    ok = false;
                    break;
                }
            };
            let stopped_after = {
                let st = self.0.borrow();
                !st.is_current(link_id, link_seq)
                    || !conn.open()
                    || st.links.get(link_id).map(|l| l.abort.contains(item_id)).unwrap_or(true)
                    || st.items.get(item_id).map(|it| it.cancelled).unwrap_or(true)
            };
            if stopped_after {
                ok = false;
                break;
            }
            let Ok(ab) = buf.dyn_into::<ArrayBuffer>() else {
                ok = false;
                break;
            };
            let n = ab.byte_length() as f64;
            if n == 0.0 {
                ok = false;
                break;
            }
            if conn.send(&ab.into()).is_err() {
                ok = false;
                break;
            }
            off += n;
            self.tick_item(item_id, Some((link_id, off)));
        }

        let aborted = {
            let mut st = self.0.borrow_mut();
            st.links
                .get_mut(link_id)
                .filter(|l| l.seq == link_seq)
                .map(|l| l.abort.remove(item_id))
                .unwrap_or(false)
        };
        if ok {
            tx(&conn, &Msg::End { id: item_id.to_string() });
            let settled = {
                let mut st = self.0.borrow_mut();
                if let Some(it) = st.items.get_mut(item_id) {
                    it.done.insert(link_id.to_string());
                    true
                } else {
                    false
                }
            };
            if settled {
                self.settle_item(item_id);
            }
        } else {
            if conn.open() && !aborted {
                tx(&conn, &Msg::Cancel { id: item_id.to_string() });
            }
            self.fail_target(link_id, item_id);
        }
    }

    pub fn send_text(&self, text: &str, ids: Option<&[String]>) -> Option<Item> {
        let text = truncate_utf16(text, MAX_TEXT);
        if js_trim(&text).is_empty() {
            return None;
        }
        let targets = self.resolve_targets(ids);
        if targets.is_empty() {
            self.emit_notice(notice::NO_PEERS);
            return None;
        }
        let id = rid(8).ok()?;
        let devs = self.devices();
        let target_ids: Vec<String> = targets.iter().map(|(tid, _)| tid.clone()).collect();
        let conns: Vec<DataConnection> = {
            let st = self.0.borrow();
            targets
                .iter()
                .filter_map(|(tid, seq)| st.links.get(tid).filter(|l| l.seq == *seq).map(|l| l.conn.dup()))
                .collect()
        };
        let size = utf16_len(&text) as f64;
        let it = Item {
            id: id.clone(),
            mid: None,
            dir: ItemDir::Out,
            kind: ItemKind::Text,
            name: "Teks".into(),
            size,
            mime: String::new(),
            file_type: String::new(),
            from: None,
            peer_name: target_peer_name(&target_ids, &devs),
            targets: target_ids,
            sent: HashMap::new(),
            done: HashSet::new(),
            failed: HashSet::new(),
            cancelled: false,
            state: State::Done,
            progress: 1.0,
            bytes: size,
            speed: 0.0,
            speed_calc: Speed::default(),
            error: None,
            blob: None,
            file: None,
            text: Some(text.clone()),
            at: now_ms(),
            ended_at: None,
            saved: true,
            persisted: false,
        };
        let msg = Msg::Text { id, text };
        for c in conns {
            tx(&c, &msg);
        }
        self.0.borrow_mut().put_item(it.clone());
        self.emit_item(&it, true);
        Some(it)
    }

    /* ---------- terima ---------- */

    fn file_start(&self, link_id: &str, seq: u64, mid: String, name: String, size: f64, claimed_mime: String) {
        let (interrupted, created) = {
            let mut st = self.0.borrow_mut();
            if !st.is_current(link_id, seq) {
                return;
            }
            let (ready, peer_name) = match st.links.get(link_id) {
                Some(l) if l.ready => (true, l.name.clone().unwrap_or_default()),
                _ => (false, String::new()),
            };
            if !ready {
                return;
            }
            let interrupted = st.links.get_mut(link_id).and_then(|l| l.clear_incoming());
            let name = clean_name(&name, "file");
            let c = classify(&name, &claimed_mime);
            let item_id = incoming_id(link_id, &mid);
            let it = Item {
                id: item_id.clone(),
                mid: Some(mid.clone()),
                dir: ItemDir::In,
                kind: ItemKind::File,
                name,
                size,
                mime: c.mime,
                file_type: c.kind.to_string(),
                from: Some(link_id.to_string()),
                peer_name,
                targets: Vec::new(),
                sent: HashMap::new(),
                done: HashSet::new(),
                failed: HashSet::new(),
                cancelled: false,
                state: State::Active,
                progress: 0.0,
                bytes: 0.0,
                speed: 0.0,
                speed_calc: Speed::default(),
                error: None,
                blob: None,
                file: None,
                text: None,
                at: now_ms(),
                ended_at: None,
                saved: false,
                persisted: false,
            };
            st.put_item(it.clone());
            if let Some(l) = st.links.get_mut(link_id) {
                l.in_item_id = Some(item_id);
                l.in_mid = Some(mid.clone());
                l.in_acc = Some(Incoming::new(size));
                l.in_parts = Vec::new();
            }
            (interrupted, it)
        };
        if let Some(prev) = interrupted {
            self.finish_item(&prev, State::Error, Some(ERR_INTERRUPTED.into()));
        }
        self.emit_item(&created, true);
        if size == 0.0 {
            self.file_end(link_id, seq, &mid);
        }
    }

    fn chunk(&self, link_id: &str, seq: u64, data: &JsValue) {
        let Some(ab) = data.dyn_ref::<ArrayBuffer>() else { return };
        enum Outcome {
            Ignore,
            Tick(Item),
            TooMuch { conn: DataConnection, mid: String, item_id: String },
        }
        let outcome = {
            let mut st = self.0.borrow_mut();
            if !st.is_current(link_id, seq) {
                return;
            }
            let Some(l) = st.links.get_mut(link_id) else { return };
            if !l.ready {
                return;
            }
            let Some(acc) = l.in_acc.as_mut() else { return };
            match acc.on_chunk(ab.byte_length() as usize) {
                Chunk::TooMuch => {
                    let mid = l.in_mid.clone().unwrap_or_default();
                    let conn = l.conn.dup();
                    let item_id = l.clear_incoming();
                    match item_id {
                        Some(item_id) => Outcome::TooMuch { conn, mid, item_id },
                        None => Outcome::Ignore,
                    }
                }
                Chunk::Ok => {
                    let got = acc.got;
                    let total = acc.size;
                    l.in_parts.push(ab.clone());
                    let Some(item_id) = l.in_item_id.clone() else { return };
                    if let Some(it) = st.items.get_mut(&item_id) {
                        it.bytes = got;
                        it.progress = progress(got, total);
                        it.speed_calc.tick(perf_now(), got);
                        it.speed = it.speed_calc.bps;
                        Outcome::Tick(it.clone())
                    } else {
                        Outcome::Ignore
                    }
                }
            }
        };
        match outcome {
            Outcome::Ignore => {}
            Outcome::Tick(it) => self.emit_item(&it, false),
            Outcome::TooMuch { conn, mid, item_id } => {
                tx(&conn, &Msg::Abort { id: mid });
                self.finish_item(&item_id, State::Error, Some(ERR_OVERSIZE.into()));
            }
        }
    }

    fn file_end(&self, link_id: &str, seq: u64, mid: &str) {
        let taken = {
            let mut st = self.0.borrow_mut();
            if !st.is_current(link_id, seq) {
                return;
            }
            let Some(l) = st.links.get_mut(link_id) else { return };
            if l.in_mid.as_deref() != Some(mid) {
                return;
            }
            let acc = l.in_acc.take();
            let parts = std::mem::take(&mut l.in_parts);
            let item_id = l.clear_incoming();
            let Some(item_id) = item_id else { return };
            let mime = st.items.get(&item_id).map(|it| it.mime.clone()).unwrap_or_default();
            (item_id, acc, parts, mime)
        };
        let (item_id, acc, parts, mime) = taken;
        let check = match acc {
            Some(a) => a.on_end(),
            None => return,
        };
        if let Err(msg) = check {
            drop(parts);
            self.finish_item(&item_id, State::Error, Some(msg.into()));
            return;
        }
        let arr = Array::new();
        for p in &parts {
            arr.push(p);
        }
        let opts = BlobPropertyBag::new();
        opts.set_type(&mime);
        let blob = Blob::new_with_buffer_source_sequence_and_options(&arr, &opts);
        drop(arr);
        drop(parts);
        match blob {
            Ok(b) => {
                if let Some(it) = self.0.borrow_mut().items.get_mut(&item_id) {
                    it.blob = Some(b);
                }
                self.finish_item(&item_id, State::Done, None);
            }
            Err(_) => self.finish_item(&item_id, State::Error, Some("Gagal menyusun file".into())),
        }
    }

    fn on_cancel_msg(&self, link_id: &str, seq: u64, mid: &str) {
        let item_id = {
            let mut st = self.0.borrow_mut();
            if !st.is_current(link_id, seq) {
                return;
            }
            let Some(l) = st.links.get_mut(link_id) else { return };
            if !l.ready || l.in_mid.as_deref() != Some(mid) {
                return;
            }
            l.clear_incoming()
        };
        if let Some(item_id) = item_id {
            self.finish_item(&item_id, State::Cancel, Some(ERR_CANCEL_BY_SENDER.into()));
        }
    }

    fn text_in(&self, link_id: &str, seq: u64, id: String, text: String) {
        let text = truncate_utf16(&text, MAX_TEXT);
        if js_trim(&text).is_empty() {
            return;
        }
        let it = {
            let mut st = self.0.borrow_mut();
            if !st.is_current(link_id, seq) {
                return;
            }
            let (ready, peer_name) = match st.links.get(link_id) {
                Some(l) if l.ready => (true, l.name.clone().unwrap_or_default()),
                _ => (false, String::new()),
            };
            if !ready {
                return;
            }
            let size = utf16_len(&text) as f64;
            let it = Item {
                id: incoming_id(link_id, &truncate_utf16(&id, 40)),
                mid: None,
                dir: ItemDir::In,
                kind: ItemKind::Text,
                name: "Teks".into(),
                size,
                mime: String::new(),
                file_type: String::new(),
                from: Some(link_id.to_string()),
                peer_name,
                targets: Vec::new(),
                sent: HashMap::new(),
                done: HashSet::new(),
                failed: HashSet::new(),
                cancelled: false,
                state: State::Done,
                progress: 1.0,
                bytes: size,
                speed: 0.0,
                speed_calc: Speed::default(),
                error: None,
                blob: None,
                file: None,
                text: Some(text),
                at: now_ms(),
                ended_at: None,
                saved: false,
                persisted: false,
            };
            st.put_item(it.clone());
            it
        };
        self.emit_item(&it, true);
    }
}
