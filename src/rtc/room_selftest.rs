//! Harness pengujian `Room` di browser sungguhan (fitur `selftest`, HANYA untuk `e2e/room-selftest.mjs`).
//! TIDAK ikut build produksi.
use super::room::{JoinRequest, Room, RoomOpts, RoomStatus};
use super::snapshot::Snapshot;
use js_sys::{Array, Object, Reflect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Blob, File};

fn set(o: &Object, k: &str, v: JsValue) {
    let _ = Reflect::set(o, &k.into(), &v);
}

fn str_arr(list: impl IntoIterator<Item = String>) -> JsValue {
    let a = Array::new();
    for s in list {
        a.push(&JsValue::from_str(&s));
    }
    a.into()
}

fn parse_targets(v: &JsValue) -> Option<Vec<String>> {
    if !Array::is_array(v) {
        return None;
    }
    let out: Vec<String> = Array::from(v).iter().filter_map(|x| x.as_string()).collect();
    (!out.is_empty()).then_some(out)
}

#[derive(Default)]
struct Events {
    new_requests: Vec<(String, String, Option<String>)>,
    pending: HashMap<String, JoinRequest>,
    sas_host: Option<String>,
    notices: Vec<String>,
    last_error: Option<String>,
}

#[wasm_bindgen]
pub struct TestRoom {
    room: Room,
    ev: Rc<RefCell<Events>>,
}

#[wasm_bindgen]
impl TestRoom {
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, approve: bool, host: &str, port: u16) -> TestRoom {
        let room = Room::new(name, RoomOpts { strict: false, approve });
        room.use_signal(host, port, "/", false);
        let ev = Rc::new(RefCell::new(Events::default()));
        {
            let ev = ev.clone();
            room.on_status(move |s, info| {
                if s == RoomStatus::Error {
                    ev.borrow_mut().last_error = info;
                }
            });
        }
        {
            let ev = ev.clone();
            room.on_request(move |req| {
                let mut e = ev.borrow_mut();
                e.new_requests.push((req.id.clone(), req.name.clone(), req.sas.clone()));
                e.pending.insert(req.id.clone(), req);
            });
        }
        {
            let ev = ev.clone();
            room.on_sas(move |se| {
                if se.is_host {
                    ev.borrow_mut().sas_host = se.sas;
                }
            });
        }
        {
            let ev = ev.clone();
            room.on_notice(move |m| {
                ev.borrow_mut().notices.push(m.to_string());
            });
        }
        {
            let ev = ev.clone();
            room.on_gone(move |id| {
                ev.borrow_mut().pending.remove(id);
            });
        }
        TestRoom { room, ev }
    }

    pub async fn host(&self) -> Result<String, JsValue> {
        self.room.host().await.map_err(|e| JsValue::from_str(&e.explain()))
    }

    pub async fn join(&self, code: &str) -> Result<(), JsValue> {
        self.room.join(code).await.map_err(|e| JsValue::from_str(&e.explain()))
    }

    pub async fn resume(&self, snapshot_json: &str) -> Result<(), JsValue> {
        let snap = Snapshot::from_json(snapshot_json).ok_or_else(|| JsValue::from_str("snapshot tidak valid"))?;
        self.room.resume(&snap).await.map_err(|e| JsValue::from_str(&e.explain()))
    }

    pub async fn exit(&self) {
        self.room.exit().await;
    }

    pub fn leave(&self, silent: bool) {
        self.room.leave(silent);
    }

    pub fn status(&self) -> String {
        self.room.status().as_str().to_string()
    }

    pub fn last_error(&self) -> Option<String> {
        self.ev.borrow().last_error.clone()
    }

    pub fn peer_id(&self) -> Option<String> {
        self.room.peer_id()
    }

    pub fn code(&self) -> Option<String> {
        self.room.code()
    }

    pub fn snapshot_json(&self) -> String {
        self.room.snapshot().to_json()
    }

    pub fn sas_host(&self) -> Option<String> {
        self.ev.borrow().sas_host.clone()
    }

    pub fn devices(&self) -> JsValue {
        let a = Array::new();
        for d in self.room.devices() {
            let o = Object::new();
            set(&o, "id", d.id.into());
            set(&o, "name", d.name.into());
            set(&o, "role", d.role.as_str().into());
            set(&o, "kind", d.kind.map(|k| JsValue::from_str(k.as_str())).unwrap_or(JsValue::NULL));
            set(&o, "sas", d.sas.map(JsValue::from).unwrap_or(JsValue::NULL));
            a.push(&o);
        }
        a.into()
    }

    pub fn approved_ids(&self) -> JsValue {
        str_arr(self.room.approved_ids())
    }

    pub fn known_ids(&self) -> JsValue {
        str_arr(self.room.known_ids())
    }

    pub fn take_requests(&self) -> JsValue {
        let list = std::mem::take(&mut self.ev.borrow_mut().new_requests);
        let a = Array::new();
        for (id, name, sas) in list {
            let o = Object::new();
            set(&o, "id", id.into());
            set(&o, "name", name.into());
            set(&o, "sas", sas.map(JsValue::from).unwrap_or(JsValue::NULL));
            a.push(&o);
        }
        a.into()
    }

    pub fn approve(&self, id: &str) -> bool {
        let req = self.ev.borrow_mut().pending.remove(id);
        match req {
            Some(r) => {
                r.approve();
                true
            }
            None => false,
        }
    }

    pub fn deny(&self, id: &str) -> bool {
        let req = self.ev.borrow_mut().pending.remove(id);
        match req {
            Some(r) => {
                r.deny();
                true
            }
            None => false,
        }
    }

    pub fn take_notices(&self) -> JsValue {
        let list = std::mem::take(&mut self.ev.borrow_mut().notices);
        str_arr(list)
    }

    pub fn send_files(&self, files: Array, target_ids: JsValue) -> JsValue {
        let list: Vec<File> = files.iter().filter_map(|v| v.dyn_into::<File>().ok()).collect();
        let targets = parse_targets(&target_ids);
        let sent = self.room.send_files(list, targets.as_deref());
        str_arr(sent.into_iter().map(|it| it.id))
    }

    pub fn send_text(&self, text: &str, target_ids: JsValue) -> Option<String> {
        let targets = parse_targets(&target_ids);
        self.room.send_text(text, targets.as_deref()).map(|it| it.id)
    }

    pub fn cancel(&self, id: &str) {
        self.room.cancel(id);
    }

    pub fn remove(&self, id: &str) {
        self.room.remove(id);
    }

    pub fn items(&self) -> JsValue {
        let a = Array::new();
        for it in self.room.items() {
            let o = Object::new();
            set(&o, "id", it.id.into());
            set(&o, "dir", it.dir.as_str().into());
            set(&o, "kind", it.kind.as_str().into());
            set(&o, "name", it.name.into());
            set(&o, "size", JsValue::from_f64(it.size));
            set(&o, "bytes", JsValue::from_f64(it.bytes));
            set(&o, "state", it.state.as_str().into());
            set(&o, "error", it.error.map(JsValue::from).unwrap_or(JsValue::NULL));
            set(&o, "text", it.text.map(JsValue::from).unwrap_or(JsValue::NULL));
            set(&o, "peerName", it.peer_name.into());
            a.push(&o);
        }
        a.into()
    }

    pub fn item_blob(&self, id: &str) -> Option<Blob> {
        self.room.blob_of(id)
    }
}
