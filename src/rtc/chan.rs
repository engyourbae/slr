//! Backpressure DataChannel (padanan `drain` di js/rtc.js): jangan menumpuk byte di buffer kirim.
use crate::util::dom::window;
use js_sys::Function;
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{EventTarget, RtcDataChannel};

use super::once::Once;

/// Mulai menunggu bila `bufferedAmount` melebihi 1 MiB.
pub const HIGH: u32 = 1 << 20;
/// `bufferedAmountLowThreshold` = 256 KiB.
pub const LOW: u32 = 256 * 1024;
/// Jangan menunggu lebih dari 1,5 detik (kanal bisa macet tanpa event).
pub const TIMEOUT_MS: i32 = 1_500;

pub fn needs_drain(buffered: u32) -> bool {
    buffered > HIGH
}

/// Tunggu sampai buffer turun (`bufferedamountlow`), kanal tertutup (`close`), atau 1,5 dtk berlalu.
pub async fn drain(dc: &RtcDataChannel) {
    if !needs_drain(dc.buffered_amount()) {
        return;
    }
    dc.set_buffered_amount_low_threshold(LOW);
    let once = Once::new();
    let o = once.clone();
    let done = Closure::<dyn FnMut()>::new(move || o.resolve(&JsValue::UNDEFINED));
    let f: &Function = done.as_ref().unchecked_ref();
    let target: &EventTarget = dc.as_ref();
    let _ = target.add_event_listener_with_callback("bufferedamountlow", f);
    let _ = target.add_event_listener_with_callback("close", f);
    let timer = window().and_then(|w| w.set_timeout_with_callback_and_timeout_and_arguments_0(f, TIMEOUT_MS).ok());
    let _ = once.wait().await;
    if let (Some(w), Some(t)) = (window(), timer) {
        w.clear_timeout_with_handle(t);
    }
    let _ = target.remove_event_listener_with_callback("bufferedamountlow", f);
    let _ = target.remove_event_listener_with_callback("close", f);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds() {
        assert!(!needs_drain(0));
        assert!(!needs_drain(HIGH)); // tepat 1 MiB: belum menunggu (JS: `<= high` langsung lanjut)
        assert!(needs_drain(HIGH + 1));
        assert_eq!(LOW, 262_144);
    }
}
