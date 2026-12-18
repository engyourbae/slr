//! Accordion eksklusif: membuka satu menutup yang lain; animasi lewat grid-template-rows di CSS (.acc-p).
use crate::util::dom::{by_id, on, qsa, qsa_in, toggle_class};
use wasm_bindgen::JsCast;
use web_sys::Element;

pub fn set(item: &Element, open: bool) {
    toggle_class(item, "open", open);
    if let Ok(Some(b)) = item.query_selector(".acc-b") {
        let _ = b.set_attribute("aria-expanded", if open { "true" } else { "false" });
    }
    if let Ok(Some(p)) = item.query_selector(".acc-p") {
        let _ = p.toggle_attribute_with_force("inert", !open);
    }
}

pub fn set_by_id(id: &str, open: bool) {
    if let Some(i) = by_id(id) {
        set(&i, open);
    }
}

pub fn init() {
    for acc in qsa(".acc") {
        for i in qsa_in(&acc, ".acc-i") {
            let open = i.class_list().contains("open");
            set(&i, open);
        }
        let root = acc.clone();
        on(&acc, "click", move |e| {
            let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
            let Ok(Some(b)) = target.closest(".acc-b") else { return };
            if !root.contains(Some(&b)) {
                return;
            }
            let Ok(Some(item)) = b.closest(".acc-i") else { return };
            let open = !item.class_list().contains("open");
            for other in qsa_in(&root, ".acc-i.open") {
                if other != item {
                    set(&other, false);
                }
            }
            set(&item, open);
        });
    }
}
