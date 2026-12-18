//! Pembuat QR memakai crate `qrcode` (level koreksi M, versi otomatis) dan menggambar satu `<path>`
//! per rangkaian modul gelap, sama dengan makeQR versi JS (margin 2, warna #101216 di atas #fff).
use qrcode::{Color, EcLevel, QrCode};
use wasm_bindgen::JsValue;
use web_sys::Element;

const SVG_NS: &str = "http://www.w3.org/2000/svg";

/// (jumlah modul per sisi, data path) untuk `text`. Rangkaian horizontal modul gelap digabung jadi satu `h`.
pub fn qr_path(text: &str, margin: usize) -> Result<(usize, String), String> {
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M).map_err(|e| e.to_string())?;
    let n = code.width();
    let colors = code.to_colors();
    let dark = |y: usize, x: usize| colors[y * n + x] == Color::Dark;
    let mut d = String::new();
    for y in 0..n {
        let mut x = 0;
        while x < n {
            if !dark(y, x) {
                x += 1;
                continue;
            }
            let mut w = 1;
            while x + w < n && dark(y, x + w) {
                w += 1;
            }
            d.push_str(&format!("M{} {}h{}v1h-{}z", x + margin, y + margin, w, w));
            x += w;
        }
    }
    Ok((n, d))
}

/// Elemen `<svg>` siap pakai (ukuran piksel `size`).
pub fn make_qr(text: &str, size: u32) -> Result<Element, JsValue> {
    let margin = 2usize;
    let (n, d) = qr_path(text, margin).map_err(|e| JsValue::from_str(&e))?;
    let dim = n + margin * 2;
    let doc = web_sys::window().and_then(|w| w.document()).ok_or_else(|| JsValue::from_str("no document"))?;
    let svg = doc.create_element_ns(Some(SVG_NS), "svg")?;
    svg.set_attribute("viewBox", &format!("0 0 {dim} {dim}"))?;
    svg.set_attribute("width", &size.to_string())?;
    svg.set_attribute("height", &size.to_string())?;
    svg.set_attribute("role", "img")?;
    svg.set_attribute("aria-label", "Kode QR untuk bergabung ke ruang")?;
    svg.set_attribute("shape-rendering", "crispEdges")?;
    let bg = doc.create_element_ns(Some(SVG_NS), "rect")?;
    bg.set_attribute("width", &dim.to_string())?;
    bg.set_attribute("height", &dim.to_string())?;
    bg.set_attribute("fill", "#fff")?;
    let p = doc.create_element_ns(Some(SVG_NS), "path")?;
    p.set_attribute("d", &d)?;
    p.set_attribute("fill", "#101216")?;
    svg.append_child(&bg)?;
    svg.append_child(&p)?;
    Ok(svg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typical_join_url_is_version_appropriate() {
        let (n, d) = qr_path("https://engyourbae.github.io/SyncLutio/#join=K7M2XQ", 2).unwrap();
        // URL ~55 byte pada level M: versi 4 (33) sampai 5 (37)
        assert!((29..=41).contains(&n) && (n - 21) % 4 == 0, "n={n}");
        assert!(d.starts_with("M2 2h7v1h-7z"), "finder pattern kiri-atas dimulai di margin: {}", &d[..20]);
    }

    #[test]
    fn finder_patterns_present_in_three_corners() {
        let (n, d) = qr_path("ABC123", 0).unwrap();
        assert_eq!(n, 21);
        // baris 0: finder kiri-atas (x=0..7) dan kanan-atas (x=n-7..n)
        assert!(d.contains("M0 0h7v1h-7z"));
        assert!(d.contains(&format!("M{} 0h7v1h-7z", n - 7)));
        // baris n-7 untuk finder kiri-bawah
        assert!(d.contains(&format!("M0 {}h7v1h-7z", n - 7)));
    }

    #[test]
    fn too_long_is_error_not_panic() {
        assert!(qr_path(&"x".repeat(5000), 2).is_err());
    }
}
