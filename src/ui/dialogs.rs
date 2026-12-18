//! Perilaku umum <dialog>: ketuk latar menutup (kecuali #dlg-ask), tombol [data-close] menutup.
use crate::util::dom::{on, qsa, qsa_in};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlDialogElement};

pub fn open(id: &str) {
    if let Some(d) = crate::util::dom::by_id_as::<HtmlDialogElement>(id) {
        if !d.open() {
            let _ = d.show_modal();
        }
    }
}

pub fn close(id: &str) {
    if let Some(d) = crate::util::dom::by_id_as::<HtmlDialogElement>(id) {
        d.close();
    }
}

pub fn init() {
    for d in qsa("dialog") {
        let Ok(dlg) = d.clone().dyn_into::<HtmlDialogElement>() else { continue };
        let me = dlg.clone();
        on(&d, "click", move |e| {
            let hit_backdrop = e.target().map(|t| {
                let a: &JsValue = t.as_ref();
                let b: &JsValue = me.as_ref();
                a == b
            });
            if hit_backdrop == Some(true) && me.id() != "dlg-ask" {
                me.close();
            }
        });
        for b in qsa_in(&d, "[data-close]") {
            let me = dlg.clone();
            on(&b, "click", move |_| me.close());
        }
    }
    let _: Option<Element> = None;
}
