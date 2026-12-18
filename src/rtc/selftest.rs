//! Uji dua-peer di browser sungguhan (fitur `selftest`, HANYA untuk e2e/rtc-selftest.mjs; tidak ikut build produksi).
//! Membuktikan: binding PeerJS, `open_peer_at`, `Subs`, hello/File/End lewat `msg`, `drain` (backpressure), `sas_of`
//! (kedua ujung harus sama), `link_kind`, dan integritas byte lewat checksum FNV-1a.
use super::chan::{drain, HIGH};
use super::msg::{self, Msg, Role};
use super::once::Once;
use super::peerjs::{connect_raw, open_peer_at, tx, wait_open, DataConnection};
use super::sas::sas_of;
use super::stats::link_kind;
use super::xfer::{next_range, Chunk, Incoming};
use crate::config::CHUNK;
use crate::util::timer::{after_ms, sleep};
use js_sys::{ArrayBuffer, Object, Reflect, Uint8Array};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::prelude::*;

fn fnv(mut h: u32, bytes: &[u8]) -> u32 {
    for b in bytes {
        h ^= u32::from(*b);
        h = h.wrapping_mul(16_777_619);
    }
    h
}

#[derive(Default)]
struct St {
    hello: Option<(String, Role)>,
    inc: Option<Incoming>,
    sum: u32,
    ended: bool,
    errors: Vec<String>,
}

fn set(o: &Object, k: &str, v: JsValue) {
    let _ = Reflect::set(o, &k.into(), &v);
}

/// role: "listen" (menunggu koneksi masuk, penerima) atau "dial" (menyambung ke `other_id`, pengirim `bytes` byte).
#[wasm_bindgen]
pub async fn selftest(role: &str, my_id: &str, other_id: &str, host: &str, port: u16, bytes: f64) -> Result<JsValue, JsValue> {
    let dial = role == "dial";
    let (peer, mut subs) = open_peer_at(my_id, false, host, port, "/", false).await.map_err(|e| JsValue::from_str(&format!("open: {:?}", e.ty)))?;

    let conn_cell: Rc<RefCell<Option<DataConnection>>> = Rc::new(RefCell::new(None));
    let got_conn = Once::new();
    if dial {
        let c = connect_raw(&peer, other_id).ok_or_else(|| JsValue::from_str("connect: undefined"))?;
        *conn_cell.borrow_mut() = Some(c);
        got_conn.resolve(&JsValue::TRUE);
    } else {
        let (cc, g) = (conn_cell.clone(), got_conn.clone());
        subs.peer(&peer, "connection", move |c| {
            *cc.borrow_mut() = Some(c.unchecked_into());
            g.resolve(&JsValue::TRUE);
        });
        let g = got_conn.clone();
        after_ms(40_000, move || g.resolve(&JsValue::FALSE));
    }
    if got_conn.wait().await?.as_bool() != Some(true) {
        return Err("tidak ada koneksi masuk".into());
    }
    let conn = conn_cell.borrow().as_ref().map(|c| c.dup()).ok_or("conn")?;

    let st = Rc::new(RefCell::new(St::default()));
    let ended = Once::new();
    {
        let (st, ended) = (st.clone(), ended.clone());
        subs.conn(&conn, "data", move |d| {
            let mut s = st.borrow_mut();
            if let Some(txt) = d.as_string() {
                match msg::parse(&txt) {
                    Some(Msg::Hello { name, role }) => s.hello = Some((name, role)),
                    Some(Msg::File { size, .. }) => s.inc = Some(Incoming::new(size)),
                    Some(Msg::End { .. }) => {
                        let ok = s.inc.as_ref().map(|i| i.on_end());
                        if ok != Some(Ok(())) {
                            s.errors.push(format!("end: {ok:?}"));
                        }
                        s.ended = true;
                        ended.resolve(&JsValue::TRUE);
                    }
                    other => s.errors.push(format!("pesan tak terduga: {other:?}")),
                }
            } else if let Some(ab) = d.dyn_ref::<ArrayBuffer>() {
                let v = Uint8Array::new(ab).to_vec();
                s.sum = fnv(if s.sum == 0 { 2_166_136_261 } else { s.sum }, &v);
                match s.inc.as_mut().map(|i| i.on_chunk(v.len())) {
                    Some(Chunk::Ok) => {}
                    other => s.errors.push(format!("chunk: {other:?}")),
                }
            } else {
                s.errors.push("tipe data tak dikenal".into());
            }
        });
    }
    wait_open(&conn, &mut subs, 25_000).await.map_err(|_| JsValue::from_str("kanal tidak terbuka"))?;
    tx(&conn, &Msg::Hello { name: format!("selftest-{role}"), role: if dial { Role::Guest } else { Role::Host } });
    let pc = conn.peer_connection().ok_or("peerConnection null")?;
    let sas = sas_of(&pc).await;

    let mut kind = None;
    for _ in 0..6 {
        kind = link_kind(&pc).await;
        if kind.is_some() {
            break;
        }
        sleep(500).await;
    }
    let out = Object::new();
    set(&out, "role", role.into());
    let mut max_buf = 0u32;
    let mut sent_sum = 2_166_136_261u32;
    if dial {
        let dc = conn.data_channel().ok_or("dataChannel null")?;
        tx(&conn, &Msg::File { id: "selftest-file".into(), name: "x.bin".into(), size: bytes, mime: "application/octet-stream".into() });
        let (mut off, mut idx) = (0.0f64, 0u32);
        while let Some((a, b)) = next_range(off, bytes, CHUNK) {
            drain(&dc).await;
            let n = (b - a) as usize;
            let buf: Vec<u8> = (0..n).map(|i| ((idx as usize).wrapping_mul(131).wrapping_add(i.wrapping_mul(7)) & 0xff) as u8).collect();
            sent_sum = fnv(sent_sum, &buf);
            conn.send(&Uint8Array::from(buf.as_slice()).buffer().into())?;
            max_buf = max_buf.max(dc.buffered_amount());
            off = b;
            idx += 1;
        }
        tx(&conn, &Msg::End { id: "selftest-file".into() });
        for _ in 0..200 {
            if dc.buffered_amount() == 0 {
                break;
            }
            sleep(50).await;
        }
        set(&out, "sum", JsValue::from_f64(f64::from(sent_sum)));
        set(&out, "maxBuffered", JsValue::from_f64(f64::from(max_buf)));
        set(&out, "highWater", JsValue::from_f64(f64::from(HIGH)));
        sleep(800).await;
    } else {
        let e2 = ended.clone();
        after_ms(60_000, move || e2.resolve(&JsValue::FALSE));
        if ended.wait().await?.as_bool() != Some(true) {
            return Err("timeout menunggu end".into());
        }
        sleep(300).await;
        let s = st.borrow();
        set(&out, "sum", JsValue::from_f64(f64::from(s.sum)));
        set(&out, "got", JsValue::from_f64(s.inc.as_ref().map(|i| i.got).unwrap_or(-1.0)));
    }
    set(&out, "sas", sas.map(|s| JsValue::from_str(&s)).unwrap_or(JsValue::NULL));
    set(&out, "kind", kind.map(|k| JsValue::from_str(k.as_str())).unwrap_or(JsValue::NULL));
    {
        let s = st.borrow();
        set(&out, "hello", s.hello.as_ref().map(|(n, r)| JsValue::from_str(&format!("{n}/{}", r.as_str()))).unwrap_or(JsValue::NULL));
        set(&out, "errors", JsValue::from_str(&s.errors.join("; ")));
    }
    let _ = conn.close();
    let _ = peer.destroy();
    drop(subs);
    Ok(out.into())
}
