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
