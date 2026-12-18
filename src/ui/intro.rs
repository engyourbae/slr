//! Intro animasi (logo, nama, "TERENKRIPSI · LANGSUNG · TANPA AKUN"). Elemen #intro berada di index.html
//! supaya tampil sejak byte pertama saat WASM masih dimuat. Animasi SELALU aktif (prefers-reduced-motion tidak dihormati).
//! Tampil setiap buka halaman, kecuali saat refresh di dalam ruang (theme.js memberi kelas `no-intro`).
use crate::config::INTRO_MS;
use crate::util::dom::{by_id, on};
use crate::util::timer::after_ms;
use wasm_bindgen::JsCast;

pub fn init() {
    let Some(intro) = by_id("intro") else { return };
    let i2 = intro.clone();
    on(&intro, "click", move |_| {
        let _ = i2.class_list().add_1("skipped");
    });
    if let Some(d) = web_sys::window() {
        let i3 = intro.clone();
        let cb = wasm_bindgen::closure::Closure::once_into_js(move || {
            let _ = i3.class_list().add_1("skipped");
        });
        let opts = web_sys::AddEventListenerOptions::new();
        opts.set_once(true);
        let _ = d.add_event_listener_with_callback_and_add_event_listener_options("keydown", cb.unchecked_ref(), &opts);
    }
    // lepas dari DOM 2,9 dtk sejak halaman mulai dimuat (bukan sejak WASM siap), supaya WASM lambat tidak memperpanjang intro
    let remain = (INTRO_MS - crate::util::timer::perf_now()).max(0.0) as i32;
    after_ms(remain, move || intro.remove());
}
