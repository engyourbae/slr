//! Pemantau kuota penyimpanan dan aturan pelepasan salinan riwayat (Self-Cleaning Storage).
//! Aturannya fungsi murni sehingga bisa diuji native; hanya `estimate` yang menyentuh browser.
//! Pengiriman dan penerimaan TIDAK dibatasi apa pun: yang diatur hanya salinan riwayat di IndexedDB.
use js_sys::{Function, Promise, Reflect};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

/// Sisa ruang minimal yang dijaga setelah menyimpan sebuah salinan.
pub const RESERVE_BYTES: f64 = 150e6;
/// Di bawah sisa ini perangkat dianggap menipis.
pub const LOW_FREE_BYTES: f64 = 300e6;

/// Salinan tersimpan yang boleh dilepas bila ruang menipis.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub id: String,
    pub size: f64,
    pub at: f64,
}

/// Sisa ruang (tidak pernah negatif).
pub fn free(usage: f64, quota: f64) -> f64 {
    (quota - usage).max(0.0)
}

/// Kuota tidak diketahui (0 atau tidak valid) dianggap tidak menipis.
pub fn is_low(usage: f64, quota: f64) -> bool {
    quota > 0.0 && free(usage, quota) < LOW_FREE_BYTES
}

/// Muatkah salinan `size` byte sambil menyisakan `RESERVE_BYTES`? Kuota tidak diketahui = ya.
pub fn can_keep(size: f64, usage: f64, quota: f64) -> bool {
    if !(quota > 0.0) {
        return true;
    }
    free(usage, quota) - size >= RESERVE_BYTES
}

/// Kekurangan ruang (byte) agar salinan `size` byte muat; 0 bila sudah cukup.
pub fn shortfall(size: f64, usage: f64, quota: f64) -> f64 {
    if !(quota > 0.0) {
        return 0.0;
    }
    (size + RESERVE_BYTES - free(usage, quota)).max(0.0)
}

/// Pilih salinan paling lama lebih dulu sampai ruang yang dibebaskan >= `need`.
/// Mengembalikan (id yang dilepas, total byte yang dibebaskan).
pub fn plan_release(held: &[Held], need: f64) -> (Vec<String>, f64) {
    if !(need > 0.0) {
        return (Vec::new(), 0.0);
    }
    let mut order: Vec<&Held> = held.iter().collect();
    order.sort_by(|a, b| a.at.partial_cmp(&b.at).unwrap_or(std::cmp::Ordering::Equal));
    let mut ids = Vec::new();
    let mut freed = 0.0;
    for h in order {
        if freed >= need {
            break;
        }
        ids.push(h.id.clone());
        freed += h.size;
    }
    (ids, freed)
}

/// `(usage, quota)` dari `navigator.storage.estimate()`; None bila tidak didukung.
pub async fn estimate() -> Option<(f64, f64)> {
    let nav: JsValue = web_sys::window()?.navigator().into();
    let storage = Reflect::get(&nav, &"storage".into()).ok()?;
    if storage.is_undefined() || storage.is_null() {
        return None;
    }
    let f = Reflect::get(&storage, &"estimate".into()).ok()?.dyn_into::<Function>().ok()?;
    let p = f.call0(&storage).ok()?;
    let v = JsFuture::from(Promise::from(p)).await.ok()?;
    let usage = Reflect::get(&v, &"usage".into()).ok()?.as_f64()?;
    let quota = Reflect::get(&v, &"quota".into()).ok()?.as_f64()?;
    Some((usage, quota))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(id: &str, size: f64, at: f64) -> Held {
        Held { id: id.into(), size, at }
    }

    #[test]
    fn free_never_negative() {
        assert_eq!(free(100.0, 400.0), 300.0);
        assert_eq!(free(500.0, 400.0), 0.0);
    }

    #[test]
    fn low_threshold_and_unknown_quota() {
        assert!(is_low(9.8e9, 10e9)); // sisa 200 MB
        assert!(!is_low(5e9, 10e9)); // sisa 5 GB
        assert!(!is_low(1.0, 0.0)); // kuota tidak diketahui
    }

    #[test]
    fn can_keep_respects_reserve() {
        // sisa 1 GB: salinan 800 MB menyisakan 200 MB (>= 150 MB) = muat
        assert!(can_keep(800e6, 9e9, 10e9));
        // salinan 900 MB menyisakan 100 MB (< 150 MB) = tidak muat
        assert!(!can_keep(900e6, 9e9, 10e9));
        assert!(can_keep(5e12, 0.0, 0.0)); // kuota tidak diketahui = jangan menghalangi
    }

    #[test]
    fn shortfall_matches_can_keep() {
        assert_eq!(shortfall(800e6, 9e9, 10e9), 0.0);
        assert_eq!(shortfall(900e6, 9e9, 10e9), 50e6);
        assert_eq!(shortfall(1.0, 1.0, 0.0), 0.0);
    }

    #[test]
    fn release_oldest_first_and_stops_when_enough() {
        let held = vec![h("baru", 300.0, 30.0), h("lama", 200.0, 10.0), h("tengah", 100.0, 20.0)];
        let (ids, freed) = plan_release(&held, 250.0);
        assert_eq!(ids, vec!["lama", "tengah"]);
        assert_eq!(freed, 300.0);
    }

    #[test]
    fn release_reports_when_not_enough() {
        let held = vec![h("a", 50.0, 1.0), h("b", 50.0, 2.0)];
        let (ids, freed) = plan_release(&held, 500.0);
        assert_eq!(ids.len(), 2);
        assert!(freed < 500.0);
    }

    #[test]
    fn release_nothing_when_no_need_or_nan() {
        let held = vec![h("a", 50.0, 1.0)];
        assert_eq!(plan_release(&held, 0.0), (Vec::new(), 0.0));
        assert_eq!(plan_release(&held, f64::NAN), (Vec::new(), 0.0));
        assert_eq!(plan_release(&[], 10.0), (Vec::new(), 0.0));
    }

    #[test]
    fn release_tolerates_nan_timestamps() {
        let held = vec![h("a", 10.0, f64::NAN), h("b", 10.0, 1.0)];
        let (ids, _) = plan_release(&held, 15.0);
        assert_eq!(ids.len(), 2);
    }
}
