//! SyncLutio dalam Rust/WASM (Leptos CSR). Bagian 1: scaffold, shell UI 1:1, util/tema/penyimpanan,
//! IndexedDB, ZIP, QR. Bagian 2 (bertahap 4A..): `rtc` = pesan, SAS, stats, snapshot, state transfer, PeerJS, backpressure;
//! menyusul Room, ruang/transfer, resume/keluar, PWA.
pub mod config;
pub mod qr;
pub mod rtc;
pub mod store;
pub mod ui;
pub mod util;
pub mod zip;

use wasm_bindgen::prelude::*;

/// Dilewati pada build `selftest` agar halaman uji tidak memasang UI.
#[cfg(not(feature = "selftest"))]
#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    ui::mount();
}
