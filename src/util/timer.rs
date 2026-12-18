//! Pembungkus setTimeout / setInterval / requestAnimationFrame. Closure dilepas otomatis (once) atau
//! dipegang oleh `Interval` dan dibersihkan saat di-drop / `cancel()`.
use wasm_bindgen::{closure::Closure, JsCast};

pub fn after_ms(ms: i32, f: impl FnOnce() + 'static) {
    let Some(w) = web_sys::window() else { return };
    let cb = Closure::once_into_js(f);
    let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), ms);
}

pub fn raf(f: impl FnOnce(f64) + 'static) {
    let Some(w) = web_sys::window() else { return };
    let cb = Closure::once_into_js(f);
    let _ = w.request_animation_frame(cb.unchecked_ref());
}

pub struct Interval {
    id: i32,
    _cb: Closure<dyn FnMut()>,
}

impl Interval {
    pub fn new(ms: i32, f: impl FnMut() + 'static) -> Option<Interval> {
        let w = web_sys::window()?;
        let cb: Closure<dyn FnMut()> = Closure::new(f);
        let id = w.set_interval_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), ms).ok()?;
        Some(Interval { id, _cb: cb })
    }

    pub fn cancel(self) {}
}

impl Drop for Interval {
    fn drop(&mut self) {
        if let Some(w) = web_sys::window() {
            w.clear_interval_with_handle(self.id);
        }
    }
}

pub fn now_ms() -> f64 {
    js_sys::Date::now()
}

/// Milidetik sejak navigasi dimulai (performance.now()).
pub fn perf_now() -> f64 {
    web_sys::window().and_then(|w| w.performance()).map(|p| p.now()).unwrap_or(0.0)
}

/// `await sleep(ms)`: jeda async berbasis setTimeout (padanan `sleep` di rtc.js).
pub async fn sleep(ms: i32) {
    let p = js_sys::Promise::new(&mut |resolve, _| {
        after_ms(ms, move || {
            let _ = resolve.call0(&wasm_bindgen::JsValue::UNDEFINED);
        });
    });
    let _ = wasm_bindgen_futures::JsFuture::from(p).await;
}
