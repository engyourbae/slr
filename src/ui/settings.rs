//! Pengaturan: tema, nama perangkat, persetujuan perangkat baru, mode lokal ketat.
use crate::util::dom::{by_id_as, on_id, qsa, toast};
use crate::util::storage::{self, Area};
use crate::util::{device::guess_device_name, text::clean_label, theme};
use wasm_bindgen::JsCast;
use web_sys::{HtmlInputElement, HtmlDialogElement};

pub fn name() -> String {
    storage::get::<String>(Area::Local, "name").filter(|s| !s.is_empty()).unwrap_or_else(guess_device_name)
}

/// Host harus menekan Izinkan sebelum perangkat lain masuk (bawaan: aktif).
pub fn approve() -> bool {
    storage::get::<bool>(Area::Local, "approve") != Some(false)
}

/// Tanpa STUN, hanya jaringan yang sama (bawaan: mati).
pub fn strict() -> bool {
    storage::get::<bool>(Area::Local, "strict") == Some(true)
}

pub fn init() {
    on_id("btn-settings", "click", |_| {
        if let Some(i) = by_id_as::<HtmlInputElement>("set-name") {
            i.set_value(&name());
        }
        if let Some(i) = by_id_as::<HtmlInputElement>("set-approve") {
            i.set_checked(approve());
        }
        if let Some(i) = by_id_as::<HtmlInputElement>("set-strict") {
            i.set_checked(strict());
        }
        let cur = theme::current();
        for r in qsa("input[name=\"theme\"]") {
            if let Ok(r) = r.dyn_into::<HtmlInputElement>() {
                r.set_checked(r.value() == cur);
            }
        }
        if let Some(d) = by_id_as::<HtmlDialogElement>("dlg-set") {
            let _ = d.show_modal();
        }
    });
    on_id("set-form", "submit", |_| {
        let typed = by_id_as::<HtmlInputElement>("set-name").map(|i| i.value()).unwrap_or_default();
        storage::set(Area::Local, "name", &clean_label(&typed, &guess_device_name()));
        storage::set(Area::Local, "approve", &by_id_as::<HtmlInputElement>("set-approve").map(|i| i.checked()).unwrap_or(true));
        storage::set(Area::Local, "strict", &by_id_as::<HtmlInputElement>("set-strict").map(|i| i.checked()).unwrap_or(false));
        toast("Pengaturan disimpan", false, 2600);
    });
    for r in qsa("input[name=\"theme\"]") {
        let Ok(radio) = r.dyn_into::<HtmlInputElement>() else { continue };
        let me = radio.clone();
        crate::util::dom::on(&radio, "change", move |_| theme::set(&me.value()));
    }
}
