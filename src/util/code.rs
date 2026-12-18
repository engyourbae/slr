//! Kode ruang 6 karakter (port genCode / normCode). Alfabet tanpa 0/O/1/I agar tidak ambigu.
pub const ALPHA: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Dari 6 byte acak: tiap byte diambil 5 bit terendah (alfabet tepat 32 huruf, tanpa bias).
pub fn code_from_bytes(bytes: &[u8; 6]) -> String {
    let a = ALPHA.as_bytes();
    bytes.iter().map(|b| a[(b & 31) as usize] as char).collect()
}

pub fn gen_code() -> Result<String, wasm_bindgen::JsValue> {
    let v = crate::util::rand::random_bytes(6)?;
    let mut a = [0u8; 6];
    a.copy_from_slice(&v);
    Ok(code_from_bytes(&a))
}

/// Huruf besar, buang karakter di luar alfabet, potong 6.
pub fn norm_code(s: &str) -> String {
    s.to_uppercase().chars().filter(|c| ALPHA.contains(*c)).take(6).collect()
}

/// Ambil kode dari hasil scan: URL `...#join=ABC123` atau kode polos 6 karakter.
pub fn code_from_scan(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find("join=") {
        let s = from + i + 5;
        let cand: String = text[s..].chars().take(6).collect();
        if cand.chars().count() == 6 && cand.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Some(cand.to_uppercase());
        }
        from = s;
    }
    let t = text.trim();
    (t.chars().count() == 6 && t.chars().all(|c| c.is_ascii_alphanumeric())).then(|| t.to_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alphabet_is_32() {
        assert_eq!(ALPHA.len(), 32);
        assert!(!ALPHA.contains(['0', 'O', '1', 'I']));
    }

    #[test]
    fn from_bytes() {
        assert_eq!(code_from_bytes(&[0, 1, 2, 31, 32, 255]), "ABC9A9");
    }

    #[test]
    fn norm() {
        assert_eq!(norm_code("ab-c d2e3fzz"), "ABCD2E");
        assert_eq!(norm_code("o0il1"), "L");
        assert_eq!(norm_code(""), "");
    }

    #[test]
    fn scan() {
        assert_eq!(code_from_scan("https://x.github.io/SyncLutio/#join=abc234").as_deref(), Some("ABC234"));
        assert_eq!(code_from_scan(" k7m2xq ").as_deref(), Some("K7M2XQ"));
        assert_eq!(code_from_scan("https://example.com"), None);
        assert_eq!(code_from_scan("join=abc"), None);
    }
}
