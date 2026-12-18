//! PRATINJAU TAHAP 1. Menghubungkan shell statis ke modul yang sudah selesai (kode ruang, QR, scan, salin,
//! keluar + hapus permanen IndexedDB/sesi/Cache Storage) TANPA jaringan. "Buat ruang" membuka tampilan ruang
//! dengan kode acak + QR sungguhan, tetapi belum membuka PeerJS. Bagian 2 mengganti isi `start_host` / `start_join`
//! dengan Room (rtc + signaling + SAS) dan memindahkan sisanya ke ui/room.rs; modul ini lalu dihapus.
use super::{acc, dialogs, state::{self, Route}};
use crate::config::SHARE_CACHE;
use crate::qr::{make_qr, Scanner};
use crate::store;
use crate::util::code::{gen_code, norm_code};
use crate::util::dom::{self, by_id, by_id_as, copy_text, on_id, set_hidden, set_text, toast};
use crate::util::storage::{self, Area};
use std::cell::RefCell;
use wasm_bindgen_futures::spawn_local;
use web_sys::{HtmlInputElement, HtmlVideoElement};

thread_local! {
    static CODE: RefCell<Option<String>> = const { RefCell::new(None) };
    static SCANNER: RefCell<Option<Scanner>> = const { RefCell::new(None) };
}

fn current_code() -> Option<String> {
    CODE.with(|c| c.borrow().clone())
}

fn join_url(code: &str) -> String {
    let loc = dom::window().map(|w| w.location());
    let origin = loc.as_ref().and_then(|l| l.origin().ok()).unwrap_or_default();
    let path = loc.as_ref().and_then(|l| l.pathname().ok()).unwrap_or_default();
    format!("{origin}{path}#join={code}")
}

fn start_host() {
    let code = match gen_code() {
        Ok(c) => c,
        Err(_) => return toast("Gagal membuat kode ruang. Coba lagi.", true, 4000),
    };
    CODE.with(|c| *c.borrow_mut() = Some(code.clone()));
    enter_room(&code);
}

fn enter_room(code: &str) {
    state::show(Route::Room);
    if let Some(tiles) = by_id("code-tiles") {
        let kids: Vec<_> = code.chars().filter_map(|c| dom::create_with("span", "", Some(&c.to_string()))).collect();
        dom::replace_children(&tiles, &kids);
    }
    if let (Some(qr), Ok(svg)) = (by_id("qr"), make_qr(&join_url(code), 210)) {
        dom::replace_children(&qr, &[svg]);
    }
    acc::set_by_id("qr-item", true);
    set_hidden("btn-share", !dom::can_share());
    set_hidden("shared-tray", true);
    if let Some(p) = by_id("pill") {
        p.set_class_name("pill wait");
        p.set_text_content(Some("MENUNGGU"));
        set_hidden("pill", false);
    }
    if let Some(d) = by_id("drop") {
        dom::toggle_class(&d, "off", true);
    }
}

fn start_join() {
    let raw = by_id_as::<HtmlInputElement>("code").map(|i| i.value()).unwrap_or_default();
    let code = norm_code(&raw);
    if code.len() != 6 {
        return toast("Kode ruang harus 6 karakter.", true, 2600);
    }
    // BAGIAN 2: Room::join(code) lewat PeerJS
    toast(&format!("Kode {code} valid. Sambungan ke host aktif di bagian 2."), false, 3500);
}

/// Hapus permanen: sesi, IndexedDB, Cache Storage Bagikan, isi tampilan; lalu kembali ke beranda.
async fn purge() {
    storage::remove(Area::Session, "room");
    CODE.with(|c| *c.borrow_mut() = None);
    for id in ["items", "devices", "qr", "code-tiles"] {
        if let Some(e) = by_id(id) {
            e.set_text_content(None);
        }
    }
    if let Some(t) = by_id_as::<web_sys::HtmlTextAreaElement>("text-in") {
        t.set_value("");
    }
    store::wipe().await;
    dom::delete_cache(SHARE_CACHE).await;
    set_hidden("btn-wait-retry", true);
    set_text("btn-wait-cancel", "Batal");
    state::show(Route::Home);
}

fn render_leave() {
    set_hidden("lv-warn", true);
    set_hidden("lv-dl", true);
    set_text("lv-text", "Sambungan diputus, kode ruang ditutup, dan seluruh riwayat sesi dihapus permanen dari perangkat ini. File yang sudah kamu unduh tetap aman di perangkatmu.");
    set_text("lv-go-t", "Keluar & hapus");
}

pub fn init() {
    on_id("btn-host", "click", |_| start_host());
    on_id("join-form", "submit", |e| {
        e.prevent_default();
        start_join();
    });
    on_id("code", "input", |_| {
        if let Some(i) = by_id_as::<HtmlInputElement>("code") {
            i.set_value(&norm_code(&i.value()));
        }
    });
    // tab "Gabung": fokuskan kolom kode (efek reaktif di ui/mod.rs)
    on_id("foot-safe", "click", |e| {
        e.prevent_default();
        if let Some(a) = by_id("aman") {
            let o = web_sys::ScrollIntoViewOptions::new();
            o.set_behavior(web_sys::ScrollBehavior::Smooth);
            a.scroll_into_view_with_scroll_into_view_options(&o);
        }
    });

    on_id("code-tiles", "click", |_| {
        let Some(code) = current_code() else { return };
        spawn_local(async move {
            let ok = copy_text(&code).await;
            if let Some(t) = by_id("code-tiles") {
                dom::toggle_class(&t, "copied", true);
                crate::util::timer::after_ms(1200, move || dom::toggle_class(&t, "copied", false));
            }
            toast(if ok { "Kode disalin" } else { "Gagal menyalin" }, !ok, 1600);
        });
    });
    on_id("btn-copylink", "click", |_| {
        let Some(code) = current_code() else { return };
        spawn_local(async move {
            let ok = copy_text(&join_url(&code)).await;
            toast(if ok { "Tautan undangan disalin" } else { "Gagal menyalin" }, false, 1800);
        });
    });
    on_id("btn-share", "click", |_| {
        let Some(code) = current_code() else { return };
        spawn_local(async move {
            dom::share("SyncLutio", &format!("Gabung ruang SyncLutio {code}"), &join_url(&code)).await;
        });
    });

    on_id("btn-leave-top", "click", |_| {
        render_leave();
        dialogs::open("dlg-leave");
    });
    on_id("lv-cancel", "click", |_| dialogs::close("dlg-leave"));
    on_id("lv-go", "click", |_| {
        dialogs::close("dlg-leave");
        spawn_local(async {
            purge().await;
            toast("Kamu sudah keluar. Semua riwayat dihapus permanen.", false, 4500);
        });
    });
    on_id("btn-wait-cancel", "click", |_| spawn_local(purge()));

    on_id("btn-scan", "click", |_| {
        set_text("scan-msg", "Arahkan kamera ke QR yang tampil di layar perangkat host.");
        dialogs::open("dlg-scan");
        let Some(video) = by_id_as::<HtmlVideoElement>("scan-video") else { return };
        let sc = Scanner::new(video, |code| {
            dialogs::close("dlg-scan");
            if let Some(i) = by_id_as::<HtmlInputElement>("code") {
                i.set_value(&code);
            }
            start_join();
        });
        let Ok(sc) = sc else { return };
        SCANNER.with(|s| *s.borrow_mut() = Some(sc.clone()));
        spawn_local(async move {
            if let Err(e) = sc.start().await {
                let name = js_sys::Reflect::get(&e, &"name".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
                set_text(
                    "scan-msg",
                    if name == "NotAllowedError" {
                        "Akses kamera ditolak. Izinkan kamera di pengaturan browser, atau ketik kodenya."
                    } else {
                        "Kamera tidak tersedia di perangkat ini. Ketik kodenya saja."
                    },
                );
            }
        });
    });
    on_id("dlg-scan", "close", |_| {
        if let Some(sc) = SCANNER.with(|s| s.borrow_mut().take()) {
            sc.stop();
        }
    });
}
