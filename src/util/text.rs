//! Sanitasi nama (port cleanName / cleanLabel). Panjang dihitung dalam unit UTF-16 seperti JS.

fn is_js_ws(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn utf16_slice(s: &str, from: usize, to: usize) -> String {
    let u: Vec<u16> = s.encode_utf16().collect();
    let to = to.min(u.len());
    let from = from.min(to);
    String::from_utf16_lossy(&u[from..to])
}

/// Nama file masuk yang aman: karakter kontrol dan `<>:"/\|?*` diganti `_` (satu `_` per rangkaian),
/// titik/spasi di awal dibuang, maksimum 180 unit UTF-16 dengan ekstensi (<=12) dipertahankan.
pub fn clean_name(input: &str, fallback: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_run = false;
    for c in input.chars() {
        let bad = (c as u32) <= 0x1f || c == '\u{7f}' || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*');
        if bad {
            if !in_run {
                out.push('_');
                in_run = true;
            }
        } else {
            in_run = false;
            out.push(c);
        }
    }
    let mut n: String = out.trim_start_matches(|c: char| c == '.' || is_js_ws(c)).trim_matches(is_js_ws).to_string();
    if utf16_len(&n) > 180 {
        let dot = n.encode_utf16().collect::<Vec<u16>>().iter().rposition(|&u| u == b'.' as u16);
        let len = utf16_len(&n);
        let ext = match dot {
            Some(d) if d > 0 && len - d <= 12 => utf16_slice(&n, d, len),
            _ => String::new(),
        };
        n = utf16_slice(&n, 0, 180 - utf16_len(&ext)) + &ext;
    }
    if n.is_empty() {
        fallback.to_string()
    } else {
        n
    }
}

/// Nama perangkat yang ditampilkan: tanpa karakter kontrol dan `<>`, maks 32 unit UTF-16.
pub fn clean_label(input: &str, fallback: &str) -> String {
    let s: String = input.chars().filter(|&c| !((c as u32) <= 0x1f || c == '\u{7f}' || c == '<' || c == '>')).collect();
    let s = s.trim_matches(is_js_ws);
    let s = utf16_slice(s, 0, 32);
    if s.is_empty() {
        fallback.to_string()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_basic() {
        assert_eq!(clean_name("foto.jpg", "file"), "foto.jpg");
        assert_eq!(clean_name("../../etc/passwd", "file"), "_.._etc_passwd");
        assert_eq!(clean_name("a<b>c:d", "file"), "a_b_c_d");
        assert_eq!(clean_name("a<>:b", "file"), "a_b");
        assert_eq!(clean_name("...hidden", "file"), "hidden");
        assert_eq!(clean_name("   ", "file"), "file");
        assert_eq!(clean_name("", "file"), "file");
        assert_eq!(clean_name("a\u{0}b\u{1f}c", "file"), "a_b_c");
    }

    #[test]
    fn name_long_keeps_ext() {
        let long = format!("{}.mp4", "x".repeat(300));
        let c = clean_name(&long, "file");
        assert_eq!(c.encode_utf16().count(), 180);
        assert!(c.ends_with(".mp4"));
        let noext = "y".repeat(300);
        assert_eq!(clean_name(&noext, "file").len(), 180);
    }

    #[test]
    fn label() {
        assert_eq!(clean_label("  Tablet <Budi>  ", "Perangkat"), "Tablet Budi");
        assert_eq!(clean_label("<>", "Perangkat"), "Perangkat");
        assert_eq!(clean_label(&"a".repeat(50), "P").len(), 32);
    }
}
