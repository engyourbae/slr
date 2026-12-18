//! Tema terang (utama) dan gelap. Penerapan PERTAMA terjadi sinkron di <head> oleh static/js/theme.js
//! (sebelum cat pertama, tanpa flash); modul ini hanya mengubah tema saat pengguna memilih di Pengaturan.
use super::storage::{self, Area};

pub const LIGHT: &str = "light";
pub const DARK: &str = "dark";

/// Warna `meta[name=theme-color]` per tema.
pub fn theme_color(t: &str) -> &'static str {
    if t == DARK { "#0a0c0f" } else { "#ffffff" }
}

/// Hanya "dark" yang dianggap gelap; selain itu terang.
pub fn normalize(t: &str) -> &'static str {
    if t == DARK { DARK } else { LIGHT }
}

pub fn current() -> &'static str {
    let t = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
        .and_then(|e| e.get_attribute("data-theme"))
        .unwrap_or_default();
    normalize(&t)
}

pub fn apply(t: &str) {
    let t = normalize(t);
    let Some(d) = web_sys::window().and_then(|w| w.document()) else { return };
    if let Some(root) = d.document_element() {
        let _ = root.set_attribute("data-theme", t);
    }
    if let Ok(Some(m)) = d.query_selector("meta[name=\"theme-color\"]") {
        let _ = m.set_attribute("content", theme_color(t));
    }
}

/// Terapkan lalu simpan ke localStorage (`sl.theme`).
pub fn set(t: &str) {
    let t = normalize(t);
    apply(t);
    storage::set(Area::Local, "theme", &t);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_and_normalize() {
        assert_eq!(theme_color("dark"), "#0a0c0f");
        assert_eq!(theme_color("light"), "#ffffff");
        assert_eq!(theme_color("anything"), "#ffffff");
        assert_eq!(normalize("dark"), "dark");
        assert_eq!(normalize("DARK"), "light");
        assert_eq!(normalize(""), "light");
    }
}
