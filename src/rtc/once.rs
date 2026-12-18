//! Jembatan Promise satu-kali: closure memanggil `resolve`/`reject`, kode async menunggu dengan `wait()`.
//! Dipakai agar tidak perlu crate `futures` (WASM tetap kecil). Memanggil berkali-kali aman (Promise hanya settle sekali).
use js_sys::{Function, Promise};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

#[derive(Clone)]
pub struct Once {
    promise: Promise,
    slot: Rc<RefCell<Option<(Function, Function)>>>,
}

impl Once {
    pub fn new() -> Once {
        let slot: Rc<RefCell<Option<(Function, Function)>>> = Rc::new(RefCell::new(None));
        let s2 = slot.clone();
        // Eksekutor Promise berjalan sinkron, jadi slot terisi sebelum `new` kembali.
        let promise = Promise::new(&mut move |res: Function, rej: Function| {
            *s2.borrow_mut() = Some((res, rej));
        });
        Once { promise, slot }
    }

    pub fn resolve(&self, v: &JsValue) {
        if let Some((res, _)) = self.slot.borrow().as_ref() {
            let _ = res.call1(&JsValue::UNDEFINED, v);
        }
    }

    pub fn reject(&self, v: &JsValue) {
        if let Some((_, rej)) = self.slot.borrow().as_ref() {
            let _ = rej.call1(&JsValue::UNDEFINED, v);
        }
    }

    /// Fungsi JS yang me-resolve (untuk dipasang langsung sebagai callback JS, mis. setTimeout).
    pub fn resolver(&self) -> Option<Function> {
        self.slot.borrow().as_ref().map(|(r, _)| r.clone().unchecked_into())
    }

    pub async fn wait(&self) -> Result<JsValue, JsValue> {
        JsFuture::from(self.promise.clone()).await
    }
}

impl Default for Once {
    fn default() -> Self {
        Self::new()
    }
}
