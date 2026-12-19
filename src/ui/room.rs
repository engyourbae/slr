//! Pengendali UI ruang, transfer, preview, persetujuan host, resume, dan keluar/hapus permanen.
//! Menggabungkan Tahap 5A, 5B, dan 6 (padanan `js/app.js` lama) dan menggantikan `stage1.rs`.
//! Daftar riwayat diperbarui lewat dirty-set + `requestAnimationFrame` (bukan signal per chunk).
//! Tanpa `unwrap()`/`expect()` di jalur runtime, tanpa `unsafe`, dan tanpa atribut `style` inline (CSSOM saja).
use super::room_pure::{
    build_join_url, format_unsaved_texts, is_image_thumb_eligible, linkify_parts,
    preview_text_suffix, should_ignore_paste_tag, should_send_on_enter, status_text,
    unsaved_summary, LinkPart, PREVIEW_TEXT_LIMIT,
};
use super::{acc, dialogs, pwa, settings, state::{self, Route}};
use crate::config::{MAX_PERSIST_OUT, SHARE_CACHE};
use crate::qr::{make_qr, Scanner};
use crate::rtc::once::Once;
use crate::rtc::snapshot::Snapshot;
use crate::rtc::msg::Role;
use crate::rtc::stats::label as kind_label;
use crate::rtc::xfer::State;
use crate::rtc::{Item, ItemDir, ItemKind, JoinRequest, Room, RoomOpts, RoomStatus, SasEvent};
use crate::store;
use crate::util::code::norm_code;
use crate::util::device::dev_icon;
use crate::util::dom::{
    self, by_id, by_id_as, copy_text, create, create_with, document, icon, on, on_id, qsa_in,
    replace_children, set_hidden, set_text, toast, toggle_class, window,
};
use crate::util::fmt::{format_bytes, format_clock};
use crate::util::mime::kind_icon;
use crate::util::storage::{self, Area};
use crate::util::timer::{after_ms, raf, Interval};
use crate::zip::build_zip;
use js_sys::{Array, Function, Object, Promise, Reflect};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    Blob, BlobPropertyBag, Element, File, FileList, HtmlElement, HtmlInputElement,
    HtmlTextAreaElement, HtmlVideoElement, KeyboardEvent,
};

const SNAP_INTERVAL_MS: i32 = 3_000;

struct FileRefs {
    thumb: Element,
    dir_label: Element,
    status: Element,
    fill: HtmlElement,
    prev: HtmlElement,
    dl: HtmlElement,
    cancel: HtmlElement,
    del: HtmlElement,
    has_img: bool,
}

struct ItemNode {
    li: Element,
    file: Option<FileRefs>,
    state: Option<State>,
}

enum TargetSel {
    All,
    Some(Vec<String>),
    Disconnected,
}

thread_local! {
    static ROOM: RefCell<Option<Room>> = const { RefCell::new(None) };
    static SEL: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static NODES: RefCell<HashMap<String, ItemNode>> = RefCell::new(HashMap::new());
    static DIRTY: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static SCHEDULED: Cell<bool> = const { Cell::new(false) };
    static PENDING_SHARE: RefCell<Vec<File>> = const { RefCell::new(Vec::new()) };
    static ASK_QUEUE: RefCell<VecDeque<JoinRequest>> = RefCell::new(VecDeque::new());
    static ASKING: RefCell<Option<JoinRequest>> = const { RefCell::new(None) };
    static RESUMING: Cell<bool> = const { Cell::new(false) };
    static SNAP_TIMER: RefCell<Option<Interval>> = const { RefCell::new(None) };
    static QR_AUTO: Cell<bool> = const { Cell::new(false) };
    static PERSIST_WARNED: Cell<bool> = const { Cell::new(false) };
    static LOW_WARNED: Cell<bool> = const { Cell::new(false) };
    static CONFIRM_CB: RefCell<Option<Box<dyn FnOnce()>>> = RefCell::new(None);
    static SCANNER: RefCell<Option<Scanner>> = const { RefCell::new(None) };
    static DRAG_N: Cell<i32> = const { Cell::new(0) };
    static GOT_N: Cell<usize> = const { Cell::new(0) };
    static GOT_GEN: Cell<u64> = const { Cell::new(0) };
    static GOT_LAST: RefCell<String> = const { RefCell::new(String::new()) };
    static PREV_LIST: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static PREV_I: Cell<usize> = const { Cell::new(0) };
    static PREV_GEN: Cell<u64> = const { Cell::new(0) };
}

fn current_room() -> Option<Room> {
    ROOM.with(|c| c.borrow().clone())
}

pub fn has_room() -> bool {
    ROOM.with(|c| c.borrow().is_some())
}

pub fn active_count() -> usize {
    let Some(r) = current_room() else { return 0 };
    r.items().iter().filter(|i| i.kind == ItemKind::File && i.state.is_running()).count()
}

fn set_disabled(el: &Element, disabled: bool) {
    let _ = Reflect::set(el, &"disabled".into(), &JsValue::from_bool(disabled));
}

fn join_url(code: &str) -> String {
    let loc = window().map(|w| w.location());
    let origin = loc.as_ref().and_then(|l| l.origin().ok()).unwrap_or_default();
    let path = loc.as_ref().and_then(|l| l.pathname().ok()).unwrap_or_default();
    build_join_url(&origin, &path, code)
}

fn wait_ui(label: &str, title: &str, text: &str) {
    set_text("wait-label", label);
    set_text("wait-title", title);
    set_text("wait-text", text);
}

/// Konfirmasi kustom: tampilkan #dlg-confirm, jalankan `cb` hanya bila pengguna menekan tombol ya.
fn confirm(title: &str, text: &str, yes: &str, danger: bool, cb: impl FnOnce() + 'static) {
    set_text("cf-title", title);
    set_text("cf-text", text);
    set_text("cf-go-t", yes);
    if let Some(b) = by_id("cf-go") {
        b.set_class_name(if danger { "btn danger" } else { "btn primary" });
    }
    if let Some(u) = by_id("cf-use") {
        let _ = u.set_attribute("href", if danger { "#i-trash" } else { "#i-down" });
    }
    CONFIRM_CB.with(|c| *c.borrow_mut() = Some(Box::new(cb)));
    dialogs::open("dlg-confirm");
}

fn ibtn(icon_name: &str, label: &str, on_click: impl FnMut() + 'static) -> Option<HtmlElement> {
    let b = create_with("button", "icon-btn", None)?;
    let _ = b.set_attribute("type", "button");
    let _ = b.set_attribute("aria-label", label);
    let _ = b.set_attribute("title", label);
    if let Some(i) = icon(icon_name, "") {
        let _ = b.append_child(&i);
    }
    let mut cb = on_click;
    on(&b, "click", move |_| cb());
    b.dyn_into::<HtmlElement>().ok()
}

fn prepend(parent: &Element, child: &Element) {
    let first = parent.first_child();
    let _ = parent.insert_before(child, first.as_ref());
}

fn match_media_coarse() -> bool {
    let Some(w) = window() else { return false };
    let Ok(f) = Reflect::get(&w, &"matchMedia".into()).and_then(|v| v.dyn_into::<Function>()) else {
        return false;
    };
    let Ok(mq) = f.call1(&w, &JsValue::from_str("(pointer:coarse)")) else {
        return false;
    };
    Reflect::get(&mq, &"matches".into()).ok().and_then(|v| v.as_bool()).unwrap_or(false)
}

/* ---------- ruang & siklus hidup ---------- */

fn new_room() -> Room {
    if let Some(old) = ROOM.with(|c| c.borrow_mut().take()) {
        old.leave(true);
    }
    NODES.with(|c| c.borrow_mut().clear());
    DIRTY.with(|c| c.borrow_mut().clear());
    SEL.with(|c| c.borrow_mut().clear());
    if let Some(items) = by_id("items") {
        items.set_text_content(None);
    }
    let r = Room::new(
        &settings::name(),
        RoomOpts { strict: settings::strict(), approve: settings::approve() },
    );
    r.on_status(on_status);
    r.on_peers(on_peers);
    r.on_item(|it, created| {
        DIRTY.with(|c| c.borrow_mut().insert(it.id.clone()));
        schedule();
        if created && it.dir == ItemDir::In && it.kind == ItemKind::Text {
            toast(&format!("Teks dari {}", it.peer_name), false, 2600);
        }
    });
    r.on_removed(|id| {
        if let Some(n) = NODES.with(|c| c.borrow_mut().remove(id)) {
            n.li.remove();
        }
        let id_owned = id.to_string();
        spawn_local(async move {
            store::del(&id_owned).await;
        });
        sync_list();
    });
    r.on_sas(|se: SasEvent| {
        let Some(r) = current_room() else { return };
        if r.status() == RoomStatus::Waiting && se.is_host {
            if let Some(sas) = se.sas {
                wait_ui(
                    "MENUNGGU PERSETUJUAN",
                    "Menunggu host mengizinkan…",
                    &format!(
                        "Kode verifikasi: {sas}. Pastikan sama dengan yang tampil di layar host sebelum dia menekan Izinkan."
                    ),
                );
            }
        }
    });
    r.on_request(on_request);
    r.on_gone(|id| {
        ASK_QUEUE.with(|q| q.borrow_mut().retain(|r| r.id != id));
        let hit = ASKING.with(|a| a.borrow().as_ref().map(|r| r.id == id).unwrap_or(false));
        if hit {
            ASKING.with(|a| *a.borrow_mut() = None);
            dialogs::close("dlg-ask");
            next_ask();
        }
    });
    r.on_notice(|m| toast(m, false, 2600));
    ROOM.with(|c| *c.borrow_mut() = Some(r.clone()));
    r
}

fn start_host() {
    let r = new_room();
    state::show(Route::Wait);
    wait_ui("MEMBUKA RUANG", "Membuat ruang…", "Menghubungi server perkenalan. Hanya butuh sekejap.");
    spawn_local(async move {
        let _ = r.host().await;
    });
}

pub fn start_join(raw_code: &str) {
    let code = norm_code(raw_code);
    if code.len() != 6 {
        toast("Kode ruang harus 6 karakter.", true, 2600);
        return;
    }
    let r = new_room();
    state::show(Route::Wait);
    wait_ui("MENGHUBUNGKAN", &format!("Menuju ruang {code}…"), "Mencari host di jaringan.");
    spawn_local(async move {
        let _ = r.join(&code).await;
    });
}

/// Dipanggil dari `ui::boot()` bila `sessionStorage` memuat snapshot ruang yang sah.
pub async fn resume_session(snap: Snapshot) {
    RESUMING.with(|c| c.set(true));
    state::show(Route::Wait);
    wait_ui(
        "MENYAMBUNG KEMBALI",
        &format!("Kembali ke ruang {}…", snap.code),
        "Sesimu dipertahankan. Hanya butuh beberapa detik.",
    );
    set_text("btn-wait-cancel", "Keluar & hapus");
    let r = new_room();
    if let Ok(list) = store::load_all().await {
        r.restore(list);
    }
    load_shared().await;
    if r.resume(&snap).await.is_ok() {
        toast("Tersambung kembali. Riwayatmu masih ada.", false, 3500);
    }
}

/// Baca item dari Web Share Target dan taruh ke tray / kotak teks.
pub async fn load_shared() {
    let files = pwa::read_shared().await;
    if !files.is_empty() {
        PENDING_SHARE.with(|c| c.borrow_mut().extend(files));
        update_tray();
    }
}

pub fn apply_shared_text(text: String) {
    if let Some(ta) = by_id_as::<HtmlTextAreaElement>("text-in") {
        ta.set_value(&text);
        autosize();
    }
}

fn update_tray() {
    let n = PENDING_SHARE.with(|c| c.borrow().len());
    set_text("tray-n", &n.to_string());
    set_hidden("shared-tray", n == 0);
}

fn on_status(s: RoomStatus, info: Option<String>) {
    match s {
        RoomStatus::Waiting => {
            let code = current_room().and_then(|r| r.code()).unwrap_or_default();
            wait_ui(
                "MENUNGGU PERSETUJUAN",
                "Menunggu host mengizinkan…",
                &format!("Di perangkat host muncul permintaan \"Izinkan\" untuk {code}. Mohon tunggu sebentar."),
            );
        }
        RoomStatus::Online => {
            RESUMING.with(|c| c.set(false));
            set_hidden("btn-wait-retry", true);
            enter_room();
        }
        RoomStatus::Error => {
            if let Some(r) = ROOM.with(|c| c.borrow_mut().take()) {
                r.leave(true);
            }
            if RESUMING.with(|c| c.get()) {
                state::show(Route::Wait);
                wait_ui(
                    "GAGAL MENYAMBUNG",
                    "Belum bisa kembali ke ruang",
                    info.as_deref().unwrap_or("Periksa koneksi internet lalu coba lagi."),
                );
                set_hidden("btn-wait-retry", false);
                set_text("btn-wait-cancel", "Keluar & hapus");
                return;
            }
            // Dikeluarkan host: hapus sesi tersimpan + riwayat supaya refresh tidak menyambung ke ruang lama
            if info.as_deref() == Some(crate::rtc::notice::KICKED) {
                spawn_local(async {
                    purge().await;
                    toast(crate::rtc::notice::KICKED, true, 5000);
                });
                return;
            }
            state::show(Route::Home);
            toast(info.as_deref().unwrap_or("Terjadi kesalahan."), true, 5000);
        }
        _ => {}
    }
}

fn enter_room() {
    let already_open = by_id_as::<HtmlElement>("view-room").map(|e| !e.hidden()).unwrap_or(false);
    if already_open {
        on_peers();
        return;
    }
    let Some(r) = current_room() else { return };
    let code = r.code().unwrap_or_default();
    state::show(Route::Room);
    QR_AUTO.with(|c| c.set(false));
    acc::set_by_id("qr-item", true);
    if let Some(tiles) = by_id("code-tiles") {
        let kids: Vec<_> = code.chars().filter_map(|c| create_with("span", "", Some(&c.to_string()))).collect();
        replace_children(&tiles, &kids);
    }
    if let (Some(qr), Ok(svg)) = (by_id("qr"), make_qr(&join_url(&code), 210)) {
        replace_children(&qr, &[svg]);
    }
    set_hidden("btn-share", !dom::can_share());
    update_tray();
    on_peers();
    sync_list();
    save_session();
    let timer = Interval::new(SNAP_INTERVAL_MS, save_session);
    SNAP_TIMER.with(|c| *c.borrow_mut() = timer);
}

fn save_session() {
    let Some(r) = current_room() else { return };
    if r.status() == RoomStatus::Online {
        storage::set_raw(Area::Session, "room", &r.snapshot().to_json());
    }
}

fn on_peers() {
    let Some(r) = current_room() else { return };
    if r.status() != RoomStatus::Online {
        return;
    }
    let devs = r.devices();
    let is_host = r.role() == Some(Role::Host);
    SEL.with(|s| s.borrow_mut().retain(|id| devs.iter().any(|d| &d.id == id)));
    if let Some(ul) = by_id("devices") {
        let kids: Vec<Element> = devs
            .iter()
            .filter_map(|d| {
                let li = create_with("li", "dev", None)?;
                let ic = create_with("span", "dev-i", None)?;
                if let Some(svg) = icon(dev_icon(&d.name), "") {
                    let _ = ic.append_child(&svg);
                }
                let dt = create_with("div", "dev-t", None)?;
                if let Some(n) = create_with("div", "dev-n", Some(&d.name)) {
                    let _ = dt.append_child(&n);
                }
                let kcls = match d.kind {
                    Some(k) => format!("dev-s {}", k.as_str()),
                    None => "dev-s".into(),
                };
                if let Some(s) = create_with("div", &kcls, Some(kind_label(d.kind))) {
                    let _ = dt.append_child(&s);
                }
                let vtext = match &d.sas {
                    Some(sas) => format!("KODE {sas}"),
                    None => "MEMVERIFIKASI…".into(),
                };
                if let Some(v) = create_with("div", "dev-v", Some(&vtext)) {
                    let _ = dt.append_child(&v);
                }
                let _ = li.append_child(&ic);
                let _ = li.append_child(&dt);
                // hak host: tombol Keluarkan untuk tiap tamu
                if is_host && d.role == Role::Guest {
                    if let Some(b) = create_with("button", "btn sm out-danger dev-kick", None) {
                        let _ = b.set_attribute("type", "button");
                        let _ = b.set_attribute("data-kick", &d.id);
                        let _ = b.set_attribute("aria-label", &format!("Keluarkan {}", d.name));
                        let _ = b.set_attribute("title", "Keluarkan dari ruang");
                        if let Some(svg) = icon("logout", "") {
                            let _ = b.append_child(&svg);
                        }
                        if let Some(t) = create_with("span", "", Some("Keluarkan")) {
                            let _ = b.append_child(&t);
                        }
                        let _ = li.append_child(&b);
                    }
                }
                Some(li)
            })
            .collect();
        replace_children(&ul, &kids);
    }
    let n = devs.len();
    set_hidden("dev-empty", n > 0);
    set_hidden("dev-verify", n == 0);
    set_hidden("send-bar", n < 2);
    if n > 0 && !QR_AUTO.with(|c| c.get()) {
        QR_AUTO.with(|c| c.set(true));
        acc::set_by_id("qr-item", false);
    }
    save_session();
    set_text("dev-count", &if n > 0 { n.to_string() } else { String::new() });
    if let Some(pill) = by_id("pill") {
        set_hidden("pill", false);
        pill.set_class_name(if n > 0 { "pill on" } else { "pill wait" });
        if n > 0 {
            pill.set_inner_html(&format!("<span class=\"pn\">{n}</span><span class=\"pt\">TERHUBUNG</span>"));
            let _ = pill.set_attribute("aria-label", &format!("{n} perangkat terhubung"));
            let _ = pill.set_attribute("title", &format!("{n} perangkat terhubung"));
        } else {
            pill.set_text_content(Some("MENUNGGU"));
            let _ = pill.remove_attribute("aria-label");
            let _ = pill.remove_attribute("title");
        }
    }
    render_targets(&devs);
    if let Some(d) = by_id("drop") {
        toggle_class(&d, "off", n == 0);
    }
}

fn render_targets(devs: &[crate::rtc::Device]) {
    let Some(box_) = by_id("targets") else { return };
    let sel_empty = SEL.with(|s| s.borrow().is_empty());
    let mut kids = Vec::with_capacity(devs.len() + 1);
    if let Some(all) = create_with("button", "chip", Some("Semua")) {
        let _ = all.set_attribute("type", "button");
        let _ = all.set_attribute("aria-pressed", if sel_empty { "true" } else { "false" });
        on(&all, "click", |_| {
            SEL.with(|s| s.borrow_mut().clear());
            if let Some(r) = current_room() {
                render_targets(&r.devices());
            }
        });
        kids.push(all);
    }
    for d in devs {
        let pressed = SEL.with(|s| s.borrow().contains(&d.id));
        if let Some(b) = create_with("button", "chip", None) {
            let _ = b.set_attribute("type", "button");
            let _ = b.set_attribute("aria-pressed", if pressed { "true" } else { "false" });
            if let Some(svg) = icon(dev_icon(&d.name), "") {
                let _ = b.append_child(&svg);
            }
            if let Some(doc) = document() {
                let _ = b.append_child(&doc.create_text_node(&d.name));
            }
            let id = d.id.clone();
            on(&b, "click", move |_| {
                SEL.with(|s| {
                    let mut set = s.borrow_mut();
                    if !set.remove(&id) {
                        set.insert(id.clone());
                    }
                });
                if let Some(r) = current_room() {
                    render_targets(&r.devices());
                }
            });
            kids.push(b);
        }
    }
    replace_children(&box_, &kids);
}

fn target_ids() -> TargetSel {
    let empty = SEL.with(|s| s.borrow().is_empty());
    if empty {
        return TargetSel::All;
    }
    let Some(r) = current_room() else { return TargetSel::Disconnected };
    let ids: Vec<String> = SEL.with(|s| s.borrow().iter().filter(|id| r.link_is_ready(id)).cloned().collect());
    if ids.is_empty() {
        SEL.with(|s| s.borrow_mut().clear());
        render_targets(&r.devices());
        toast("Perangkat tujuan terputus. Pilih ulang.", true, 2600);
        TargetSel::Disconnected
    } else {
        TargetSel::Some(ids)
    }
}

/* ---------- dialog persetujuan host ---------- */

fn on_request(req: JoinRequest) {
    let busy = ASKING.with(|a| a.borrow().is_some());
    ASK_QUEUE.with(|q| q.borrow_mut().push_back(req));
    if !busy {
        next_ask();
    }
}

fn next_ask() {
    let next = ASK_QUEUE.with(|q| q.borrow_mut().pop_front());
    let Some(req) = next else {
        ASKING.with(|a| *a.borrow_mut() = None);
        return;
    };
    set_text("ask-name", &req.name);
    set_text("ask-sas", req.sas.as_deref().unwrap_or("—"));
    ASKING.with(|a| *a.borrow_mut() = Some(req));
    dialogs::open("dlg-ask");
}

/* ---------- daftar riwayat (dirty-set + rAF) ---------- */

fn schedule() {
    if !SCHEDULED.with(|c| c.replace(true)) {
        raf(|_| flush());
    }
}

fn flush() {
    SCHEDULED.with(|c| c.set(false));
    let ids: Vec<String> = DIRTY.with(|c| c.borrow_mut().drain().collect());
    if let Some(r) = current_room() {
        for id in ids {
            if let Some(it) = r.item(&id) {
                upsert(&r, &it);
                persist(&r, &it);
            }
        }
    }
    sync_list();
    pwa::wake(active_count() > 0);
}

/// Pastikan ada ruang untuk salinan riwayat `size` byte. Bila kurang, lepaskan salinan paling lama yang aman dilepas
/// (hanya bila hasilnya cukup). Pengiriman dan penerimaan sendiri tidak pernah dibatasi.
async fn make_room(size: f64) -> bool {
    let Some((usage, quota)) = store::quota::estimate().await else { return true };
    if store::quota::can_keep(size, usage, quota) {
        return true;
    }
    let need = store::quota::shortfall(size, usage, quota);
    let (ids, freed) = store::quota::plan_release(&store::releasable().await, need);
    if freed < need {
        return false;
    }
    for id in &ids {
        store::drop_blob(id).await;
    }
    if !LOW_WARNED.with(|c| c.replace(true)) {
        toast("Penyimpanan menipis: salinan riwayat lama dilepas agar transfer tetap lancar.", false, 4500);
    }
    true
}

fn persist(r: &Room, it: &Item) {
    if it.persisted || it.state != State::Done {
        return;
    }
    if !r.mark_persisted(&it.id) {
        return;
    }
    let meta = it.to_meta();
    let blob = match (it.kind, it.dir) {
        (ItemKind::Text, _) => None,
        (ItemKind::File, ItemDir::In) => it.blob.clone(),
        (ItemKind::File, ItemDir::Out) if it.size <= MAX_PERSIST_OUT => it.file.clone(),
        (ItemKind::File, ItemDir::Out) => None,
    };
    spawn_local(async move {
        let mut blob = blob;
        let size = blob.as_ref().map(|b| b.size());
        if let Some(size) = size {
            if !make_room(size).await {
                blob = None;
                if !LOW_WARNED.with(|c| c.replace(true)) {
                    toast("Penyimpanan perangkat menipis: file ini tidak disimpan di riwayat, tetap bisa diunduh sekarang.", true, 5200);
                }
            }
        }
        if store::save(&meta, blob.as_ref()).await.is_err() && !PERSIST_WARNED.with(|c| c.replace(true)) {
            toast("Penyimpanan penuh: riwayat mungkin tidak bertahan setelah refresh.", true, 5000);
        }
    });
}

fn mark_saved(id: &str) {
    let Some(r) = current_room() else { return };
    let already = r.item(id).map(|it| it.saved).unwrap_or(true);
    if already {
        return;
    }
    r.mark_saved(id);
    let id_owned = id.to_string();
    spawn_local(async move {
        store::idb::patch_saved(&id_owned, true).await;
    });
}

fn sync_list() {
    let n = NODES.with(|c| c.borrow().len());
    set_hidden("empty", n > 0);
    set_text("item-count", &if n > 0 { format!("({n})") } else { String::new() });
    let (in_done, has_done_or_stopped) = match current_room() {
        Some(r) => {
            let items = r.items();
            let in_done = items.iter().filter(|i| i.dir == ItemDir::In && i.kind == ItemKind::File && i.state == State::Done).count();
            let stopped = items.iter().any(|i| !i.state.is_running());
            (in_done, stopped)
        }
        None => (0, false),
    };
    set_hidden("btn-zip", in_done < 2);
    set_hidden("btn-clear", !has_done_or_stopped);
}

fn got_file(name: &str) {
    let n = GOT_N.with(|c| {
        let v = c.get() + 1;
        c.set(v);
        v
    });
    let gen = GOT_GEN.with(|c| {
        let g = c.get().wrapping_add(1);
        c.set(g);
        g
    });
    GOT_LAST.with(|c| *c.borrow_mut() = name.to_string());
    after_ms(600, move || {
        if GOT_GEN.with(|c| c.get()) != gen {
            return;
        }
        let count = GOT_N.with(|c| c.replace(0));
        let last = GOT_LAST.with(|c| c.borrow().clone());
        if count == 1 {
            toast(&format!("Diterima: {last}"), false, 2600);
        } else if count > 1 {
            toast(&format!("{count} file diterima"), false, 2600);
        }
        let _ = n;
    });
}

fn upsert(r: &Room, it: &Item) {
    let exists = NODES.with(|c| c.borrow().contains_key(&it.id));
    if !exists {
        let node = match it.kind {
            ItemKind::Text => build_text(it),
            ItemKind::File => build_file(it),
        };
        let Some(node) = node else { return };
        if let Some(list) = by_id("items") {
            prepend(&list, &node.li);
        }
        if it.dir == ItemDir::In {
            let li = node.li.clone();
            toggle_class(&li, "fresh", true);
            after_ms(3_500, move || toggle_class(&li, "fresh", false));
        }
        NODES.with(|c| c.borrow_mut().insert(it.id.clone(), node));
    }
    if it.kind == ItemKind::Text {
        return;
    }
    let prev = NODES.with(|c| c.borrow().get(&it.id).and_then(|n| n.state));
    let mut need_thumb = false;
    NODES.with(|c| {
        if let Some(n) = c.borrow_mut().get_mut(&it.id) {
            n.state = Some(it.state);
            need_thumb = update_file_node(n, it);
        }
    });
    if need_thumb {
        if let Some(url) = r.url_for(&it.id) {
            attach_thumb(&it.id, &url);
        }
    }
    if it.dir == ItemDir::In && prev != Some(State::Done) && it.state == State::Done {
        got_file(&it.name);
    }
}

fn build_file(it: &Item) -> Option<ItemNode> {
    let thumb = create_with("button", "thumb", None)?;
    let _ = thumb.set_attribute("type", "button");
    let _ = thumb.set_attribute("aria-label", "Preview");
    if let Some(svg) = icon(kind_icon(&it.file_type), "") {
        let _ = thumb.append_child(&svg);
    }
    {
        let id = it.id.clone();
        on(&thumb, "click", move |_| open_preview(&id));
    }

    let name_el = create_with("div", "i-name", Some(&it.name))?;
    let _ = name_el.set_attribute("title", &it.name);

    let dir_el = create_with("span", if it.dir == ItemDir::In { "dir in-d" } else { "dir" }, None)?;
    if let Some(svg) = icon(if it.dir == ItemDir::In { "down" } else { "up" }, "") {
        let _ = dir_el.append_child(&svg);
    }
    let dir_label = create("span")?;
    let _ = dir_el.append_child(&dir_label);

    let meta = create_with("div", "i-meta", None)?;
    let _ = meta.append_child(&dir_el);
    if let Some(s) = create_with("span", "", Some(&format_bytes(it.size))) {
        let _ = meta.append_child(&s);
    }
    if let Some(t) = create_with("span", "", Some(&format_clock(it.at))) {
        let _ = meta.append_child(&t);
    }
    let status = create("span")?;
    let _ = meta.append_child(&status);

    let bar = create_with("div", "bar", None)?;
    let fill = create("i")?.dyn_into::<HtmlElement>().ok()?;
    let _ = bar.append_child(&fill);

    let main = create_with("div", "i-main", None)?;
    let _ = main.append_child(&name_el);
    let _ = main.append_child(&meta);
    let _ = main.append_child(&bar);

    let id_prev = it.id.clone();
    let prev = ibtn("eye", "Preview", move || open_preview(&id_prev))?;
    let id_dl = it.id.clone();
    let dl = ibtn("down", "Unduh", move || {
        if let Some(r) = current_room() {
            if let (Some(blob), Some(item)) = (r.blob_of(&id_dl), r.item(&id_dl)) {
                let id = id_dl.clone();
                let name = item.name.clone();
                let label = name.clone();
                confirm("Unduh file ini?", &label, "Unduh", false, move || {
                    dom::download(&blob, &name);
                    mark_saved(&id);
                });
            }
        }
    })?;
    let id_cancel = it.id.clone();
    let cancel = ibtn("x", "Batalkan", move || {
        if let Some(r) = current_room() {
            r.cancel(&id_cancel);
        }
    })?;
    let id_del = it.id.clone();
    let del = ibtn("trash", "Hapus dari daftar", move || {
        if let Some(r) = current_room() {
            let name = r.item(&id_del).map(|i| i.name).unwrap_or_default();
            let id = id_del.clone();
            confirm("Hapus dari daftar?", &format!("{name} akan dihapus dari riwayat ruang ini."), "Hapus", true, move || {
                if let Some(r) = current_room() {
                    r.remove(&id);
                }
            });
        }
    })?;

    let acts = create_with("div", "acts", None)?;
    let _ = acts.append_child(&prev);
    let _ = acts.append_child(&dl);
    let _ = acts.append_child(&cancel);
    let _ = acts.append_child(&del);

    let li = create_with("li", if it.dir == ItemDir::In { "item in" } else { "item out" }, None)?;
    let _ = li.append_child(&thumb);
    let _ = li.append_child(&main);
    let _ = li.append_child(&acts);

    Some(ItemNode {
        li,
        file: Some(FileRefs { thumb, dir_label, status, fill, prev, dl, cancel, del, has_img: false }),
        state: None,
    })
}

fn update_file_node(node: &mut ItemNode, it: &Item) -> bool {
    let Some(refs) = node.file.as_mut() else { return false };
    let active = it.state.is_running();
    let ok = it.state == State::Done;
    let bad = matches!(it.state, State::Error | State::Cancel | State::Partial);
    toggle_class(&node.li, "done", ok);
    toggle_class(&node.li, "err", bad);

    let who = if it.peer_name.is_empty() { "perangkat" } else { &it.peer_name };
    let prefix = if it.dir == ItemDir::In { "Dari " } else { "Ke " };
    refs.dir_label.set_text_content(Some(&format!("{prefix}{who}")));

    let pct = (it.progress * 100.0).round() as i64;
    let _ = refs.fill.style().set_property("width", &format!("{pct}%"));
    let st = status_text(it.state, it.dir, it.progress, it.speed, it.error.as_deref());
    refs.status.set_text_content(Some(&st));
    refs.status.set_class_name(if bad { "st-err" } else { "" });

    let avail = it.blob_ref().is_some() && (ok || it.dir == ItemDir::Out);
    refs.prev.set_hidden(!avail);
    refs.dl.set_hidden(!avail);
    refs.cancel.set_hidden(!active);
    refs.del.set_hidden(active);
    toggle_class(&refs.thumb, "clk", avail);
    set_disabled(&refs.thumb, !avail);

    if is_image_thumb_eligible(&it.file_type, it.size, avail) && !refs.has_img {
        refs.has_img = true;
        true
    } else {
        false
    }
}

fn attach_thumb(item_id: &str, url: &str) {
    let thumb = NODES.with(|c| c.borrow().get(item_id).and_then(|n| n.file.as_ref().map(|f| f.thumb.clone())));
    let (Some(thumb), Some(img)) = (thumb, create("img")) else { return };
    let _ = img.set_attribute("alt", "");
    let _ = img.set_attribute("loading", "lazy");
    let _ = img.set_attribute("decoding", "async");
    let _ = img.set_attribute("src", url);
    let img_err = img.clone();
    let thumb_err = thumb.clone();
    on(&img, "error", move |_| {
        img_err.remove();
        if let Some(svg) = icon("image", "") {
            replace_children(&thumb_err, &[svg]);
        }
    });
    replace_children(&thumb, &[img]);
}

fn build_text(it: &Item) -> Option<ItemNode> {
    let body = create_with("div", "txt", None)?;
    let text = it.text.as_deref().unwrap_or("");
    if let Some(doc) = document() {
        for part in linkify_parts(text) {
            match part {
                LinkPart::Text(t) => {
                    let _ = body.append_child(&doc.create_text_node(&t));
                }
                LinkPart::Link { href, label } => {
                    if let Some(a) = create_with("a", "", Some(&label)) {
                        let _ = a.set_attribute("href", &href);
                        let _ = a.set_attribute("target", "_blank");
                        let _ = a.set_attribute("rel", "noopener noreferrer");
                        on(&a, "click", |e| e.stop_propagation());
                        let _ = body.append_child(&a);
                    }
                }
            }
        }
    }
    let b_toggle = body.clone();
    on(&body, "click", move |_| {
        let on_now = !b_toggle.class_list().contains("open");
        toggle_class(&b_toggle, "open", on_now);
    });

    let dir_el = create_with("span", if it.dir == ItemDir::In { "dir in-d" } else { "dir" }, None)?;
    if let Some(svg) = icon(if it.dir == ItemDir::In { "down" } else { "up" }, "") {
        let _ = dir_el.append_child(&svg);
    }
    if let Some(doc) = document() {
        let who = if it.peer_name.is_empty() { "perangkat" } else { &it.peer_name };
        let prefix = if it.dir == ItemDir::In { "Teks dari " } else { "Teks ke " };
        let _ = dir_el.append_child(&doc.create_text_node(&format!("{prefix}{who}")));
    }
    let meta = create_with("div", "i-meta", None)?;
    let _ = meta.append_child(&dir_el);
    if let Some(t) = create_with("span", "", Some(&format_clock(it.at))) {
        let _ = meta.append_child(&t);
    }

    let wrap = create("div")?;
    let _ = wrap.append_child(&body);
    let _ = wrap.append_child(&meta);

    let id_copy = it.id.clone();
    let txt_copy = text.to_string();
    let copy_btn = ibtn("copy", "Salin teks", move || {
        let t = txt_copy.clone();
        let id = id_copy.clone();
        spawn_local(async move {
            let ok = copy_text(&t).await;
            if ok {
                mark_saved(&id);
            }
            toast(if ok { "Teks disalin" } else { "Gagal menyalin" }, false, 1800);
        });
    })?;
    let id_del = it.id.clone();
    let del_btn = ibtn("trash", "Hapus dari daftar", move || {
        let id = id_del.clone();
        confirm("Hapus pesan ini?", "Teks ini akan dihapus dari riwayat ruang ini.", "Hapus", true, move || {
            if let Some(r) = current_room() {
                r.remove(&id);
            }
        });
    })?;
    let acts = create_with("div", "acts", None)?;
    let _ = acts.append_child(&copy_btn);
    let _ = acts.append_child(&del_btn);

    let li = create_with("li", if it.dir == ItemDir::In { "item text in" } else { "item text out" }, None)?;
    let _ = li.append_child(&wrap);
    let _ = li.append_child(&acts);

    Some(ItemNode { li, file: None, state: Some(State::Done) })
}

/* ---------- kirim file, drop folder, tempel, teks ---------- */

fn send_files(files: Vec<File>) {
    if files.is_empty() {
        return;
    }
    let Some(r) = current_room() else { return };
    if r.status() != RoomStatus::Online {
        return;
    }
    match target_ids() {
        TargetSel::Disconnected => {}
        TargetSel::All => {
            r.send_files(files, None);
        }
        TargetSel::Some(ids) => {
            r.send_files(files, Some(&ids));
        }
    }
}

fn collect_file_list(list: Option<FileList>) -> Vec<File> {
    let Some(list) = list else { return Vec::new() };
    (0..list.length()).filter_map(|i| list.get(i)).collect()
}

fn has_files_type(dt: &JsValue) -> bool {
    let Ok(types) = Reflect::get(dt, &"types".into()) else { return false };
    if let Ok(includes) = Reflect::get(&types, &"includes".into()).and_then(|v| v.dyn_into::<Function>()) {
        return includes.call1(&types, &JsValue::from_str("Files")).ok().and_then(|v| v.as_bool()).unwrap_or(false);
    }
    Array::from(&types).iter().any(|v| v.as_string().as_deref() == Some("Files"))
}

fn files_from_dt_sync(dt: &JsValue) -> Vec<File> {
    let Ok(files) = Reflect::get(dt, &"files".into()) else { return Vec::new() };
    collect_file_list(files.dyn_into::<FileList>().ok())
}

async fn call_cb_promise(obj: &JsValue, method: &str) -> Result<JsValue, JsValue> {
    let f = Reflect::get(obj, &method.into())?.dyn_into::<Function>()?;
    let once = Once::new();
    let ok_o = once.clone();
    let ok = Closure::<dyn FnMut(JsValue)>::new(move |v| ok_o.resolve(&v));
    let err_o = once.clone();
    let err = Closure::<dyn FnMut(JsValue)>::new(move |e| err_o.reject(&e));
    let _ = f.call2(obj, ok.as_ref().unchecked_ref(), err.as_ref().unchecked_ref());
    once.wait().await
}

async fn walk_entry(entry: JsValue, out: &mut Vec<File>) -> Result<(), JsValue> {
    let mut stack = vec![entry];
    while let Some(en) = stack.pop() {
        let is_file = Reflect::get(&en, &"isFile".into()).ok().and_then(|v| v.as_bool()).unwrap_or(false);
        let is_dir = Reflect::get(&en, &"isDirectory".into()).ok().and_then(|v| v.as_bool()).unwrap_or(false);
        if is_file {
            let fv = call_cb_promise(&en, "file").await?;
            if let Ok(f) = fv.dyn_into::<File>() {
                out.push(f);
            }
        } else if is_dir {
            let create_reader = Reflect::get(&en, &"createReader".into())?.dyn_into::<Function>()?;
            let reader = create_reader.call0(&en)?;
            loop {
                let batch = call_cb_promise(&reader, "readEntries").await?;
                let arr = Array::from(&batch);
                if arr.length() == 0 {
                    break;
                }
                for i in (0..arr.length()).rev() {
                    stack.push(arr.get(i));
                }
            }
        }
    }
    Ok(())
}

async fn files_from_drop(dt: JsValue) -> Vec<File> {
    let mut entries = Vec::new();
    if let Ok(items) = Reflect::get(&dt, &"items".into()) {
        if !items.is_undefined() && !items.is_null() {
            let arr = Array::from(&items);
            for item in arr.iter() {
                if let Ok(f) = Reflect::get(&item, &"webkitGetAsEntry".into()).and_then(|v| v.dyn_into::<Function>()) {
                    if let Ok(en) = f.call0(&item) {
                        if !en.is_undefined() && !en.is_null() {
                            entries.push(en);
                        }
                    }
                }
            }
        }
    }
    if entries.is_empty() {
        return files_from_dt_sync(&dt);
    }
    let mut out = Vec::new();
    for en in entries {
        if walk_entry(en, &mut out).await.is_err() {
            return files_from_dt_sync(&dt);
        }
    }
    out
}

fn autosize() {
    let Some(ta) = by_id_as::<HtmlTextAreaElement>("text-in") else { return };
    let _ = ta.style().set_property("height", "auto");
    let h = ta.scroll_height().min(140);
    let _ = ta.style().set_property("height", &format!("{h}px"));
}

fn construct_file(blob: &Blob, name: &str, mime: &str) -> Option<File> {
    let w = window()?;
    let ctor = Reflect::get(&w, &"File".into()).ok()?.dyn_into::<Function>().ok()?;
    let parts = Array::new();
    parts.push(blob);
    let opts = Object::new();
    let _ = Reflect::set(&opts, &"type".into(), &JsValue::from_str(mime));
    let args = Array::new();
    args.push(&parts);
    args.push(&JsValue::from_str(name));
    args.push(&opts);
    Reflect::construct(&ctor, &args).ok()?.dyn_into::<File>().ok()
}

async fn paste_from_button() {
    let Some(w) = window() else { return };
    let nav: JsValue = w.navigator().into();
    let clip = Reflect::get(&nav, &"clipboard".into()).ok();
    let read_fn = clip
        .as_ref()
        .filter(|c| !c.is_undefined() && !c.is_null())
        .and_then(|c| Reflect::get(c, &"read".into()).ok())
        .and_then(|f| f.dyn_into::<Function>().ok());
    let (Some(clip), Some(read_fn)) = (clip, read_fn) else {
        toast("Browser tidak mengizinkan akses clipboard. Coba tekan Ctrl+V.", true, 2600);
        return;
    };
    let Ok(p) = read_fn.call0(&clip) else {
        toast("Browser tidak mengizinkan akses clipboard. Coba tekan Ctrl+V.", true, 2600);
        return;
    };
    let Ok(items_val) = JsFuture::from(Promise::from(p)).await else {
        toast("Browser tidak mengizinkan akses clipboard. Coba tekan Ctrl+V.", true, 2600);
        return;
    };
    let mut files = Vec::new();
    for it in Array::from(&items_val).iter() {
        let types = Reflect::get(&it, &"types".into()).map(|v| Array::from(&v)).unwrap_or_else(|_| Array::new());
        let img_type = types.iter().filter_map(|v| v.as_string()).find(|t| t.starts_with("image/"));
        let get_type = Reflect::get(&it, &"getType".into()).ok().and_then(|v| v.dyn_into::<Function>().ok());
        let Some(get_type) = get_type else { continue };
        if let Some(mime) = img_type {
            if let Ok(bp) = get_type.call1(&it, &JsValue::from_str(&mime)) {
                if let Ok(bv) = JsFuture::from(Promise::from(bp)).await {
                    if let Ok(blob) = bv.dyn_into::<Blob>() {
                        let ext = mime.split('/').nth(1).unwrap_or("png").replace("jpeg", "jpg");
                        let name = format!("tempel-{}.{ext}", crate::util::timer::now_ms() as u64);
                        if let Some(f) = construct_file(&blob, &name, &mime) {
                            files.push(f);
                        }
                    }
                }
            }
        } else if types.iter().any(|v| v.as_string().as_deref() == Some("text/plain")) {
            if let Ok(bp) = get_type.call1(&it, &JsValue::from_str("text/plain")) {
                if let Ok(bv) = JsFuture::from(Promise::from(bp)).await {
                    if let Ok(blob) = bv.dyn_into::<Blob>() {
                        if let Ok(tv) = JsFuture::from(blob.text()).await {
                            if let Some(t) = tv.as_string() {
                                apply_shared_text(t);
                            }
                        }
                    }
                }
            }
        }
    }
    if !files.is_empty() {
        send_files(files);
    } else if by_id_as::<HtmlTextAreaElement>("text-in").map(|t| t.value().is_empty()).unwrap_or(true) {
        toast("Clipboard kosong.", false, 2600);
    }
}

/* ---------- keluar & hapus permanen ---------- */

fn unsaved_items(r: &Room) -> Vec<Item> {
    r.items()
        .into_iter()
        .filter(|i| i.dir == ItemDir::In && !i.saved && i.state == State::Done && (i.kind == ItemKind::Text || i.blob_ref().is_some()))
        .collect()
}

fn render_leave() {
    let Some(r) = current_room() else { return };
    let un = unsaved_items(&r);
    set_hidden("lv-warn", un.is_empty());
    set_hidden("lv-dl", un.is_empty());
    if !un.is_empty() {
        let f = un.iter().filter(|i| i.kind == ItemKind::File).count();
        let t = un.len() - f;
        set_text("lv-n", &unsaved_summary(f, t));
        if let Some(ul) = by_id("lv-list") {
            let mut kids: Vec<Element> = un
                .iter()
                .take(5)
                .filter_map(|i| {
                    let label = if i.kind == ItemKind::Text {
                        let snippet: String = i.text.as_deref().unwrap_or("").chars().take(40).collect();
                        format!("Teks: {snippet}")
                    } else {
                        i.name.clone()
                    };
                    create_with("li", "", Some(&label))
                })
                .collect();
            if un.len() > 5 {
                if let Some(more) = create_with("li", "", Some(&format!("dan {} lainnya…", un.len() - 5))) {
                    kids.push(more);
                }
            }
            replace_children(&ul, &kids);
        }
        set_text(
            "lv-text",
            "Kalau keluar sekarang, semuanya hilang permanen dari perangkat ini dan tidak bisa diminta ulang. Unduh dulu agar aman.",
        );
        set_text("lv-go-t", "Keluar tanpa unduh");
    } else {
        set_text(
            "lv-text",
            "Sambungan diputus, kode ruang ditutup, dan seluruh riwayat sesi dihapus permanen dari perangkat ini. File yang sudah kamu unduh tetap aman di perangkatmu.",
        );
        set_text("lv-go-t", "Keluar & hapus");
    }
}

async fn download_unsaved(btn: Element) {
    let Some(r) = current_room() else { return };
    let un = unsaved_items(&r);
    if un.is_empty() {
        return;
    }
    set_disabled(&btn, true);
    let mut entries: Vec<(String, Blob)> = un
        .iter()
        .filter(|i| i.kind == ItemKind::File)
        .filter_map(|i| Some((i.name.clone(), i.blob_ref()?.clone())))
        .collect();
    let texts: Vec<(String, String, String)> = un
        .iter()
        .filter(|i| i.kind == ItemKind::Text)
        .map(|i| (format_clock(i.at), i.peer_name.clone(), i.text.clone().unwrap_or_default()))
        .collect();
    if !texts.is_empty() {
        let content = format_unsaved_texts(&texts);
        let parts = Array::new();
        parts.push(&JsValue::from_str(&content));
        let opts = BlobPropertyBag::new();
        opts.set_type("text/plain");
        if let Ok(b) = Blob::new_with_str_sequence_and_options(&parts, &opts) {
            entries.push(("teks-masuk.txt".into(), b));
        }
    }
    let code = r.code().unwrap_or_else(|| "SyncLutio".into());
    let ok = if entries.len() == 1 {
        dom::download(&entries[0].1, &entries[0].0);
        true
    } else if entries.len() > 1 {
        match build_zip(entries, None).await {
            Ok(z) => {
                dom::download(&z, &format!("SyncLutio-{code}.zip"));
                true
            }
            Err(err) => {
                toast(&err, true, 2600);
                false
            }
        }
    } else {
        false
    };
    if ok {
        for it in &un {
            mark_saved(&it.id);
        }
        toast("Terunduh. Cek folder Unduhan.", false, 2500);
    }
    set_disabled(&btn, false);
    render_leave();
}

/// Hapus permanen: sambungan, memori, IndexedDB, sessionStorage, cache Bagikan, wake lock, tampilan.
pub async fn purge() {
    let r = ROOM.with(|c| c.borrow_mut().take());
    SNAP_TIMER.with(|c| *c.borrow_mut() = None);
    ASK_QUEUE.with(|q| q.borrow_mut().clear());
    ASKING.with(|a| *a.borrow_mut() = None);
    RESUMING.with(|c| c.set(false));
    dialogs::close("dlg-ask");
    dialogs::close("dlg-prev");
    storage::remove(Area::Session, "room");
    if let Some(r) = r {
        r.exit().await;
    }
    NODES.with(|c| c.borrow_mut().clear());
    DIRTY.with(|c| c.borrow_mut().clear());
    SEL.with(|c| c.borrow_mut().clear());
    PENDING_SHARE.with(|c| c.borrow_mut().clear());
    PREV_LIST.with(|c| c.borrow_mut().clear());
    for id in ["items", "devices", "qr", "code-tiles"] {
        if let Some(e) = by_id(id) {
            e.set_text_content(None);
        }
    }
    if let Some(t) = by_id_as::<HtmlTextAreaElement>("text-in") {
        t.set_value("");
        autosize();
    }
    store::wipe().await;
    storage::remove(Area::Session, "room"); // jaga-jaga: pastikan tidak ada snapshot tersisa
    dom::delete_cache(SHARE_CACHE).await;
    pwa::wake(false);
    set_hidden("btn-wait-retry", true);
    set_text("btn-wait-cancel", "Batal");
    state::show(Route::Home);
}

/* ---------- preview ---------- */

fn previewable(r: &Room) -> Vec<String> {
    let mut ids: Vec<String> = r
        .items()
        .into_iter()
        .filter(|i| i.kind == ItemKind::File && (i.state == State::Done || i.dir == ItemDir::Out))
        .map(|i| i.id)
        .collect();
    ids.reverse();
    ids
}

fn open_preview(id: &str) {
    let Some(r) = current_room() else { return };
    let list = previewable(&r);
    let idx = list.iter().position(|x| x == id).unwrap_or(0);
    PREV_LIST.with(|c| *c.borrow_mut() = list);
    PREV_I.with(|c| c.set(idx));
    render_preview();
    dialogs::open("dlg-prev");
}

fn clear_stage() {
    PREV_GEN.with(|c| c.set(c.get().wrapping_add(1)));
    let Some(st) = by_id("prev-stage") else { return };
    for m in qsa_in(&st, "video,audio") {
        if let Ok(pause) = Reflect::get(&m, &"pause".into()).and_then(|v| v.dyn_into::<Function>()) {
            let _ = pause.call0(&m);
        }
    }
    st.set_text_content(None);
}

fn render_prev_none(st: &Element, it: &Item, msg: &str) {
    let Some(box_) = create_with("div", "prev-none", None) else { return };
    if let Some(svg) = icon(kind_icon(&it.file_type), "xl") {
        let _ = box_.append_child(&svg);
    }
    if let Some(p) = create_with("p", "", Some(msg)) {
        let _ = box_.append_child(&p);
    }
    if let Some(btn) = create_with("button", "btn primary", None) {
        let _ = btn.set_attribute("type", "button");
        if let Some(svg) = icon("down", "") {
            let _ = btn.append_child(&svg);
        }
        if let Some(doc) = document() {
            let _ = btn.append_child(&doc.create_text_node("Unduh file"));
        }
        let id = it.id.clone();
        on(&btn, "click", move |_| {
            if let Some(r) = current_room() {
                if let (Some(blob), Some(item)) = (r.blob_of(&id), r.item(&id)) {
                    dom::download(&blob, &item.name);
                    mark_saved(&id);
                }
            }
        });
        let _ = box_.append_child(&btn);
    }
    replace_children(st, &[box_]);
}

fn render_preview() {
    clear_stage();
    let gen = PREV_GEN.with(|c| c.get());
    let (len, idx, id) = PREV_LIST.with(|c| {
        let list = c.borrow();
        let i = PREV_I.with(|p| p.get()).min(list.len().saturating_sub(1));
        (list.len(), i, list.get(i).cloned())
    });
    let (Some(r), Some(id), Some(st)) = (current_room(), id, by_id("prev-stage")) else { return };
    let Some(it) = r.item(&id) else { return };

    set_text("prev-name", &it.name);
    let who = if it.peer_name.is_empty() { "perangkat" } else { &it.peer_name };
    let dir_txt = if it.dir == ItemDir::In { "dari " } else { "ke " };
    set_text("prev-meta", &format!("{} · {dir_txt}{who}", format_bytes(it.size)));
    set_text("prev-pos", &format!("{} / {len}", idx + 1));
    if let Some(l) = by_id("prev-l") {
        set_disabled(&l, idx == 0);
    }
    if let Some(rb) = by_id("prev-r") {
        set_disabled(&rb, idx + 1 >= len);
    }

    let url = r.url_for(&id);
    match (it.file_type.as_str(), url) {
        ("image", Some(u)) => {
            if let Some(im) = create("img") {
                let _ = im.set_attribute("src", &u);
                let _ = im.set_attribute("alt", &it.name);
                let st2 = st.clone();
                let it2 = it.clone();
                on(&im, "error", move |_| render_prev_none(&st2, &it2, "Gambar ini tidak bisa ditampilkan browser."));
                let _ = st.append_child(&im);
            }
        }
        ("video", Some(u)) => {
            if let Some(v) = create("video") {
                let _ = v.set_attribute("src", &u);
                let _ = v.set_attribute("controls", "");
                let _ = v.set_attribute("playsinline", "");
                let _ = v.set_attribute("preload", "metadata");
                let st2 = st.clone();
                let it2 = it.clone();
                on(&v, "error", move |_| {
                    render_prev_none(&st2, &it2, "Format video ini tidak didukung browser. Unduh untuk memutarnya.");
                });
                let _ = st.append_child(&v);
            }
        }
        ("audio", Some(u)) => {
            if let (Some(wrap), Some(disc), Some(a)) = (
                create_with("div", "prev-audio", None),
                create_with("div", "disc", None),
                create("audio"),
            ) {
                if let Some(svg) = icon("music", "") {
                    let _ = disc.append_child(&svg);
                }
                let _ = a.set_attribute("src", &u);
                let _ = a.set_attribute("controls", "");
                let _ = a.set_attribute("preload", "metadata");
                let st2 = st.clone();
                let it2 = it.clone();
                on(&a, "error", move |_| render_prev_none(&st2, &it2, "Format audio ini tidak didukung browser."));
                let _ = wrap.append_child(&disc);
                let _ = wrap.append_child(&a);
                let _ = st.append_child(&wrap);
            }
        }
        ("pdf", Some(u)) => {
            if let Some(fr) = create("iframe") {
                let _ = fr.set_attribute("src", &u);
                let _ = fr.set_attribute("title", &it.name);
                let _ = st.append_child(&fr);
            }
            if let Some(note) = create_with("div", "pdf-note", Some("Layar sentuh tidak bisa menampilkan PDF di dalam halaman. Buka di tab baru untuk membacanya.")) {
                let _ = st.append_child(&note);
            }
            if let Some(btn) = create_with("button", "btn sm pdf-open", None) {
                let _ = btn.set_attribute("type", "button");
                if let Some(svg) = icon("ext", "") {
                    let _ = btn.append_child(&svg);
                }
                if let Some(doc) = document() {
                    let _ = btn.append_child(&doc.create_text_node("Buka di tab baru"));
                }
                on(&btn, "click", move |_| {
                    if let Some(w) = window() {
                        let _ = w.open_with_url_and_target_and_features(&u, "_blank", "noopener");
                    }
                });
                let _ = st.append_child(&btn);
            }
        }
        ("text", _) => {
            let Some(blob) = r.blob_of(&id) else {
                render_prev_none(&st, &it, "Preview belum tersedia untuk jenis file ini.");
                return;
            };
            let bsize = blob.size();
            spawn_local(async move {
                let slice = match blob.slice_with_f64_and_f64(0.0, PREVIEW_TEXT_LIMIT.min(bsize)) {
                    Ok(s) => s,
                    Err(_) => return,
                };
                let Ok(tv) = JsFuture::from(slice.text()).await else { return };
                if PREV_GEN.with(|c| c.get()) != gen {
                    return;
                }
                let text = format!("{}{}", tv.as_string().unwrap_or_default(), preview_text_suffix(bsize));
                if let Some(pre) = create_with("pre", "", Some(&text)) {
                    replace_children(&st, &[pre]);
                }
            });
        }
        _ => render_prev_none(&st, &it, "Preview belum tersedia untuk jenis file ini."),
    }
}

/* ---------- registrasi event statis ---------- */

pub fn init() {
    on_id("btn-host", "click", |_| start_host());
    on_id("join-form", "submit", |e| {
        e.prevent_default();
        let raw = by_id_as::<HtmlInputElement>("code").map(|i| i.value()).unwrap_or_default();
        start_join(&raw);
    });
    on_id("code", "input", |_| {
        if let Some(i) = by_id_as::<HtmlInputElement>("code") {
            i.set_value(&norm_code(&i.value()));
        }
    });
    on_id("foot-safe", "click", |e| {
        e.prevent_default();
        dialogs::open("dlg-safe");
    });

    // Persetujuan host
    on_id("ask-yes", "click", |_| {
        let a = ASKING.with(|c| c.borrow_mut().take());
        dialogs::close("dlg-ask");
        if let Some(req) = a {
            req.approve();
        }
        next_ask();
    });
    on_id("ask-no", "click", |_| {
        let a = ASKING.with(|c| c.borrow_mut().take());
        dialogs::close("dlg-ask");
        if let Some(req) = a {
            req.deny();
        }
        next_ask();
    });
    on_id("dlg-ask", "cancel", |e| e.prevent_default());

    // Pilih file / media / kamera
    for (btn, inp) in [("pick-files", "in-files"), ("pick-media", "in-media"), ("pick-cam", "in-cam")] {
        on_id(btn, "click", move |e| {
            e.stop_propagation();
            if let Some(el) = by_id_as::<HtmlElement>(inp) {
                el.click();
            }
        });
    }
    for inp in ["in-files", "in-media", "in-cam"] {
        on_id(inp, "change", move |_| {
            if let Some(el) = by_id_as::<HtmlInputElement>(inp) {
                let files = collect_file_list(el.files());
                el.set_value("");
                send_files(files);
            }
        });
    }
    on_id("drop", "click", |_| {
        if let Some(el) = by_id_as::<HtmlElement>("in-files") {
            el.click();
        }
    });
    on_id("drop", "keydown", |e| {
        if let Ok(ke) = e.dyn_into::<KeyboardEvent>() {
            let k = ke.key();
            if k == "Enter" || k == " " {
                ke.prevent_default();
                if let Some(el) = by_id_as::<HtmlElement>("in-files") {
                    el.click();
                }
            }
        }
    });
    on_id("pick-paste", "click", |e| {
        e.stop_propagation();
        spawn_local(paste_from_button());
    });
    if let Some(doc) = document() {
        on(&doc, "paste", |e| {
            let Some(r) = current_room() else { return };
            if r.status() != RoomStatus::Online {
                return;
            }
            let active_tag = document()
                .and_then(|d| d.active_element())
                .map(|el| el.tag_name())
                .unwrap_or_default();
            if should_ignore_paste_tag(&active_tag) {
                return;
            }
            if let Ok(cd) = Reflect::get(&e, &"clipboardData".into()) {
                let files = files_from_dt_sync(&cd);
                if !files.is_empty() {
                    e.prevent_default();
                    send_files(files);
                }
            }
        });
    }
    if let Some(w) = window() {
        on(&w, "dragenter", |e| {
            if let Ok(dt) = Reflect::get(&e, &"dataTransfer".into()) {
                if has_files_type(&dt) {
                    DRAG_N.with(|c| c.set(c.get() + 1));
                    if let Some(d) = by_id("drop") {
                        toggle_class(&d, "over", true);
                    }
                }
            }
        });
        on(&w, "dragleave", |_| {
            let n = DRAG_N.with(|c| {
                let v = (c.get() - 1).max(0);
                c.set(v);
                v
            });
            if n == 0 {
                if let Some(d) = by_id("drop") {
                    toggle_class(&d, "over", false);
                }
            }
        });
        on(&w, "dragover", |e| {
            if let Ok(dt) = Reflect::get(&e, &"dataTransfer".into()) {
                if has_files_type(&dt) {
                    e.prevent_default();
                }
            }
        });
        on(&w, "drop", |e| {
            let Ok(dt) = Reflect::get(&e, &"dataTransfer".into()) else { return };
            if !has_files_type(&dt) {
                return;
            }
            e.prevent_default();
            DRAG_N.with(|c| c.set(0));
            if let Some(d) = by_id("drop") {
                toggle_class(&d, "over", false);
            }
            let online = current_room().map(|r| r.status() == RoomStatus::Online).unwrap_or(false);
            if online {
                spawn_local(async move {
                    let files = files_from_drop(dt).await;
                    send_files(files);
                });
            }
        });
    }

    // Teks
    on_id("text-in", "input", |_| autosize());
    on_id("text-in", "keydown", |e| {
        if let Ok(ke) = e.dyn_into::<KeyboardEvent>() {
            if should_send_on_enter(
                &ke.key(),
                ke.shift_key(),
                ke.is_composing(),
                match_media_coarse(),
                ke.ctrl_key(),
                ke.meta_key(),
            ) {
                ke.prevent_default();
                if let Some(form) = by_id("text-form") {
                    if let Ok(f) = Reflect::get(&form, &"requestSubmit".into()).and_then(|v| v.dyn_into::<Function>()) {
                        let _ = f.call0(&form);
                    }
                }
            }
        }
    });
    on_id("text-form", "submit", |e| {
        e.prevent_default();
        let Some(r) = current_room() else { return };
        let Some(ta) = by_id_as::<HtmlTextAreaElement>("text-in") else { return };
        let val = ta.value();
        if val.trim().is_empty() {
            return;
        }
        let sent = match target_ids() {
            TargetSel::Disconnected => None,
            TargetSel::All => r.send_text(&val, None),
            TargetSel::Some(ids) => r.send_text(&val, Some(&ids)),
        };
        if sent.is_some() {
            ta.set_value("");
            autosize();
        }
    });

    // Tray Bagikan
    on_id("tray-send", "click", |_| {
        let files = PENDING_SHARE.with(|c| std::mem::take(&mut *c.borrow_mut()));
        set_hidden("shared-tray", true);
        send_files(files);
    });
    on_id("tray-drop", "click", |_| {
        PENDING_SHARE.with(|c| c.borrow_mut().clear());
        set_hidden("shared-tray", true);
    });

    // Salin kode / tautan / bagikan
    on_id("code-tiles", "click", |_| {
        let Some(code) = current_room().and_then(|r| r.code()) else { return };
        spawn_local(async move {
            let ok = copy_text(&code).await;
            if let Some(t) = by_id("code-tiles") {
                toggle_class(&t, "copied", true);
                after_ms(1_200, move || toggle_class(&t, "copied", false));
            }
            toast(if ok { "Kode disalin" } else { "Gagal menyalin" }, !ok, 1600);
        });
    });
    on_id("btn-copylink", "click", |_| {
        let Some(code) = current_room().and_then(|r| r.code()) else { return };
        spawn_local(async move {
            let ok = copy_text(&join_url(&code)).await;
            toast(if ok { "Tautan undangan disalin" } else { "Gagal menyalin" }, false, 1800);
        });
    });
    on_id("btn-share", "click", |_| {
        let Some(code) = current_room().and_then(|r| r.code()) else { return };
        spawn_local(async move {
            dom::share("SyncLutio", &format!("Gabung ruang SyncLutio {code}"), &join_url(&code)).await;
        });
    });

    // Host mengeluarkan tamu (delegasi klik pada daftar perangkat, tahan terhadap render ulang)
    on_id("devices", "click", |e| {
        let Some(btn) = e
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|el| el.closest("button[data-kick]").ok().flatten())
        else {
            return;
        };
        let Some(id) = btn.get_attribute("data-kick") else { return };
        let Some(r) = current_room() else { return };
        if r.role() != Some(Role::Host) {
            return;
        }
        // dialog kustom (bukan window.confirm); id tamu disimpan di tombol konfirmasi
        set_text("kick-name", &r.name_of(&id));
        if let Some(go) = by_id("kick-go") {
            let _ = go.set_attribute("data-id", &id);
        }
        dialogs::open("dlg-kick");
    });
    on_id("kick-no", "click", |_| dialogs::close("dlg-kick"));
    on_id("kick-go", "click", |e| {
        dialogs::close("dlg-kick");
        let id = e
            .current_target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|el| el.get_attribute("data-id"));
        let (Some(id), Some(r)) = (id, current_room()) else { return };
        if r.role() != Some(Role::Host) {
            return;
        }
        if !r.kick(&id) {
            toast("Perangkat itu sudah tidak terhubung.", true, 2600);
        }
    });

    // Keluar & bersihkan & ZIP
    on_id("btn-leave-top", "click", |_| {
        if has_room() {
            render_leave();
            dialogs::open("dlg-leave");
        }
    });
    on_id("lv-cancel", "click", |_| dialogs::close("dlg-leave"));
    on_id("lv-go", "click", |_| {
        dialogs::close("dlg-leave");
        spawn_local(async {
            purge().await;
            toast("Kamu sudah keluar. Semua riwayat dihapus permanen.", false, 4500);
        });
    });
    on_id("lv-dl", "click", |_| {
        if let Some(btn) = by_id("lv-dl") {
            spawn_local(download_unsaved(btn));
        }
    });
    on_id("btn-wait-cancel", "click", |_| spawn_local(purge()));
    on_id("btn-wait-retry", "click", |_| {
        if let Some(w) = window() {
            let _ = w.location().reload();
        }
    });
    on_id("btn-clear", "click", |_| {
        if current_room().is_none() {
            return;
        }
        confirm(
            "Bersihkan riwayat?",
            "Semua item yang sudah selesai atau dihentikan dihapus dari daftar. Transfer yang sedang berjalan tidak ikut terhapus.",
            "Bersihkan",
            true,
            || {
                let Some(r) = current_room() else { return };
                for it in r.items() {
                    if !it.state.is_running() {
                        r.remove(&it.id);
                    }
                }
            },
        );
    });
    on_id("cf-no", "click", |_| {
        CONFIRM_CB.with(|c| c.borrow_mut().take());
        dialogs::close("dlg-confirm");
    });
    on_id("cf-go", "click", |_| {
        dialogs::close("dlg-confirm");
        let cb = CONFIRM_CB.with(|c| c.borrow_mut().take());
        if let Some(cb) = cb {
            cb();
        }
    });
    on_id("btn-zip", "click", |_| {
        let (Some(r), Some(btn)) = (current_room(), by_id("btn-zip")) else { return };
        let list: Vec<Item> = r
            .items()
            .into_iter()
            .filter(|i| i.dir == ItemDir::In && i.kind == ItemKind::File && i.state == State::Done)
            .collect();
        if list.is_empty() {
            return;
        }
        let entries: Vec<(String, Blob)> = list
            .iter()
            .filter_map(|i| Some((i.name.clone(), i.blob.clone()?)))
            .collect();
        let code = r.code().unwrap_or_else(|| "SyncLutio".into());
        let ids: Vec<String> = list.into_iter().map(|i| i.id).collect();
        let n = ids.len();
        confirm("Unduh semua file?", &format!("{n} file diterima akan dikemas dalam satu ZIP."), "Unduh", false, move || {
            set_disabled(&btn, true);
            spawn_local(async move {
                match build_zip(entries, None).await {
                    Ok(blob) => {
                        dom::download(&blob, &format!("SyncLutio-{code}.zip"));
                        for id in ids {
                            mark_saved(&id);
                        }
                    }
                    Err(err) => toast(&err, true, 2600),
                }
                set_disabled(&btn, false);
            });
        });
    });

    // Scan QR
    on_id("btn-scan", "click", |_| {
        set_text("scan-msg", "Arahkan kamera ke QR yang tampil di layar perangkat host.");
        dialogs::open("dlg-scan");
        let Some(video) = by_id_as::<HtmlVideoElement>("scan-video") else { return };
        let sc = Scanner::new(video, |code| {
            dialogs::close("dlg-scan");
            start_join(&code);
        });
        let Ok(sc) = sc else { return };
        SCANNER.with(|s| *s.borrow_mut() = Some(sc.clone()));
        spawn_local(async move {
            if let Err(e) = sc.start().await {
                let name = Reflect::get(&e, &"name".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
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

    // Preview
    on_id("prev-dl", "click", |_| {
        let id = PREV_LIST.with(|c| c.borrow().get(PREV_I.with(|i| i.get())).cloned());
        if let (Some(r), Some(id)) = (current_room(), id) {
            if let (Some(blob), Some(it)) = (r.blob_of(&id), r.item(&id)) {
                let name = it.name.clone();
                let label = name.clone();
                confirm("Unduh file ini?", &label, "Unduh", false, move || {
                    dom::download(&blob, &name);
                    mark_saved(&id);
                });
            }
        }
    });
    on_id("prev-l", "click", |_| {
        let cur = PREV_I.with(|i| i.get());
        if cur > 0 {
            PREV_I.with(|i| i.set(cur - 1));
            render_preview();
        }
    });
    on_id("prev-r", "click", |_| {
        let len = PREV_LIST.with(|c| c.borrow().len());
        let cur = PREV_I.with(|i| i.get());
        if cur + 1 < len {
            PREV_I.with(|i| i.set(cur + 1));
            render_preview();
        }
    });
    on_id("dlg-prev", "keydown", |e| {
        if let Ok(ke) = e.dyn_into::<KeyboardEvent>() {
            match ke.key().as_str() {
                "ArrowLeft" => {
                    if let Some(b) = by_id_as::<HtmlElement>("prev-l") {
                        b.click();
                    }
                }
                "ArrowRight" => {
                    if let Some(b) = by_id_as::<HtmlElement>("prev-r") {
                        b.click();
                    }
                }
                _ => {}
            }
        }
    });
    on_id("dlg-prev", "close", |_| clear_stage());
}
