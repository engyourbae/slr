//! SAS: kode verifikasi 6 digit dari sidik jari sertifikat DTLS lokal + remote (padanan `sasOf` di js/rtc.js).
//! Kedua layar harus menampilkan angka sama; server perkenalan yang menyusup akan membuat angkanya beda.
//! Pecahan murni (`fingerprint`, `sas_input`, `sas_from_digest`) dites native dan diferensial terhadap kode JS asli;
//! hanya `sas_of` yang menyentuh browser (SubtleCrypto + RTCPeerConnection).
use super::{SAS_GAP_MS, SAS_TRIES};
use crate::util::timer::sleep;
use js_sys::Uint8Array;
use wasm_bindgen_futures::JsFuture;
use web_sys::RtcPeerConnection;

const KEY: &str = "a=fingerprint:";

/// Padanan `/a=fingerprint:\S+\s+([0-9A-Fa-f:]+)/.exec(sdp)?.[1]?.toUpperCase()` (kemunculan pertama yang cocok).
pub fn fingerprint(sdp: &str) -> Option<String> {
    let mut from = 0usize;
    while let Some(i) = sdp[from..].find(KEY) {
        let start = from + i + KEY.len();
        let rest = &sdp[start..];
        // \S+ (minimal 1)
        let algo_len: usize = rest.chars().take_while(|c| !is_js_space(*c)).map(char::len_utf8).sum();
        if algo_len > 0 {
            let after = &rest[algo_len..];
            // \s+ (minimal 1)
            let ws_len: usize = after.chars().take_while(|c| is_js_space(*c)).map(char::len_utf8).sum();
            if ws_len > 0 {
                let hex = &after[ws_len..];
                let n: usize = hex.chars().take_while(|c| c.is_ascii_hexdigit() || *c == ':').map(char::len_utf8).sum();
                if n > 0 {
                    return Some(hex[..n].to_ascii_uppercase());
                }
            }
        }
        from = start;
    }
    None
}

/// `\s` JS: spasi unicode + BOM.
fn is_js_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// Teks yang di-hash: `x|y` dengan `[x, y] = [a, b].sort()` (urut kode unit; fingerprint ASCII, jadi urut byte sama).
pub fn sas_input(a: &str, b: &str) -> String {
    let (x, y) = if a <= b { (a, b) } else { (b, a) };
    format!("{x}|{y}")
}

/// `n = ((h[0]<<16)|(h[1]<<8)|h[2]) % 1_000_000` lalu `ddd ddd`. None bila digest < 3 byte.
pub fn sas_from_digest(h: &[u8]) -> Option<String> {
    if h.len() < 3 {
        return None;
    }
    let n = ((u32::from(h[0]) << 16) | (u32::from(h[1]) << 8) | u32::from(h[2])) % 1_000_000;
    let s = format!("{n:06}");
    Some(format!("{} {}", &s[..3], &s[3..]))
}

/// SAS dari dua fingerprint (async: SubtleCrypto SHA-256).
pub async fn sas_from_fingerprints(a: &str, b: &str) -> Option<String> {
    let subtle = web_sys::window()?.crypto().ok()?.subtle();
    let mut data = sas_input(a, b).into_bytes();
    let p = subtle.digest_with_str_and_u8_array("SHA-256", &mut data).ok()?;
    let buf = JsFuture::from(p).await.ok()?;
    sas_from_digest(&Uint8Array::new(&buf).to_vec())
}

/// Coba hingga 8x (jeda 250 ms) sampai kedua deskripsi SDP punya fingerprint. None bila tidak pernah tersedia.
pub async fn sas_of(pc: &RtcPeerConnection) -> Option<String> {
    for _ in 0..SAS_TRIES {
        let a = pc.local_description().and_then(|d| fingerprint(&d.sdp()));
        let b = pc.remote_description().and_then(|d| fingerprint(&d.sdp()));
        if let (Some(a), Some(b)) = (a, b) {
            return sas_from_fingerprints(&a, &b).await;
        }
        sleep(SAS_GAP_MS).await;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const FP1: &str = "AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99";

    #[test]
    fn fingerprint_basic() {
        let sdp = format!("v=0\r\na=group:BUNDLE 0\r\na=fingerprint:sha-256 {FP1}\r\na=setup:actpass\r\n");
        assert_eq!(fingerprint(&sdp).as_deref(), Some(FP1));
    }

    #[test]
    fn fingerprint_uppercases_and_takes_first() {
        let sdp = "a=fingerprint:sha-256 ab:cd:ef\r\na=fingerprint:sha-256 11:22:33\r\n";
        assert_eq!(fingerprint(sdp).as_deref(), Some("AB:CD:EF"));
    }

    #[test]
    fn fingerprint_edge_cases() {
        assert_eq!(fingerprint(""), None);
        assert_eq!(fingerprint("a=fingerprint:"), None);
        assert_eq!(fingerprint("a=fingerprint:sha-256"), None); // tanpa \s+ dan hex
        assert_eq!(fingerprint("a=fingerprint:sha-256 \r\n"), None); // spasi tetapi tanpa hex
        assert_eq!(fingerprint("a=fingerprint:sha-256 zz"), None); // bukan hex
        // kuirk regex JS (dipertahankan, dibuktikan oleh tes diferensial): "x", spasi, lalu 'a' dari baris berikut lolos [0-9A-Fa-f:]+
        assert_eq!(fingerprint("a=fingerprint:x\r\na=fingerprint:sha-1 0a:0b").as_deref(), Some("A"));
        // kemunculan pertama gagal total (tanpa hex sesudah spasi), kedua sah: pencarian lanjut
        assert_eq!(fingerprint("a=fingerprint:x \r\nZ a=fingerprint:sha-1 0a:0b").as_deref(), Some("0A:0B"));
        // berhenti di karakter non-hex
        assert_eq!(fingerprint("a=fingerprint:sha-256 ab:cdXYZ").as_deref(), Some("AB:CD"));
        // hex tanpa titik dua juga lolos regex
        assert_eq!(fingerprint("a=fingerprint:sha-256 abcdef").as_deref(), Some("ABCDEF"));
    }

    #[test]
    fn sas_input_sorts() {
        assert_eq!(sas_input("B", "A"), "A|B");
        assert_eq!(sas_input("A", "B"), "A|B");
        assert_eq!(sas_input("A", "A"), "A|A");
        // simetris: kedua ujung menghitung teks yang sama
        assert_eq!(sas_input(FP1, "00:11"), sas_input("00:11", FP1));
    }

    #[test]
    fn sas_format() {
        assert_eq!(sas_from_digest(&[0, 0, 0]).as_deref(), Some("000 000"));
        assert_eq!(sas_from_digest(&[0, 0, 7]).as_deref(), Some("000 007"));
        assert_eq!(sas_from_digest(&[0xff, 0xff, 0xff, 9, 9]).as_deref(), Some("777 215")); // 16777215 % 1e6 = 777215
        assert_eq!(sas_from_digest(&[0x0f, 0x42, 0x40]).as_deref(), Some("000 000")); // tepat 1.000.000
        assert_eq!(sas_from_digest(&[1, 2]), None);
    }
}
