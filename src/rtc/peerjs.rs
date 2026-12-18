//! Binding extern ke PeerJS (static/js/vendor/peerjs.min.js, v1.5.5, dimuat lewat `<script defer>` -> `window.Peer`).
//! Hanya permukaan yang dipakai SyncLutio. Semua pemanggilan yang bisa melempar memakai `catch`.
use super::once::Once;
use super::{notice, OPEN_TIMEOUT_MS};
use crate::config;
use crate::util::timer::after_ms;
use js_sys::{Array, Function, Object, Reflect};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{closure::Closure, prelude::*, JsCast};
use web_sys::{RtcDataChannel, RtcPeerConnection};

#[wasm_bindgen]
extern "C" {
    /// `new Peer(id, opts)`
    pub type Peer;

    #[wasm_bindgen(constructor, catch)]
    pub fn new(id: &str, opts: &JsValue) -> Result<Peer, JsValue>;

    /// `null` sebelum open / setelah disconnect.
    #[wasm_bindgen(method, getter)]
    pub fn id(this: &Peer) -> Option<String>;

    #[wasm_bindgen(method, getter)]
    pub fn disconnected(this: &Peer) -> bool;

    #[wasm_bindgen(method, getter)]
    pub fn destroyed(this: &Peer) -> bool;

    /// Mengembalikan `undefined` bila peer sedang disconnect (PeerJS menembak error `disconnected`).
    #[wasm_bindgen(method, js_name = connect)]
    pub fn connect(this: &Peer, id: &str, opts: &JsValue) -> Option<DataConnection>;

    #[wasm_bindgen(method, catch)]
    pub fn reconnect(this: &Peer) -> Result<(), JsValue>;

    #[wasm_bindgen(method, catch)]
    pub fn destroy(this: &Peer) -> Result<(), JsValue>;

    #[wasm_bindgen(method, js_name = on)]
    fn peer_on(this: &Peer, ev: &str, cb: &Function);

    /// `RTCPeerConnection`-nya `DataConnection` (PeerJS memakai nama `DataConnection`).
    pub type DataConnection;

    #[wasm_bindgen(method, getter)]
    pub fn peer(this: &DataConnection) -> String;

    #[wasm_bindgen(method, getter)]
    pub fn open(this: &DataConnection) -> bool;

    /// `null` setelah koneksi dibersihkan.
    #[wasm_bindgen(method, getter, js_name = peerConnection)]
    pub fn peer_connection(this: &DataConnection) -> Option<RtcPeerConnection>;

    #[wasm_bindgen(method, getter, js_name = dataChannel)]
    pub fn data_channel(this: &DataConnection) -> Option<RtcDataChannel>;

    #[wasm_bindgen(method, catch)]
    pub fn send(this: &DataConnection, data: &JsValue) -> Result<(), JsValue>;

    #[wasm_bindgen(method, catch)]
    pub fn close(this: &DataConnection) -> Result<(), JsValue>;

    #[wasm_bindgen(method, js_name = on)]
    fn conn_on(this: &DataConnection, ev: &str, cb: &Function);
}

impl Peer {
    /// Salinan referensi JS (extern type tidak otomatis `Clone`).
    pub fn dup(&self) -> Peer {
        let v: &JsValue = self.as_ref();
        v.clone().unchecked_into()
    }
}

impl DataConnection {
    pub fn dup(&self) -> DataConnection {
        let v: &JsValue = self.as_ref();
        v.clone().unchecked_into()
    }
}

/// Pustaka PeerJS sudah termuat (`window.Peer` ada)?
pub fn available() -> bool {
    web_sys::window().map(|w| Reflect::get(&w, &"Peer".into()).map(|v| v.is_function()).unwrap_or(false)).unwrap_or(false)
}

/* ---------- opsi ---------- */

/// URL STUN. Mode lokal ketat = tanpa server ICE sama sekali.
pub fn ice_urls(strict: bool) -> Vec<&'static str> {
    if strict {
        vec![]
    } else {
        config::STUN.to_vec()
    }
}

pub fn peer_options(host: &str, port: u16, path: &str, secure: bool, strict: bool) -> JsValue {
    // dibaca penjaga kandidat ICE di static/js/boot.js (mode lokal ketat = hanya jaringan lokal)
    if let Some(w) = web_sys::window() {
        let _ = Reflect::set(&w, &"__slStrict".into(), &JsValue::from_bool(strict));
    }
    let o = Object::new();
    let servers = Array::new();
    for u in ice_urls(strict) {
        let s = Object::new();
        let _ = Reflect::set(&s, &"urls".into(), &u.into());
        servers.push(&s);
    }
    let cfg = Object::new();
    let _ = Reflect::set(&cfg, &"iceServers".into(), &servers);
    for (k, v) in [
        ("host", JsValue::from_str(host)),
        ("port", JsValue::from_f64(f64::from(port))),
        ("path", JsValue::from_str(path)),
        ("secure", JsValue::from_bool(secure)),
        ("config", cfg.into()),
        ("debug", JsValue::from_f64(0.0)),
    ] {
        let _ = Reflect::set(&o, &k.into(), &v);
    }
    o.into()
}

/// `peer.connect(id, {serialization:'raw', reliable:true})`.
pub fn connect_raw(peer: &Peer, id: &str) -> Option<DataConnection> {
    let o = Object::new();
    let _ = Reflect::set(&o, &"serialization".into(), &"raw".into());
    let _ = Reflect::set(&o, &"reliable".into(), &JsValue::TRUE);
    peer.connect(id, &o)
}

/* ---------- galat ---------- */

/// Galat PeerJS: `ty` = `err.type` (mis. "timeout", "unavailable-id", "peer-unavailable").
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PeerErr {
    pub ty: Option<String>,
}

impl PeerErr {
    pub fn of(t: &str) -> PeerErr {
        PeerErr { ty: Some(t.to_string()) }
    }

    pub fn from_js(v: &JsValue) -> PeerErr {
        PeerErr { ty: Reflect::get(v, &"type".into()).ok().and_then(|t| t.as_string()) }
    }

    pub fn explain(&self) -> String {
        notice::explain(self.ty.as_deref())
    }
}

/* ---------- listener dengan pelepasan ---------- */

struct Sub {
    target: JsValue,
    ev: String,
    cb: Closure<dyn FnMut(JsValue)>,
}

/// Pemegang closure listener PeerJS. Saat di-drop, tiap listener dicabut (`off`) SEBELUM closure dibebaskan,
/// sehingga PeerJS tidak pernah memanggil closure yang sudah dibuang.
#[derive(Default)]
pub struct Subs {
    items: Vec<Sub>,
}

impl Subs {
    pub fn new() -> Subs {
        Subs::default()
    }

    pub fn peer(&mut self, p: &Peer, ev: &str, f: impl FnMut(JsValue) + 'static) {
        let cb = Closure::<dyn FnMut(JsValue)>::new(f);
        p.peer_on(ev, cb.as_ref().unchecked_ref());
        self.items.push(Sub { target: p.dup().into(), ev: ev.to_string(), cb });
    }

    pub fn conn(&mut self, c: &DataConnection, ev: &str, f: impl FnMut(JsValue) + 'static) {
        let cb = Closure::<dyn FnMut(JsValue)>::new(f);
        c.conn_on(ev, cb.as_ref().unchecked_ref());
        self.items.push(Sub { target: c.dup().into(), ev: ev.to_string(), cb });
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

impl Drop for Subs {
    fn drop(&mut self) {
        for s in self.items.drain(..) {
            if let Ok(off) = Reflect::get(&s.target, &"off".into()).and_then(|f| f.dyn_into::<Function>()) {
                let _ = off.call2(&s.target, &JsValue::from_str(&s.ev), s.cb.as_ref().unchecked_ref());
            }
        }
    }
}

/* ---------- kirim pesan kontrol ---------- */

/// `_tx`: kirim JSON bila kanal terbuka; galat kanal diabaikan (kanal tertutup).
pub fn tx(conn: &DataConnection, m: &super::msg::Msg) {
    if conn.open() {
        let _ = conn.send(&JsValue::from_str(&super::msg::to_json(m)));
    }
}

/* ---------- membuka peer ---------- */

/// `_open(id)`: buka peer di broker; resolve saat `open`, tolak saat `error` sebelum open atau timeout 12 dtk.
/// Mengembalikan `Subs` yang masih memegang listener open/error (tidak berbahaya setelah open) agar pemanggil bisa
/// menambah listener miliknya ke wadah yang sama.
pub async fn open_peer_at(id: &str, strict: bool, host: &str, port: u16, path: &str, secure: bool) -> Result<(Peer, Subs), PeerErr> {
    let opts = peer_options(host, port, path, secure, strict);
    let peer = Peer::new(id, &opts).map_err(|_| PeerErr::of("no-peerjs"))?;
    let settled = Rc::new(Cell::new(false));
    let once = Once::new();
    let mut subs = Subs::new();
    {
        let (s, o) = (settled.clone(), once.clone());
        subs.peer(&peer, "open", move |_| {
            if !s.replace(true) {
                o.resolve(&JsValue::UNDEFINED);
            }
        });
    }
    {
        let (s, o, p) = (settled.clone(), once.clone(), peer.dup());
        subs.peer(&peer, "error", move |e| {
            if !s.replace(true) {
                let _ = p.destroy();
                o.reject(&e);
            }
        });
    }
    {
        let (s, o, p) = (settled, once.clone(), peer.dup());
        after_ms(OPEN_TIMEOUT_MS, move || {
            if !s.replace(true) {
                let _ = p.destroy();
                let t = Object::new();
                let _ = Reflect::set(&t, &"type".into(), &"timeout".into());
                o.reject(&t);
            }
        });
    }
    match once.wait().await {
        Ok(_) => Ok((peer, subs)),
        Err(e) => Err(PeerErr::from_js(&e)),
    }
}

/// `_open(id)` ke broker publik `config::SIGNAL`.
pub async fn open_peer(id: &str, strict: bool) -> Result<(Peer, Subs), PeerErr> {
    let s = &config::SIGNAL;
    open_peer_at(id, strict, s.host, s.port, s.path, s.secure).await
}

/// Tunggu sampai `conn` terbuka atau gagal/ditutup; dipakai uji dan 4B. `Err(())` bila tertutup/galat/timeout.
pub async fn wait_open(conn: &DataConnection, subs: &mut Subs, timeout_ms: i32) -> Result<(), ()> {
    if conn.open() {
        return Ok(());
    }
    let once = Once::new();
    for ev in ["open", "close", "error"] {
        let o = once.clone();
        let ok = ev == "open";
        subs.conn(conn, ev, move |_| o.resolve(&JsValue::from_bool(ok)));
    }
    let o = once.clone();
    after_ms(timeout_ms, move || o.resolve(&JsValue::FALSE));
    match once.wait().await {
        Ok(v) if v.as_bool() == Some(true) => Ok(()),
        _ => Err(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ice_servers_follow_strict_mode() {
        assert!(ice_urls(true).is_empty());
        assert_eq!(ice_urls(false), vec!["stun:stun.l.google.com:19302", "stun:stun1.l.google.com:19302"]);
    }

    #[test]
    fn err_explain_uses_notice() {
        assert!(PeerErr::of("unavailable-id").explain().contains("tab lain"));
        assert!(PeerErr::of("no-peerjs").explain().contains("PeerJS"));
        assert!(PeerErr::default().explain().contains("tidak dikenal"));
    }
}
