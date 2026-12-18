//! PWA: registrasi service worker, dialog pasang kustom (`beforeinstallprompt` + iOS),
//! wake lock, peringatan tutup tab, Web Share Target (`readShared`), dan `#join=` / `hashchange`.
use super::{dialogs, room_pure, state::{self, Route}};
use crate::config::SHARE_CACHE;
use crate::util::dom::{self, on, on_id, set_hidden, set_text, toast, window};
use crate::util::storage::{self, Area};
use js_sys::{Array, Function, Object, Promise, Reflect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{Blob, EventTarget, File};

thread_local! {
    static INSTALL_EVT: RefCell<Option<JsValue>> = const { RefCell::new(None) };
    static WAKE_LOCK: RefCell<Option<JsValue>> = const { RefCell::new(None) };
    static WAKE_SEQ: Cell<u64> = const { Cell::new(0) };
    static ON_JOIN: RefCell<Option<Rc<dyn Fn(String)>>> = const { RefCell::new(None) };
    static ON_SHARED_TEXT: RefCell<Option<Rc<dyn Fn(String)>>> = const { RefCell::new(None) };
    static ACTIVE_COUNT: RefCell<Option<Rc<dyn Fn() -> usize>>> = const { RefCell::new(None) };
}

fn match_media_matches(query: &str) -> bool {
    let Some(w) = window() else { return false };
    let Ok(f) = Reflect::get(&w, &"matchMedia".into()).and_then(|v| v.dyn_into::<Function>()) else {
        return false;
    };
    let Ok(mq) = f.call1(&w, &JsValue::from_str(query)) else {
        return false;
    };
    Reflect::get(&mq, &"matches".into()).ok().and_then(|v| v.as_bool()).unwrap_or(false)
}

fn is_standalone() -> bool {
    if match_media_matches("(display-mode: standalone)") {
        return true;
    }
    window()
        .and_then(|w| Reflect::get(&w.navigator(), &"standalone".into()).ok())
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

fn is_ios() -> bool {
    let Some(nav) = window().map(|w| w.navigator()) else { return false };
    let ua = nav.user_agent().unwrap_or_default();
    let touch = nav.max_touch_points();
    room_pure::is_ios_ua(&ua, touch)
}

/// Tombol Pasang hanya tampil di beranda, bukan mode standalone, dan bila prompt atau iOS tersedia.
pub fn refresh_install() {
    let has_evt = INSTALL_EVT.with(|c| c.borrow().is_some());
    let on_home = state::route() == Some(Route::Home);
    let show = room_pure::can_show_install(is_standalone(), has_evt, is_ios(), on_home);
    set_hidden("btn-install", !show);
}

fn register_sw() {
    let Some(w) = window() else { return };
    let loc = w.location();
    let proto = loc.protocol().unwrap_or_default();
    let host = loc.hostname().unwrap_or_default();
    if !room_pure::can_register_sw(&proto, &host) {
        return;
    }
    let nav: JsValue = w.navigator().into();
    let Ok(sw) = Reflect::get(&nav, &"serviceWorker".into()) else { return };
    if sw.is_undefined() || sw.is_null() {
        return;
    }
    if let Ok(reg) = Reflect::get(&sw, &"register".into()).and_then(|v| v.dyn_into::<Function>()) {
        if let Ok(p) = reg.call1(&sw, &JsValue::from_str("sw.js")) {
            let p = Promise::from(p);
            spawn_local(async move {
                let _ = JsFuture::from(p).await;
            });
        }
    }
}

/// Wake lock layar selama ada transfer aktif (dijaga counter agar tidak bocor saat toggle cepat).
pub fn wake(on_flag: bool) {
    let seq = WAKE_SEQ.with(|c| {
        let n = c.get().wrapping_add(1);
        c.set(n);
        n
    });
    if !on_flag {
        if let Some(lock) = WAKE_LOCK.with(|c| c.borrow_mut().take()) {
            release_sentinel(&lock);
        }
        return;
    }
    if WAKE_LOCK.with(|c| c.borrow().is_some()) {
        return;
    }
    spawn_local(async move {
        let Some(w) = window() else { return };
        let nav: JsValue = w.navigator().into();
        let Ok(wl) = Reflect::get(&nav, &"wakeLock".into()) else { return };
        if wl.is_undefined() || wl.is_null() {
            return;
        }
        let Ok(req) = Reflect::get(&wl, &"request".into()).and_then(|v| v.dyn_into::<Function>()) else {
            return;
        };
        let Ok(p) = req.call1(&wl, &JsValue::from_str("screen")) else { return };
        let Ok(sentinel) = JsFuture::from(Promise::from(p)).await else { return };
        if WAKE_SEQ.with(|c| c.get()) != seq {
            release_sentinel(&sentinel);
            return;
        }
        if let Some(et) = sentinel.dyn_ref::<EventTarget>() {
            let s_ref = sentinel.clone();
            let cb = Closure::once_into_js(move || {
                WAKE_LOCK.with(|c| {
                    let same = c.borrow().as_ref().map(|cur| cur == &s_ref).unwrap_or(false);
                    if same {
                        *c.borrow_mut() = None;
                    }
                });
            });
            let _ = et.add_event_listener_with_callback("release", cb.unchecked_ref());
        }
        WAKE_LOCK.with(|c| *c.borrow_mut() = Some(sentinel));
    });
}

fn release_sentinel(lock: &JsValue) {
    if let Ok(rel) = Reflect::get(lock, &"release".into()).and_then(|v| v.dyn_into::<Function>()) {
        if let Ok(p) = rel.call0(lock) {
            let p = Promise::from(p);
            spawn_local(async move {
                let _ = JsFuture::from(p).await;
            });
        }
    }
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

fn decode_name_header(res: &JsValue) -> String {
    let raw = Reflect::get(res, &"headers".into())
        .ok()
        .and_then(|h| {
            let get = Reflect::get(&h, &"get".into()).ok()?.dyn_into::<Function>().ok()?;
            get.call1(&h, &JsValue::from_str("X-Name")).ok()?.as_string()
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "file".into());
    js_sys::decode_uri_component(&raw)
        .ok()
        .map(String::from)
        .filter(|s| !s.is_empty())
        .unwrap_or(raw)
}

/// Baca file/teks yang dititipkan service worker di Cache Storage `synclutio-share`.
pub async fn read_shared() -> Vec<File> {
    let Some(w) = window() else { return Vec::new() };
    let loc = w.location();
    let search = loc.search().unwrap_or_default();
    if !room_pure::should_read_share(&search) {
        return Vec::new();
    }
    let path = loc.pathname().unwrap_or_default();
    let hash = loc.hash().unwrap_or_default();
    if let Ok(hist) = w.history() {
        let _ = hist.replace_state_with_url(&JsValue::NULL, "", Some(&format!("{path}{hash}")));
    }
    let mut files = Vec::new();
    let Ok(caches) = Reflect::get(&w, &"caches".into()) else { return files };
    if caches.is_undefined() || caches.is_null() {
        return files;
    }
    let Ok(open_fn) = Reflect::get(&caches, &"open".into()).and_then(|v| v.dyn_into::<Function>()) else {
        return files;
    };
    let Ok(open_p) = open_fn.call1(&caches, &JsValue::from_str(SHARE_CACHE)) else { return files };
    let Ok(cache) = JsFuture::from(Promise::from(open_p)).await else { return files };
    let Ok(keys_fn) = Reflect::get(&cache, &"keys".into()).and_then(|v| v.dyn_into::<Function>()) else {
        return files;
    };
    let Ok(keys_p) = keys_fn.call0(&cache) else { return files };
    let Ok(keys_val) = JsFuture::from(Promise::from(keys_p)).await else { return files };
    let (Ok(match_fn), Ok(del_fn)) = (
        Reflect::get(&cache, &"match".into()).and_then(|v| v.dyn_into::<Function>()),
        Reflect::get(&cache, &"delete".into()).and_then(|v| v.dyn_into::<Function>()),
    ) else {
        return files;
    };

    for req in Array::from(&keys_val).iter() {
        let url = Reflect::get(&req, &"url".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
        if let Ok(mp) = match_fn.call1(&cache, &req) {
            if let Ok(res) = JsFuture::from(Promise::from(mp)).await {
                if !res.is_undefined() && !res.is_null() {
                    if url.ends_with("/shared-text") {
                        if let Ok(jf) = Reflect::get(&res, &"json".into()).and_then(|v| v.dyn_into::<Function>()) {
                            if let Ok(jp) = jf.call0(&res) {
                                if let Ok(j) = JsFuture::from(Promise::from(jp)).await {
                                    let get_s = |k: &str| {
                                        Reflect::get(&j, &k.into()).ok().and_then(|v| v.as_string()).unwrap_or_default()
                                    };
                                    let combined = room_pure::format_shared_text(&get_s("title"), &get_s("text"), &get_s("url"));
                                    if let Some(cb) = ON_SHARED_TEXT.with(|c| c.borrow().clone()) {
                                        cb(combined);
                                    }
                                }
                            }
                        }
                    } else if let Ok(bf) = Reflect::get(&res, &"blob".into()).and_then(|v| v.dyn_into::<Function>()) {
                        if let Ok(bp) = bf.call0(&res) {
                            if let Ok(bval) = JsFuture::from(Promise::from(bp)).await {
                                if let Ok(blob) = bval.dyn_into::<Blob>() {
                                    let name = decode_name_header(&res);
                                    let mime = blob.type_();
                                    if let Some(f) = construct_file(&blob, &name, &mime) {
                                        files.push(f);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Ok(dp) = del_fn.call1(&cache, &req) {
            let _ = JsFuture::from(Promise::from(dp)).await;
        }
    }
    if !files.is_empty() {
        toast(
            &format!("{} file dari Bagikan siap. Buat atau gabung ruang, lalu tekan Kirim.", files.len()),
            false,
            6000,
        );
    }
    files
}

/// Baca `#join=KODE` dari URL dan hapus hash-nya, lalu panggil handler gabung otomatis.
pub fn from_hash() {
    let Some(w) = window() else { return };
    let loc = w.location();
    let hash = loc.hash().unwrap_or_default();
    let Some(code) = room_pure::join_hash_code(&hash) else { return };
    let path = loc.pathname().unwrap_or_default();
    let search = loc.search().unwrap_or_default();
    if let Ok(hist) = w.history() {
        let _ = hist.replace_state_with_url(&JsValue::NULL, "", Some(&format!("{path}{search}")));
    }
    if let Some(cb) = ON_JOIN.with(|c| c.borrow().clone()) {
        cb(code);
    }
}

pub fn init(
    on_join: impl Fn(String) + 'static,
    on_shared_text: impl Fn(String) + 'static,
    active_count: impl Fn() -> usize + 'static,
) {
    ON_JOIN.with(|c| *c.borrow_mut() = Some(Rc::new(on_join)));
    ON_SHARED_TEXT.with(|c| *c.borrow_mut() = Some(Rc::new(on_shared_text)));
    ACTIVE_COUNT.with(|c| *c.borrow_mut() = Some(Rc::new(active_count)));

    register_sw();

    if let Some(w) = window() {
        on(&w, "beforeinstallprompt", |e| {
            e.prevent_default();
            INSTALL_EVT.with(|c| *c.borrow_mut() = Some(e.into()));
            refresh_install();
        });
        on(&w, "appinstalled", |_| {
            INSTALL_EVT.with(|c| *c.borrow_mut() = None);
            refresh_install();
            toast("SyncLutio terpasang", false, 2600);
        });
        on(&w, "hashchange", |_| {
            if !storage::has(Area::Session, "room") {
                from_hash();
            }
        });
        on(&w, "beforeunload", |e| {
            let active = ACTIVE_COUNT.with(|c| c.borrow().as_ref().map(|f| f()).unwrap_or(0));
            if active > 0 {
                e.prevent_default();
                let _ = Reflect::set(&e, &"returnValue".into(), &JsValue::from_str(""));
            }
        });
    }
    if let Some(d) = dom::document() {
        on(&d, "visibilitychange", |_| {
            let vis = dom::document()
                .and_then(|doc| Reflect::get(&doc, &"visibilityState".into()).ok())
                .and_then(|v| v.as_string());
            let active = ACTIVE_COUNT.with(|c| c.borrow().as_ref().map(|f| f()).unwrap_or(0));
            if vis.as_deref() == Some("visible") && active > 0 {
                wake(true);
            }
        });
    }

    on_id("btn-install", "click", |_| {
        let has_evt = INSTALL_EVT.with(|c| c.borrow().is_some());
        set_hidden("inst-ios", has_evt || !is_ios());
        set_hidden("inst-go", !has_evt);
        set_text("inst-no", if has_evt { "Nanti saja" } else { "Mengerti" });
        dialogs::open("dlg-install");
    });
    on_id("inst-no", "click", |_| dialogs::close("dlg-install"));
    on_id("inst-go", "click", |_| {
        let Some(evt) = INSTALL_EVT.with(|c| c.borrow_mut().take()) else { return };
        dialogs::close("dlg-install");
        spawn_local(async move {
            if let Ok(prompt_fn) = Reflect::get(&evt, &"prompt".into()).and_then(|v| v.dyn_into::<Function>()) {
                let _ = prompt_fn.call0(&evt);
            }
            let choice = match Reflect::get(&evt, &"userChoice".into()) {
                Ok(v) if !v.is_undefined() && !v.is_null() => JsFuture::from(Promise::from(v)).await.ok(),
                _ => None,
            };
            refresh_install();
            let outcome = choice
                .and_then(|c| Reflect::get(&c, &"outcome".into()).ok())
                .and_then(|v| v.as_string());
            if outcome.as_deref() == Some("dismissed") {
                toast("Pemasangan dibatalkan", false, 2600);
            }
        });
    });

    refresh_install();
}
