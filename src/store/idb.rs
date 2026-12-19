//! IndexedDB `synclutio-session` v1 dengan store `meta` dan `blobs` (keyPath `id`), skema sama dengan versi JS.
//! Hanya hidup selama sesi: dihapus permanen saat keluar ruang (`wipe`), dan dibersihkan otomatis
//! pada kunjungan berikutnya bila tab sempat ditutup tanpa keluar.
use js_sys::{Array, Object, Promise, Reflect};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, IdbDatabase, IdbObjectStoreParameters, IdbOpenDbRequest, IdbRequest, IdbTransaction, IdbTransactionMode};

pub const DB: &str = "synclutio-session";
const META: &str = "meta";
const BLOBS: &str = "blobs";

/// Metadata item riwayat. Nama field di IDB sama dengan versi JS (`type`, `peerName`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Meta {
    pub id: String,
    pub dir: String,
    pub kind: String,
    pub name: String,
    pub size: f64,
    pub mime: Option<String>,
    #[serde(rename = "type")]
    pub type_: Option<String>,
    #[serde(rename = "peerName")]
    pub peer_name: Option<String>,
    pub at: f64,
    pub text: Option<String>,
    #[serde(default)]
    pub saved: bool,
}

/// Item yang dibaca kembali: metadata + blob (None untuk teks atau file keluar > 100 MB).
pub struct Stored {
    pub meta: Meta,
    pub blob: Option<Blob>,
}

thread_local! {
    static DBH: RefCell<Option<IdbDatabase>> = const { RefCell::new(None) };
}

fn err(msg: &str) -> JsValue {
    JsValue::from_str(msg)
}

/// Janji yang selesai saat `request` sukses (hasilnya request.result) atau gagal.
fn req_promise(req: &IdbRequest) -> Promise {
    let r = req.clone();
    Promise::new(&mut move |resolve, reject| {
        let rq = r.clone();
        let ok = Closure::once_into_js(move || {
            let v = rq.result().unwrap_or(JsValue::UNDEFINED);
            let _ = resolve.call1(&JsValue::NULL, &v);
        });
        let bad = Closure::once_into_js(move || {
            let _ = reject.call1(&JsValue::NULL, &JsValue::from_str("idb request error"));
        });
        r.set_onsuccess(Some(ok.unchecked_ref()));
        r.set_onerror(Some(bad.unchecked_ref()));
    })
}

/// Janji yang selesai saat transaksi complete; reject saat error/abort.
fn tx_promise(tx: &IdbTransaction) -> Promise {
    let t = tx.clone();
    Promise::new(&mut move |resolve, reject| {
        let ok = Closure::<dyn FnMut()>::new(move || {
            let _ = resolve.call0(&JsValue::NULL);
        });
        let rej2 = reject.clone();
        let bad = Closure::<dyn FnMut()>::new(move || {
            let _ = reject.call1(&JsValue::NULL, &JsValue::from_str("idb transaction error"));
        });
        let abort = Closure::<dyn FnMut()>::new(move || {
            let _ = rej2.call1(&JsValue::NULL, &JsValue::from_str("idb transaction aborted"));
        });
        t.set_oncomplete(Some(ok.as_ref().unchecked_ref()));
        t.set_onerror(Some(bad.as_ref().unchecked_ref()));
        t.set_onabort(Some(abort.as_ref().unchecked_ref()));
        // closure ini hanya hidup sebesar satu transaksi; dilepas agar JS yang memiliki
        ok.forget();
        bad.forget();
        abort.forget();
    })
}

async fn open() -> Result<IdbDatabase, JsValue> {
    if let Some(db) = DBH.with(|c| c.borrow().clone()) {
        return Ok(db);
    }
    let factory = web_sys::window().ok_or_else(|| err("no window"))?.indexed_db()?.ok_or_else(|| err("indexedDB tidak tersedia"))?;
    let req: IdbOpenDbRequest = factory.open_with_u32(DB, 1)?;
    let upgrade = Closure::once_into_js({
        let req = req.clone();
        move || {
            if let Ok(res) = req.result() {
                if let Ok(db) = res.dyn_into::<IdbDatabase>() {
                    let p = IdbObjectStoreParameters::new();
                    p.set_key_path(&JsValue::from_str("id"));
                    let _ = db.create_object_store_with_optional_parameters(META, &p);
                    let _ = db.create_object_store_with_optional_parameters(BLOBS, &p);
                }
            }
        }
    });
    req.set_onupgradeneeded(Some(upgrade.unchecked_ref()));
    let promise = Promise::new(&mut {
        let req = req.clone();
        move |resolve, reject| {
            let rq = req.clone();
            let ok = Closure::once_into_js(move || {
                let v = rq.result().unwrap_or(JsValue::UNDEFINED);
                let _ = resolve.call1(&JsValue::NULL, &v);
            });
            let rej2 = reject.clone();
            let bad = Closure::once_into_js(move || {
                let _ = reject.call1(&JsValue::NULL, &JsValue::from_str("idb open error"));
            });
            let blocked = Closure::once_into_js(move || {
                let _ = rej2.call1(&JsValue::NULL, &JsValue::from_str("blocked"));
            });
            req.set_onsuccess(Some(ok.unchecked_ref()));
            req.set_onerror(Some(bad.unchecked_ref()));
            req.set_onblocked(Some(blocked.unchecked_ref()));
        }
    });
    let db: IdbDatabase = JsFuture::from(promise).await?.dyn_into().map_err(|_| err("bukan IdbDatabase"))?;
    DBH.with(|c| *c.borrow_mut() = Some(db.clone()));
    Ok(db)
}

fn stores(names: &[&str]) -> JsValue {
    let a = Array::new();
    for n in names {
        a.push(&JsValue::from_str(n));
    }
    a.into()
}

/// Simpan metadata (+ blob bila ada) dalam satu transaksi.
pub async fn save(meta: &Meta, blob: Option<&Blob>) -> Result<(), JsValue> {
    let db = open().await?;
    let names: &[&str] = if blob.is_some() { &[META, BLOBS] } else { &[META] };
    let tx = db.transaction_with_str_sequence_and_mode(&stores(names), IdbTransactionMode::Readwrite)?;
    let v = serde_wasm_bindgen::to_value(meta).map_err(|e| err(&e.to_string()))?;
    tx.object_store(META)?.put(&v)?;
    if let Some(b) = blob {
        let o = Object::new();
        Reflect::set(&o, &"id".into(), &JsValue::from_str(&meta.id))?;
        Reflect::set(&o, &"blob".into(), b)?;
        tx.object_store(BLOBS)?.put(&o)?;
    }
    JsFuture::from(tx_promise(&tx)).await.map(|_| ())
}

/// Gabungkan `props` (objek) ke metadata item `id` bila ada. Galat ditelan (padanan JS: `.catch(() => {})`).
pub async fn patch(id: &str, props: &JsValue) {
    let _ = patch_inner(id, props).await;
}

async fn patch_inner(id: &str, props: &JsValue) -> Result<(), JsValue> {
    let db = open().await?;
    let tx = db.transaction_with_str_and_mode(META, IdbTransactionMode::Readwrite)?;
    let store = tx.object_store(META)?;
    let get = store.get(&JsValue::from_str(id))?;
    let props = props.clone();
    // put dilakukan di dalam callback onsuccess agar transaksi pasti masih aktif
    let on_get = Closure::once_into_js({
        let get = get.clone();
        let store = store.clone();
        move || {
            if let Ok(cur) = get.result() {
                if cur.is_object() {
                    let merged = Object::assign(&Object::new(), cur.unchecked_ref());
                    let merged = Object::assign(&merged, props.unchecked_ref());
                    let _ = store.put(&merged);
                }
            }
        }
    });
    get.set_onsuccess(Some(on_get.unchecked_ref()));
    JsFuture::from(tx_promise(&tx)).await.map(|_| ())
}

pub async fn patch_saved(id: &str, saved: bool) {
    let o = Object::new();
    if Reflect::set(&o, &"saved".into(), &JsValue::from_bool(saved)).is_ok() {
        patch(id, &o).await;
    }
}

/// Hapus hanya salinan (blob) item `id`; metadata tetap ada sehingga item masih tampil di riwayat.
pub async fn drop_blob(id: &str) {
    let _ = drop_blob_inner(id).await;
}

async fn drop_blob_inner(id: &str) -> Result<(), JsValue> {
    let db = open().await?;
    let tx = db.transaction_with_str_and_mode(BLOBS, IdbTransactionMode::Readwrite)?;
    tx.object_store(BLOBS)?.delete(&JsValue::from_str(id))?;
    JsFuture::from(tx_promise(&tx)).await.map(|_| ())
}

/// Salinan yang aman dilepas saat ruang menipis: keluaran (file asli masih ada di pengirim)
/// dan masuk yang sudah diunduh. Salinan masuk yang belum diunduh tidak pernah dilepas.
pub async fn releasable() -> Vec<super::quota::Held> {
    let Ok(all) = load_all().await else { return Vec::new() };
    all.into_iter()
        .filter_map(|s| {
            let b = s.blob?;
            if s.meta.dir == "out" || s.meta.saved {
                Some(super::quota::Held { id: s.meta.id, size: b.size(), at: s.meta.at })
            } else {
                None
            }
        })
        .collect()
}

pub async fn del(id: &str) {
    let _ = del_inner(id).await;
}

async fn del_inner(id: &str) -> Result<(), JsValue> {
    let db = open().await?;
    let tx = db.transaction_with_str_sequence_and_mode(&stores(&[META, BLOBS]), IdbTransactionMode::Readwrite)?;
    let k = JsValue::from_str(id);
    tx.object_store(META)?.delete(&k)?;
    tx.object_store(BLOBS)?.delete(&k)?;
    JsFuture::from(tx_promise(&tx)).await.map(|_| ())
}

/// Seluruh riwayat, terurut menurut waktu (lama ke baru).
pub async fn load_all() -> Result<Vec<Stored>, JsValue> {
    let db = open().await?;
    let tx = db.transaction_with_str_sequence_and_mode(&stores(&[META, BLOBS]), IdbTransactionMode::Readonly)?;
    let m = tx.object_store(META)?.get_all()?;
    let b = tx.object_store(BLOBS)?.get_all()?;
    let metas = JsFuture::from(req_promise(&m)).await?;
    let blobs = JsFuture::from(req_promise(&b)).await?;
    let mut by_id: std::collections::HashMap<String, Blob> = std::collections::HashMap::new();
    for x in Array::from(&blobs).iter() {
        let id = Reflect::get(&x, &"id".into()).ok().and_then(|v| v.as_string());
        let blob = Reflect::get(&x, &"blob".into()).ok().and_then(|v| v.dyn_into::<Blob>().ok());
        if let (Some(id), Some(blob)) = (id, blob) {
            by_id.insert(id, blob);
        }
    }
    let mut out: Vec<Stored> = Array::from(&metas)
        .iter()
        .filter_map(|v| serde_wasm_bindgen::from_value::<Meta>(v).ok())
        .map(|meta| {
            let blob = by_id.remove(&meta.id);
            Stored { meta, blob }
        })
        .collect();
    out.sort_by(|a, c| a.meta.at.partial_cmp(&c.meta.at).unwrap_or(std::cmp::Ordering::Equal));
    Ok(out)
}

/// Hapus seluruh database sesi secara permanen. Selalu selesai (sukses, galat, atau terblokir).
pub async fn wipe() {
    if let Some(db) = DBH.with(|c| c.borrow_mut().take()) {
        db.close();
    }
    let Some(factory) = web_sys::window().and_then(|w| w.indexed_db().ok().flatten()) else { return };
    let Ok(req) = factory.delete_database(DB) else { return };
    let p = Promise::new(&mut move |resolve, _reject| {
        let done = Closure::<dyn FnMut()>::new(move || {
            let _ = resolve.call0(&JsValue::NULL);
        });
        req.set_onsuccess(Some(done.as_ref().unchecked_ref()));
        req.set_onerror(Some(done.as_ref().unchecked_ref()));
        req.set_onblocked(Some(done.as_ref().unchecked_ref()));
        done.forget();
    });
    let _ = JsFuture::from(p).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_field_names_match_js_schema() {
        let m = Meta { id: "a".into(), type_: Some("image".into()), peer_name: Some("X".into()), ..Default::default() };
        let v: serde_json::Value = serde_json::to_value(&m).unwrap();
        assert_eq!(v["type"], "image");
        assert_eq!(v["peerName"], "X");
        assert!(v.get("type_").is_none() && v.get("peer_name").is_none());
    }

    #[test]
    fn meta_reads_old_js_records() {
        // rekaman yang ditulis versi JS lama (tanpa field opsional) tetap terbaca
        let j = r#"{"id":"k:1","dir":"in","kind":"file","name":"a.png","size":12,"mime":"image/png","type":"image","peerName":"HP","at":1700000000000,"saved":true}"#;
        let m: Meta = serde_json::from_str(j).unwrap();
        assert_eq!(m.peer_name.as_deref(), Some("HP"));
        assert!(m.saved && m.text.is_none());
    }
}
