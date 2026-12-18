//! localStorage / sessionStorage dengan awalan `sl.` dan nilai JSON, kompatibel dengan versi JS lama
//! (mis. `sl.theme` berisi `"dark"`, dibaca juga oleh static/js/theme.js sebelum cat pertama).
use serde::{de::DeserializeOwned, Serialize};
use wasm_bindgen::JsValue;
use web_sys::Storage;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Area {
    /// Bertahan lintas sesi (tema, nama perangkat, pengaturan).
    Local,
    /// Per-tab: bertahan saat refresh, hilang saat tab ditutup (snapshot sesi ruang).
    Session,
}

fn backing(area: Area) -> Option<Storage> {
    let w = web_sys::window()?;
    match area {
        Area::Local => w.local_storage().ok().flatten(),
        Area::Session => w.session_storage().ok().flatten(),
    }
}

fn full(key: &str) -> String {
    format!("sl.{key}")
}

/// Teks mentah (JSON) atau None bila tidak ada / penyimpanan diblokir.
pub fn get_raw(area: Area, key: &str) -> Option<String> {
    backing(area)?.get_item(&full(key)).ok().flatten()
}

pub fn get<T: DeserializeOwned>(area: Area, key: &str) -> Option<T> {
    let raw = get_raw(area, key)?;
    let v = js_sys::JSON::parse(&raw).ok()?;
    serde_wasm_bindgen::from_value(v).ok()
}

/// true bila tersimpan. False bila penyimpanan diblokir/penuh (pemanggil boleh mengabaikan).
pub fn set<T: Serialize>(area: Area, key: &str, val: &T) -> bool {
    let Some(st) = backing(area) else { return false };
    let Ok(v) = serde_wasm_bindgen::to_value(val) else { return false };
    let Ok(s) = js_sys::JSON::stringify(&v) else { return false };
    let s: String = s.into();
    st.set_item(&full(key), &s).is_ok()
}

/// Simpan teks (JSON) apa adanya. True bila tersimpan.
pub fn set_raw(area: Area, key: &str, raw: &str) -> bool {
    backing(area).map(|st| st.set_item(&full(key), raw).is_ok()).unwrap_or(false)
}

pub fn remove(area: Area, key: &str) {
    if let Some(st) = backing(area) {
        let _ = st.remove_item(&full(key));
    }
}

pub fn has(area: Area, key: &str) -> bool {
    get_raw(area, key).is_some()
}

/// Untuk panggilan yang hanya butuh JsValue mentah.
pub fn get_js(area: Area, key: &str) -> Option<JsValue> {
    js_sys::JSON::parse(&get_raw(area, key)?).ok()
}
