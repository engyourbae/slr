//! Pemindai QR dari kamera: `BarcodeDetector` bila ada, cadangan `jsQR` (static/js/vendor/jsqr.js, lewat extern).
use crate::util::code::code_from_scan;
use js_sys::{Array, Function, Object, Reflect, Uint8ClampedArray};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, HtmlVideoElement, MediaStream, MediaStreamConstraints, MediaStreamTrack};

#[wasm_bindgen]
extern "C" {
    /// Global `jsQR(data, width, height, options)` dari jsqr.js; mengembalikan `{data: string, ...}` atau null.
    #[wasm_bindgen(js_name = jsQR, catch)]
    fn js_qr(data: &Uint8ClampedArray, width: u32, height: u32, opts: &JsValue) -> Result<JsValue, JsValue>;
}

struct Inner {
    video: HtmlVideoElement,
    on: Cell<bool>,
    busy: Cell<bool>,
    last: Cell<f64>,
    stream: RefCell<Option<MediaStream>>,
    canvas: HtmlCanvasElement,
    ctx: Option<CanvasRenderingContext2d>,
    detector: Option<JsValue>,
    on_code: RefCell<Option<Box<dyn FnMut(String)>>>,
}

#[derive(Clone)]
pub struct Scanner(Rc<Inner>);

fn make_detector() -> Option<JsValue> {
    let w: JsValue = web_sys::window()?.into();
    let ctor = Reflect::get(&w, &"BarcodeDetector".into()).ok()?.dyn_into::<Function>().ok()?;
    let opts = Object::new();
    Reflect::set(&opts, &"formats".into(), &Array::of1(&"qr_code".into())).ok()?;
    Reflect::construct(&ctor, &Array::of1(&opts)).ok()
}

fn obj(pairs: &[(&str, JsValue)]) -> Object {
    let o = Object::new();
    for (k, v) in pairs {
        let _ = Reflect::set(&o, &JsValue::from_str(k), v);
    }
    o
}

impl Scanner {
    /// `on_code` dipanggil sekali dengan kode ruang 6 karakter lalu pemindai berhenti sendiri.
    pub fn new(video: HtmlVideoElement, on_code: impl FnMut(String) + 'static) -> Result<Scanner, JsValue> {
        let doc = web_sys::window().and_then(|w| w.document()).ok_or_else(|| JsValue::from_str("no document"))?;
        let canvas: HtmlCanvasElement = doc.create_element("canvas")?.dyn_into()?;
        let ctx = canvas
            .get_context_with_context_options("2d", &obj(&[("willReadFrequently", true.into())]))
            .ok()
            .flatten()
            .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok());
        Ok(Scanner(Rc::new(Inner {
            video,
            on: Cell::new(false),
            busy: Cell::new(false),
            last: Cell::new(0.0),
            stream: RefCell::new(None),
            canvas,
            ctx,
            detector: make_detector(),
            on_code: RefCell::new(Some(Box::new(on_code))),
        })))
    }

    /// Minta kamera belakang dan mulai memindai. Err("nocam") bila tidak ada kamera; selain itu galat asli
    /// getUserMedia (mis. `NotAllowedError`) supaya UI bisa memberi pesan yang tepat.
    pub async fn start(&self) -> Result<(), JsValue> {
        let md = web_sys::window()
            .ok_or_else(|| JsValue::from_str("nocam"))?
            .navigator()
            .media_devices()
            .map_err(|_| JsValue::from_str("nocam"))?;
        let video = obj(&[
            ("facingMode", obj(&[("ideal", "environment".into())]).into()),
            ("width", obj(&[("ideal", 1280.into())]).into()),
        ]);
        let c = MediaStreamConstraints::new();
        c.set_video(&video);
        c.set_audio(&JsValue::FALSE);
        let stream: MediaStream = JsFuture::from(md.get_user_media_with_constraints(&c)?).await?.dyn_into()?;
        self.0.video.set_src_object(Some(&stream));
        let _ = self.0.video.set_attribute("playsinline", "");
        *self.0.stream.borrow_mut() = Some(stream);
        JsFuture::from(self.0.video.play()?).await?;
        self.0.on.set(true);
        Self::run(self.0.clone());
        Ok(())
    }

    pub fn stop(&self) {
        self.0.on.set(false);
        if let Some(s) = self.0.stream.borrow_mut().take() {
            for t in s.get_tracks().iter() {
                if let Ok(t) = t.dyn_into::<MediaStreamTrack>() {
                    t.stop();
                }
            }
        }
        self.0.video.set_src_object(None);
    }

    fn run(inner: Rc<Inner>) {
        let slot: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
        let slot2 = slot.clone();
        let step = Closure::<dyn FnMut(f64)>::new(move |t: f64| {
            if !inner.on.get() {
                slot2.borrow_mut().take();
                return;
            }
            if t - inner.last.get() > 140.0 && inner.video.ready_state() >= 2 && !inner.busy.get() {
                inner.last.set(t);
                inner.busy.set(true);
                let i2 = inner.clone();
                spawn_local(async move {
                    let found = i2.scan_frame().await;
                    i2.busy.set(false);
                    if let Some(code) = found {
                        if i2.on.get() {
                            Scanner(i2.clone()).stop();
                            if let Some(mut f) = i2.on_code.borrow_mut().take() {
                                f(code);
                            }
                        }
                    }
                });
            }
            if let (Some(w), Some(c)) = (web_sys::window(), slot2.borrow().as_ref()) {
                let _ = w.request_animation_frame(c.as_ref().unchecked_ref());
            }
        });
        if let Some(w) = web_sys::window() {
            let _ = w.request_animation_frame(step.as_ref().unchecked_ref());
        }
        *slot.borrow_mut() = Some(step);
    }
}

impl Inner {
    async fn scan_frame(&self) -> Option<String> {
        let text = match &self.detector {
            Some(det) => self.detect_native(det).await,
            None => self.detect_jsqr(),
        }?;
        code_from_scan(&text)
    }

    async fn detect_native(&self, det: &JsValue) -> Option<String> {
        let f = Reflect::get(det, &"detect".into()).ok()?.dyn_into::<Function>().ok()?;
        let p = f.call1(det, &self.video).ok()?;
        let res = JsFuture::from(js_sys::Promise::from(p)).await.ok()?;
        let first = Array::from(&res).get(0);
        Reflect::get(&first, &"rawValue".into()).ok()?.as_string()
    }

    fn detect_jsqr(&self) -> Option<String> {
        let ctx = self.ctx.as_ref()?;
        let (w, h) = (self.video.video_width() as f64, self.video.video_height() as f64);
        if w < 1.0 || h < 1.0 {
            return None;
        }
        let s = (640.0 / w.max(h)).min(1.0);
        let (cw, ch) = ((w * s).round() as u32, (h * s).round() as u32);
        self.canvas.set_width(cw);
        self.canvas.set_height(ch);
        ctx.draw_image_with_html_video_element_and_dw_and_dh(&self.video, 0.0, 0.0, cw as f64, ch as f64).ok()?;
        let img = ctx.get_image_data(0.0, 0.0, cw as f64, ch as f64).ok()?;
        let data = Uint8ClampedArray::from(&img.data()[..]);
        let opts = obj(&[("inversionAttempts", "dontInvert".into())]);
        let r = js_qr(&data, cw, ch, &opts).ok()?;
        if r.is_null() || r.is_undefined() {
            return None;
        }
        Reflect::get(&r, &"data".into()).ok()?.as_string()
    }
}
