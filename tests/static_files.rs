//! Pemeriksaan berkas statis terkait signaling (BAGIAN 4A): PeerJS dimuat lewat <script defer> yang lolos CSP,
//! dan service worker menyimpannya untuk offline.
const INDEX: &str = include_str!("../index.html");
const SW: &str = include_str!("../static/sw.js");

#[test]
fn peerjs_is_loaded_via_deferred_same_origin_script() {
    assert!(INDEX.contains(r#"<script src="js/vendor/peerjs.min.js" defer></script>"#));
    // harus dimuat SEBELUM boot.js (module) tidak wajib (defer berjalan berurutan sebelum module), tetapi harus relatif (sub-path GitHub Pages)
    assert!(!INDEX.contains(r#"src="/js/vendor/peerjs"#));
}

#[test]
fn csp_allows_broker_but_no_inline_script() {
    let csp = INDEX.lines().find(|l| l.contains("Content-Security-Policy")).expect("CSP meta");
    assert!(csp.contains("connect-src 'self' https://0.peerjs.com wss://0.peerjs.com"));
    assert!(csp.contains("script-src 'self' 'wasm-unsafe-eval'"));
    assert!(!csp.contains("'unsafe-inline'") && !csp.contains("'unsafe-eval'"));
}

#[test]
fn service_worker_precaches_peerjs() {
    assert!(SW.contains("'js/vendor/peerjs.min.js'"));
}

#[test]
fn vendored_peerjs_exposes_global_peer() {
    let js = std::fs::read_to_string("static/js/vendor/peerjs.min.js").expect("peerjs.min.js");
    assert!(js.contains("window.Peer="), "extern wasm-bindgen memakai global `Peer`");
    assert!(js.contains("1.5.5"));
}

const BUILD_SH: &str = include_str!("../scripts/build.sh");
const SWEEP: &str = include_str!("../static/js/sweep.js");
const BOOT: &str = include_str!("../static/js/boot.js");

#[test]
fn service_worker_is_cache_first_and_precaches_sweep_rules() {
    assert!(SW.contains("importScripts('js/sweep.js')"));
    assert!(SW.contains("'js/sweep.js'"), "sweep.js harus ikut di-precache agar SW bisa naik offline");
    assert!(SW.contains("cacheFirst(req, true)") && SW.contains("cacheFirst(req, false)"));
    // jaringan-dulu dengan cache:'no-cache' pada setiap aset adalah penyebab buka aplikasi lambat; tidak boleh kembali
    assert!(!SW.contains("cache: 'no-cache'"));
}

#[test]
fn shared_files_are_stamped_and_swept() {
    assert_eq!(SW.matches("'X-Saved': stamp").count(), 2, "file dan teks titipan sama-sama diberi cap waktu");
    assert!(SW.contains("SLSweep.expired("));
    assert!(SW.contains("e.data === 'sweep'"));
    assert!(SWEEP.contains("24 * 60 * 60 * 1000"));
}

#[test]
fn build_stamps_service_worker_cache_name() {
    assert!(BUILD_SH.contains("sed -i \"s#^const V = .*#const V = 'synclutio-shell-v${APP_VER}-$(date +%s)';#\" dist/sw.js"));
}

#[test]
fn jsqr_is_lazy_loaded_not_a_startup_script() {
    assert!(!INDEX.contains("js/vendor/jsqr.js"), "jsQR hanya cadangan pemindai; jangan dimuat saat start");
    assert!(BOOT.contains("js/vendor/jsqr.js") && BOOT.contains("requestIdleCallback"));
    assert!(SW.contains("'js/vendor/jsqr.js'"), "tetap di-precache untuk offline");
}

const ROOM_UI: &str = include_str!("../src/ui/room.rs");
const SHELL_UI: &str = include_str!("../src/ui/shell.rs");

#[test]
fn csp_lets_the_browser_pdf_viewer_run_inside_blob_iframes() {
    assert!(INDEX.contains("frame-src blob: chrome-extension:"));
    assert!(INDEX.contains("object-src blob: chrome-extension:"));
}

#[test]
fn destructive_and_download_actions_use_the_custom_confirm_dialog() {
    assert!(SHELL_UI.contains(r#"id="dlg-confirm""#) && SHELL_UI.contains("<DlgConfirm/>"));
    assert!(!ROOM_UI.contains("confirm_with_message"), "jangan memakai confirm() bawaan browser");
    for title in ["\"Bersihkan riwayat?\"", "\"Hapus dari daftar?\"", "\"Hapus pesan ini?\"", "\"Unduh file ini?\"", "\"Unduh semua file?\""] {
        assert!(ROOM_UI.contains(title), "konfirmasi hilang: {title}");
    }
}
