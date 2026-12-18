//! Deteksi nama perangkat otomatis dan ikon (port guessDeviceName / devIcon).

/// `ua` = navigator.userAgent, `touch_points` = navigator.maxTouchPoints.
/// Tablet: iPad, iPadOS yang menyamar sebagai Mac (Macintosh + sentuh), Android tanpa "Mobile", Tablet/Silk.
pub fn device_name_from(ua: &str, touch_points: i32) -> String {
    let has = |s: &str| ua.contains(s);
    let ipad = has("iPad") || (has("Macintosh") && touch_points > 1);
    let tablet = ipad || (has("Android") && !has("Mobile")) || has("Tablet") || has("Silk");
    let os = if ipad {
        "iPad"
    } else if has("iPhone") {
        "iPhone"
    } else if has("Android") {
        if tablet { "Tablet Android" } else { "Android" }
    } else if has("Windows") {
        "Windows"
    } else if has("CrOS") {
        "Chromebook"
    } else if has("Mac OS") {
        "Mac"
    } else if has("Linux") {
        "Linux"
    } else if tablet {
        "Tablet"
    } else {
        "Perangkat"
    };
    let br = if has("Edg/") {
        "Edge"
    } else if has("OPR/") {
        "Opera"
    } else if has("Firefox/") {
        "Firefox"
    } else if has("SamsungBrowser") {
        "Samsung"
    } else if has("Chrome/") {
        "Chrome"
    } else if has("Safari/") {
        "Safari"
    } else {
        ""
    };
    if br.is_empty() { os.to_string() } else { format!("{os} · {br}") }
}

pub fn guess_device_name() -> String {
    let nav = web_sys::window().map(|w| w.navigator());
    let ua = nav.as_ref().and_then(|n| n.user_agent().ok()).unwrap_or_default();
    let touch = nav.as_ref().map(|n| n.max_touch_points()).unwrap_or(0);
    device_name_from(&ua, touch)
}

fn has_word(hay: &str, word: &str) -> bool {
    let b = hay.as_bytes();
    let w = word.as_bytes();
    let is_w = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    (0..b.len().saturating_sub(w.len() - 1)).any(|i| {
        &b[i..i + w.len()] == w && (i == 0 || !is_w(b[i - 1])) && (i + w.len() == b.len() || !is_w(b[i + w.len()]))
    })
}

/// Ikon perangkat dari namanya: tablet, phone, board (iceboard/panel/IFP/TV), selain itu laptop.
pub fn dev_icon(name: &str) -> &'static str {
    let n = name.to_lowercase();
    if n.contains("ipad") || n.contains("tablet") {
        "tablet"
    } else if n.contains("iphone") || n.contains("android") || n.contains("ponsel") || has_word(&n, "hp") {
        "phone"
    } else if n.contains("board") || n.contains("panel") || n.contains("ifp") || has_word(&n, "tv") {
        "board"
    } else {
        "laptop"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHROME_WIN: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120.0 Safari/537.36";
    const ANDROID_PHONE: &str = "Mozilla/5.0 (Linux; Android 14; SM-S918B) AppleWebKit/537.36 Chrome/120.0 Mobile Safari/537.36";
    const ANDROID_TAB: &str = "Mozilla/5.0 (Linux; Android 13; SM-X700) AppleWebKit/537.36 Chrome/120.0 Safari/537.36";
    const IPADOS: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Version/17.0 Safari/605.1.15";

    #[test]
    fn names() {
        assert_eq!(device_name_from(CHROME_WIN, 0), "Windows · Chrome");
        assert_eq!(device_name_from(ANDROID_PHONE, 5), "Android · Chrome");
        assert_eq!(device_name_from(ANDROID_TAB, 5), "Tablet Android · Chrome");
        assert_eq!(device_name_from(IPADOS, 5), "iPad · Safari");
        assert_eq!(device_name_from(IPADOS, 0), "Mac · Safari");
        assert_eq!(device_name_from("", 0), "Perangkat");
    }

    #[test]
    fn icons() {
        assert_eq!(dev_icon("iPad · Safari"), "tablet");
        assert_eq!(dev_icon("Tablet Android · Chrome"), "tablet");
        assert_eq!(dev_icon("Android · Chrome"), "phone");
        assert_eq!(dev_icon("HP Budi"), "phone");
        assert_eq!(dev_icon("Iceboard Kelas 3"), "board");
        assert_eq!(dev_icon("Windows · Chrome"), "laptop");
        assert_eq!(dev_icon("Chp"), "laptop");
    }
}
