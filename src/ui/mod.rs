//! UI Leptos (CSR). `shell.rs` merender DOM yang identik dengan index.html lama; perilaku dipasang di modul lain.
pub mod acc;
pub mod dialogs;
pub mod intro;
pub mod pwa;
pub mod room;
pub mod room_pure;
pub mod settings;
pub mod shell;
pub mod state;

use crate::rtc::snapshot::Snapshot;
use crate::store;
use crate::util::dom::{by_id, document, window};
use crate::util::storage::{self, Area};
use crate::util::timer;
use leptos::*;
use state::Tab;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;

#[component]
fn App() -> impl IntoView {
    view! {
        <shell::SkipLink/>
        <shell::Header/>
        <main id="main" class="wrap">
            <shell::SkelView/>
            <shell::HomeView/>
            <shell::WaitView/>
            <shell::RoomView/>
        </main>
        <shell::Footer/>
        <shell::Dialogs/>
        <shell::Toasts/>
    }
}

/// Lepas kerangka pra-WASM (#preboot) lalu tandai `app-ready` (CSS menyembunyikan skeleton dan menampilkan beranda).
fn ready() {
    if let Some(p) = by_id("preboot") {
        p.remove();
    }
    if let Some(root) = document().and_then(|d| d.document_element()) {
        let _ = root.class_list().add_1("app-ready");
    }
}

/// Kerangka `#preboot` di index.html memakai id yang sama dengan header Leptos (`btn-settings`, `btn-leave-top`,
/// `btn-install`, `pill`). `getElementById` selalu mengambil yang pertama di dokumen, yaitu milik preboot, sehingga
/// listener terpasang di tombol yang kemudian dibuang oleh `ready()` dan tombol asli tidak bereaksi.
/// Lepas id turunan preboot sebelum listener dipasang (id `preboot` sendiri tetap dipakai `ready()`).
fn drop_preboot_ids() {
    if let Some(p) = by_id("preboot") {
        for e in crate::util::dom::qsa_in(&p, "[id]") {
            e.remove_attribute("id").ok();
        }
    }
}

pub fn mount() {
    mount_to_body(|| {
        let (_route, tab) = state::init_signals();
        provide_context(_route);
        provide_context(tab);
        // pindah ke tab Gabung -> fokus ke kolom kode (tanpa menggulir)
        create_effect(move |_| {
            if tab.get() == Tab::Join {
                timer::after_ms(50, || {
                    if let Some(i) = by_id("code").and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) {
                        let o = web_sys::FocusOptions::new();
                        o.set_prevent_scroll(true);
                        let _ = i.focus_with_options(&o);
                    }
                });
            }
        });
        view! { <App/> }
    });
    drop_preboot_ids();
    acc::init();
    dialogs::init();
    settings::init();
    room::init();
    pwa::init(
        |code| {
            if !room::has_room() {
                room::start_join(&code);
            }
        },
        room::apply_shared_text,
        room::active_count,
    );
    intro::init();
    boot();
}

/// Padanan `boot()`: lanjutkan sesi bila `sl.room` valid; jika tidak, bersihkan sisa sesi & IDB yatim.
fn boot() {
    let snap = storage::get_raw(Area::Session, "room").and_then(|raw| Snapshot::from_json(&raw));
    let Some(snap) = snap else {
        storage::remove(Area::Session, "room");
        ready();
        pwa::refresh_install();
        spawn_local(async {
            store::wipe().await;
            room::load_shared().await;
            pwa::from_hash();
        });
        return;
    };
    if let Some(w) = window() {
        let loc = w.location();
        let path = loc.pathname().unwrap_or_default();
        let search = loc.search().unwrap_or_default();
        if let Ok(hist) = w.history() {
            let _ = hist.replace_state_with_url(&JsValue::NULL, "", Some(&format!("{path}{search}")));
        }
    }
    ready();
    spawn_local(async move {
        room::resume_session(snap).await;
    });
}
