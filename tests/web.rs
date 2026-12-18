//! Tes browser (wasm-bindgen-test). Jalankan: `wasm-pack test --headless --chrome` atau
//! `cargo test --target wasm32-unknown-unknown` dengan wasm-bindgen-test-runner. STATUS: ditulis, BELUM dijalankan
//! di lingkungan pembuatan (tidak ada browser di sana); jalankan sebelum mengandalkannya.
#![cfg(target_arch = "wasm32")]
use js_sys::{Array, Uint8Array};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::*;
use synclutio::store::{self, Meta};
use synclutio::util::dom::by_id;
use synclutio::zip;

wasm_bindgen_test_configure!(run_in_browser);

/// Semua id di index.html lama harus ada di DOM hasil Rust (kecuali #intro yang milik index.html statis).
const IDS: &[&str] = &[
    "acc-home",
    "acc-qr",
    "aman",
    "ask-name",
    "ask-no",
    "ask-sas",
    "ask-yes",
    "btn-clear",
    "btn-copylink",
    "btn-host",
    "btn-install",
    "btn-leave-top",
    "btn-scan",
    "btn-settings",
    "btn-share",
    "btn-wait-cancel",
    "btn-wait-retry",
    "btn-zip",
    "code",
    "code-tiles",
    "dev-count",
    "dev-empty",
    "dev-verify",
    "devices",
    "dlg-ask",
    "dlg-install",
    "dlg-leave",
    "dlg-prev",
    "dlg-scan",
    "dlg-set",
    "drop",
    "empty",
    "foot-safe",
    "in-cam",
    "in-files",
    "in-media",
    "inst-go",
    "inst-ios",
    "inst-no",
    "item-count",
    "items",
    "join-form",
    "lv-cancel",
    "lv-dl",
    "lv-go",
    "lv-go-t",
    "lv-list",
    "lv-n",
    "lv-text",
    "lv-warn",
    "main",
    "p-1",
    "p-2",
    "p-3",
    "p-4",
    "p-5",
    "pane-host",
    "pane-join",
    "pick-cam",
    "pick-files",
    "pick-media",
    "pill",
    "prev-dl",
    "prev-l",
    "prev-meta",
    "prev-name",
    "prev-pos",
    "prev-r",
    "prev-stage",
    "qr",
    "qr-item",
    "qr-p",
    "scan-msg",
    "scan-video",
    "send-bar",
    "set-approve",
    "set-form",
    "set-name",
    "set-strict",
    "shared-tray",
    "skel",
    "tab-host",
    "tab-join",
    "targets",
    "text-form",
    "text-in",
    "toasts",
    "tray-drop",
    "tray-n",
    "tray-send",
    "ver",
    "ver-p",
    "view-home",
    "view-room",
    "view-wait",
    "wait-label",
    "wait-text",
    "wait-title"
];

fn blob_of(bytes: &[u8]) -> web_sys::Blob {
    let a = Array::new();
    a.push(&Uint8Array::from(bytes));
    web_sys::Blob::new_with_u8_array_sequence(&a).unwrap()
}

async fn bytes_of(b: &web_sys::Blob) -> Vec<u8> {
    let buf = JsFuture::from(b.array_buffer()).await.unwrap();
    Uint8Array::new(&buf).to_vec()
}

#[wasm_bindgen_test]
fn shell_renders_every_legacy_id() {
    synclutio::ui::mount();
    let missing: Vec<&&str> = IDS.iter().filter(|i| by_id(i).is_none()).collect();
    assert!(missing.is_empty(), "id hilang: {missing:?}");
}

#[wasm_bindgen_test]
async fn idb_roundtrip_patch_delete_wipe() {
    store::wipe().await;
    let meta = Meta { id: "p:1".into(), dir: "in".into(), kind: "file".into(), name: "a.bin".into(), size: 3.0, at: 1.0, ..Default::default() };
    store::save(&meta, Some(&blob_of(&[1, 2, 3]))).await.unwrap();
    let t = Meta { id: "p:2".into(), dir: "in".into(), kind: "text".into(), name: "Teks".into(), size: 2.0, at: 2.0, text: Some("hi".into()), ..Default::default() };
    store::save(&t, None).await.unwrap();
    let all = store::load_all().await.unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].meta.id, "p:1");
    assert_eq!(bytes_of(all[0].blob.as_ref().unwrap()).await, vec![1, 2, 3]);
    assert!(all[1].blob.is_none());
    store::idb::patch_saved("p:1", true).await;
    assert!(store::load_all().await.unwrap()[0].meta.saved);
    store::del("p:1").await;
    assert_eq!(store::load_all().await.unwrap().len(), 1);
    store::wipe().await;
    assert!(store::load_all().await.unwrap().is_empty());
    store::wipe().await;
}

#[wasm_bindgen_test]
async fn zip_blob_matches_pure_layout_with_empty_and_5mb() {
    let big: Vec<u8> = (0..5_000_000u32).map(|i| (i.wrapping_mul(2654435761) >> 11) as u8).collect();
    let entries = vec![("kosong.txt".to_string(), blob_of(&[])), ("besar.bin".to_string(), blob_of(&big)), ("kosong.txt".to_string(), blob_of(&[]))];
    let z = zip::build_zip(entries, None).await.unwrap();
    let bytes = bytes_of(&z).await;
    let expect = zip::build_bytes(
        &[("kosong.txt".into(), vec![]), ("besar.bin".into(), big.clone()), ("kosong.txt".into(), vec![])],
        (0, 0),
    )
    .unwrap();
    assert_eq!(bytes.len(), expect.len());
    // CRC besar.bin di local header kedua harus sama dengan CRC murni
    let off = 30 + "kosong.txt".len();
    let crc = u32::from_le_bytes(bytes[off + 14..off + 18].try_into().unwrap());
    assert_eq!(crc, zip::crc32(&big));
}

#[wasm_bindgen_test]
fn qr_svg_has_path() {
    let svg = synclutio::qr::make_qr("https://example.com/#join=ABC234", 210).unwrap();
    assert_eq!(svg.child_element_count(), 2);
    assert!(svg.last_element_child().unwrap().get_attribute("d").unwrap().starts_with('M'));
    let _ = svg.dyn_into::<web_sys::Element>().unwrap();
}
