//! Format ukuran dan jam (port formatBytes / formatClock).

/// Padanan `formatBytes`: B, KB, MB, GB, TB dengan 0/1/2 desimal sesuai besar angka.
pub fn format_bytes(n: f64) -> String {
    if !n.is_finite() || n < 0.0 {
        return "–".to_string();
    }
    if n < 1024.0 {
        return format!("{n} B"); // Display f64 = representasi terpendek, sama dengan `n + ' B'` di JS
    }
    const U: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut v = n;
    let mut i: i32 = -1;
    loop {
        v /= 1024.0;
        i += 1;
        if !(v >= 1024.0 && (i as usize) < U.len() - 1) {
            break;
        }
    }
    let s = if v >= 100.0 {
        format!("{v:.0}")
    } else if v >= 10.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    };
    format!("{s} {}", U[i as usize])
}

/// "HH:MM" (24 jam, titik dua) dari jam lokal; sama dengan `toLocaleTimeString('id-ID')` + ganti '.' jadi ':'.
pub fn clock_hhmm(hours: u32, minutes: u32) -> String {
    format!("{hours:02}:{minutes:02}")
}

pub fn format_clock(ts_ms: f64) -> String {
    let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ts_ms));
    clock_hhmm(d.get_hours(), d.get_minutes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_match_js() {
        assert_eq!(format_bytes(0.0), "0 B");
        assert_eq!(format_bytes(1023.0), "1023 B");
        assert_eq!(format_bytes(1024.0), "1.00 KB");
        assert_eq!(format_bytes(1536.0), "1.50 KB");
        assert_eq!(format_bytes(10.0 * 1024.0), "10.0 KB");
        assert_eq!(format_bytes(100.0 * 1024.0), "100 KB");
        assert_eq!(format_bytes(25.0 * 1024.0 * 1024.0), "25.0 MB");
        assert_eq!(format_bytes(f64::NAN), "–");
        assert_eq!(format_bytes(-1.0), "–");
        assert_eq!(format_bytes(1024f64.powi(4) * 2048.0), "2048 TB");
    }

    #[test]
    fn clock_pads() {
        assert_eq!(clock_hhmm(7, 5), "07:05");
        assert_eq!(clock_hhmm(23, 59), "23:59");
    }
}
