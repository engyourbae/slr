//! Pembantu DOM ringan (padanan $, $$, el, icon, toast, download, copyText di util.js).
//! Semua fungsi mengembalikan Option/Result atau diam-diam tidak melakukan apa-apa; tidak ada unwrap di jalur runtime.
use js_sys::{Function, Reflect};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, Document, Element, Event, EventTarget, HtmlElement, Window};

const SVG_NS: &str = "http://www.w3.org/2000/svg";

pub fn window() -> Option<Window> {
    web_sys::window()
}

pub fn document() -> Option<Document> {
    web_sys::window()?.document()
}

pub fn by_id(id: &str) -> Option<Element> {
    document()?.get_element_by_id(id)
}

pub fn by_id_as<T: JsCast>(id: &str) -> Option<T> {
    by_id(id)?.dyn_into::<T>().ok()
}

pub fn qs(sel: &str) -> Option<Element> {
    document()?.query_selector(sel).ok().flatten()
}

pub fn qsa(sel: &str) -> Vec<Element> {
    let Some(d) = document() else { return vec![] };
    collect(d.query_selector_all(sel).ok())
}

pub fn qsa_in(root: &Element, sel: &str) -> Vec<Element> {
    collect(root.query_selector_all(sel).ok())
}

fn collect(list: Option<web_sys::NodeList>) -> Vec<Element> {
    let Some(list) = list else { return vec![] };
    (0..list.length()).filter_map(|i| list.item(i)).filter_map(|n| n.dyn_into::<Element>().ok()).collect()
}

pub fn set_hidden(id: &str, hidden: bool) {
    if let Some(e) = by_id_as::<HtmlElement>(id) {
        e.set_hidden(hidden);
    }
}

pub fn set_text(id: &str, text: &str) {
    if let Some(e) = by_id(id) {
        e.set_text_content(Some(text));
    }
}

pub fn set_class(id: &str, class: &str) {
    if let Some(e) = by_id(id) {
        e.set_class_name(class);
    }
}

pub fn toggle_class(el: &Element, class: &str, on: bool) {
    let _ = el.class_list().toggle_with_force(class, on);
}

/// Pasang listener yang hidup selama aplikasi berjalan (closure sengaja dilepas dengan `forget`).
/// Untuk elemen dinamis yang sering dibuat/dihapus pakai `on_scoped`.
pub fn on(target: &EventTarget, ev: &str, f: impl FnMut(Event) + 'static) {
    let cb = Closure::<dyn FnMut(Event)>::new(f);
    let _ = target.add_event_listener_with_callback(ev, cb.as_ref().unchecked_ref());
    cb.forget();
}

pub fn on_id(id: &str, ev: &str, f: impl FnMut(Event) + 'static) {
    if let Some(e) = by_id(id) {
        on(&e, ev, f);
    }
}

/// Listener dengan pelepasan eksplisit: kembalikan `Listener`; saat di-drop listener dicabut.
pub struct Listener {
    target: EventTarget,
    ev: String,
    cb: Closure<dyn FnMut(Event)>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.target.remove_event_listener_with_callback(&self.ev, self.cb.as_ref().unchecked_ref());
    }
}

pub fn on_scoped(target: &EventTarget, ev: &str, f: impl FnMut(Event) + 'static) -> Listener {
    let cb = Closure::<dyn FnMut(Event)>::new(f);
    let _ = target.add_event_listener_with_callback(ev, cb.as_ref().unchecked_ref());
    Listener { target: target.clone(), ev: ev.to_string(), cb }
}

pub fn create(tag: &str) -> Option<Element> {
    document()?.create_element(tag).ok()
}

pub fn create_with(tag: &str, class: &str, text: Option<&str>) -> Option<Element> {
    let e = create(tag)?;
    if !class.is_empty() {
        e.set_class_name(class);
    }
    if let Some(t) = text {
        e.set_text_content(Some(t));
    }
    Some(e)
}

/// `<svg class="i [cls]"><use href="#i-NAME"/></svg>` dari sprite di index.html.
pub fn icon(name: &str, cls: &str) -> Option<Element> {
    let d = document()?;
    let s = d.create_element_ns(Some(SVG_NS), "svg").ok()?;
    s.set_attribute("class", format!("i {cls}").trim_end()).ok()?;
    s.set_attribute("aria-hidden", "true").ok()?;
    let u = d.create_element_ns(Some(SVG_NS), "use").ok()?;
    u.set_attribute("href", &format!("#i-{name}")).ok()?;
    s.append_child(&u).ok()?;
    Some(s)
}

pub fn replace_children(parent: &Element, kids: &[Element]) {
    parent.set_text_content(None);
    for k in kids {
        let _ = parent.append_child(k);
    }
}

pub fn scroll_top() {
    if let Some(w) = window() {
        w.scroll_to_with_x_and_y(0.0, 0.0);
    }
}

/* ---------- toast di tengah layar, maksimal 3 ---------- */

pub fn toast(msg: &str, bad: bool, ms: i32) {
    let (Some(box_), Some(t)) = (by_id("toasts"), create_with("div", if bad { "toast bad" } else { "toast" }, None)) else { return };
    while box_.child_element_count() >= 3 {
        match box_.first_element_child() {
            Some(c) => c.remove(),
            None => break,
        }
    }
    if let Some(i) = icon(if bad { "alert" } else { "check" }, "") {
        let _ = t.append_child(&i);
    }
    if let Some(s) = create_with("span", "", Some(msg)) {
        let _ = t.append_child(&s);
    }
    let _ = box_.append_child(&t);
    super::timer::after_ms(ms, move || {
        let _ = t.class_list().add_1("out");
        super::timer::after_ms(230, move || t.remove());
    });
}

pub fn toast_ok(msg: &str) {
    toast(msg, false, 2600);
}

pub fn toast_bad(msg: &str) {
    toast(msg, true, 2600);
}

/* ---------- unduh, salin ---------- */

/// Unduh Blob lewat tautan sementara; URL dicabut setelah 60 detik.
pub fn download(blob: &Blob, name: &str) {
    let (Some(d), Ok(url)) = (document(), web_sys::Url::create_object_url_with_blob(blob)) else { return };
    let Some(a) = d.create_element("a").ok().and_then(|e| e.dyn_into::<web_sys::HtmlAnchorElement>().ok()) else { return };
    a.set_href(&url);
    a.set_download(name);
    a.set_rel("noopener");
    if let Some(b) = d.body() {
        let _ = b.append_child(&a);
        a.click();
        a.remove();
    }
    super::timer::after_ms(60_000, move || {
        let _ = web_sys::Url::revoke_object_url(&url);
    });
}

/// Salin teks: Clipboard API, lalu cadangan textarea + execCommand (lewat Reflect agar tidak butuh fitur web-sys tak stabil).
pub async fn copy_text(text: &str) -> bool {
    if let Some(w) = window() {
        let nav: JsValue = w.navigator().into();
        if let Ok(clip) = Reflect::get(&nav, &"clipboard".into()) {
            if !clip.is_undefined() && !clip.is_null() {
                if let Ok(f) = Reflect::get(&clip, &"writeText".into()).and_then(|f| f.dyn_into::<Function>()) {
                    if let Ok(p) = f.call1(&clip, &JsValue::from_str(text)) {
                        if JsFuture::from(js_sys::Promise::from(p)).await.is_ok() {
                            return true;
                        }
                    }
                }
            }
        }
    }
    let Some(d) = document() else { return false };
    let Some(t) = d.create_element("textarea").ok().and_then(|e| e.dyn_into::<web_sys::HtmlTextAreaElement>().ok()) else { return false };
    t.set_class_name("clip-copy");
    let _ = t.set_attribute("aria-hidden", "true");
    t.set_value(text);
    let Some(b) = d.body() else { return false };
    let _ = b.append_child(&t);
    t.select();
    let ok = Reflect::get(&d, &"execCommand".into())
        .ok()
        .and_then(|f| f.dyn_into::<Function>().ok())
        .and_then(|f| f.call1(&d, &JsValue::from_str("copy")).ok())
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    t.remove();
    ok
}

/// `navigator.share` tersedia?
pub fn can_share() -> bool {
    window()
        .map(|w| Reflect::has(&w.navigator(), &"share".into()).unwrap_or(false))
        .unwrap_or(false)
}

/// Panggil `navigator.share({title,text,url})`; galat/pembatalan diabaikan.
pub async fn share(title: &str, text: &str, url: &str) {
    let Some(w) = window() else { return };
    let nav: JsValue = w.navigator().into();
    let o = js_sys::Object::new();
    for (k, v) in [("title", title), ("text", text), ("url", url)] {
        let _ = Reflect::set(&o, &k.into(), &v.into());
    }
    if let Ok(f) = Reflect::get(&nav, &"share".into()).and_then(|f| f.dyn_into::<Function>()) {
        if let Ok(p) = f.call1(&nav, &o) {
            let _ = JsFuture::from(js_sys::Promise::from(p)).await;
        }
    }
}

/// Hapus Cache Storage bernama `name` (mis. "synclutio-share"); diam bila CacheStorage tidak ada.
pub async fn delete_cache(name: &str) {
    let Some(w) = window() else { return };
    let w: JsValue = w.into();
    let Ok(caches) = Reflect::get(&w, &"caches".into()) else { return };
    if caches.is_undefined() || caches.is_null() {
        return;
    }
    if let Ok(f) = Reflect::get(&caches, &"delete".into()).and_then(|f| f.dyn_into::<Function>()) {
        if let Ok(p) = f.call1(&caches, &JsValue::from_str(name)) {
            let _ = JsFuture::from(js_sys::Promise::from(p)).await;
        }
    }
}
