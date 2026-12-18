//! Fungsi murni untuk UI ruang, keluar, dan PWA (tanpa web-sys) agar bisa dites native dengan `cargo test`.
use crate::rtc::xfer::State;
use crate::rtc::ItemDir;
use crate::util::fmt::format_bytes;

/// Segmen hasil `linkify_parts`: teks polos atau tautan aman (`http://` / `https://`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkPart {
    Text(String),
    Link { href: String, label: String },
}

/// Cek apakah kandidat URL aman (`http://` atau `https://` dengan host tidak kosong).
pub fn safe_http_url(raw: &str) -> Option<String> {
    let rest = if let Some(r) = raw.strip_prefix("https://") {
        r
    } else if let Some(r) = raw.strip_prefix("http://") {
        r
    } else {
        return None;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.starts_with(':') || host.contains(char::is_whitespace) {
        return None;
    }
    Some(raw.to_string())
}

/// Padanan `linkify` di js/app.js: pecah teks menjadi teks polos dan tautan `https?://[^\s<>"']+`.
pub fn linkify_parts(text: &str) -> Vec<LinkPart> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    let mut plain_start = 0usize;
    while pos < text.len() {
        let tail = &text[pos..];
        let next_http = tail.find("http://").map(|i| pos + i);
        let next_https = tail.find("https://").map(|i| pos + i);
        let start = match (next_http, next_https) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => break,
        };
        let rest = &text[start..];
        let len: usize = rest
            .chars()
            .take_while(|c| !c.is_whitespace() && !matches!(c, '<' | '>' | '"' | '\''))
            .map(char::len_utf8)
            .sum();
        let end = start + len;
        let cand = &text[start..end];
        if let Some(href) = safe_http_url(cand) {
            if start > plain_start {
                out.push(LinkPart::Text(text[plain_start..start].to_string()));
            }
            out.push(LinkPart::Link { href, label: cand.to_string() });
            plain_start = end;
        }
        pos = end.max(start + 1);
    }
    if plain_start < text.len() {
        out.push(LinkPart::Text(text[plain_start..].to_string()));
    }
    out
}

/// Teks status satu baris pada item file (`Antre`, `42% · 1.50 MB/s`, `Diterima`, `Terkirim`, atau galat).
pub fn status_text(state: State, dir: ItemDir, progress: f64, speed: f64, error: Option<&str>) -> String {
    match state {
        State::Queue => "Antre".into(),
        State::Active => {
            let pct = (progress * 100.0).round() as i64;
            if speed > 0.0 {
                format!("{pct}% · {}/s", format_bytes(speed))
            } else {
                format!("{pct}%")
            }
        }
        State::Done => match dir {
            ItemDir::In => "Diterima".into(),
            ItemDir::Out => "Terkirim".into(),
        },
        State::Partial | State::Error | State::Cancel => error.filter(|s| !s.is_empty()).unwrap_or("Gagal").into(),
    }
}

/// Apakah item file layak menampilkan thumbnail `<img>` di daftar riwayat.
pub fn is_image_thumb_eligible(file_type: &str, size: f64, avail: bool) -> bool {
    avail && file_type == "image" && size < 40e6
}

/// Batas preview teks (200 KB pertama).
pub const PREVIEW_TEXT_LIMIT: f64 = 200_000.0;

/// Suffix teks preview bila file melebihi 200 KB.
pub fn preview_text_suffix(blob_size: f64) -> &'static str {
    if blob_size > PREVIEW_TEXT_LIMIT {
        "\n\n… (menampilkan 200 KB pertama)"
    } else {
        ""
    }
}

/// Ringkasan dialog keluar saat masih ada item masuk belum disimpan.
pub fn unsaved_summary(files: usize, texts: usize) -> String {
    let mut parts = Vec::new();
    if files > 0 {
        parts.push(format!("{files} file"));
    }
    if texts > 0 {
        parts.push(format!("{texts} teks"));
    }
    format!("{} belum kamu simpan", parts.join(" dan "))
}

/// Susun isi `teks-masuk.txt` untuk tombol "Unduh dulu".
pub fn format_unsaved_texts(entries: &[(String, String, String)]) -> String {
    entries
        .iter()
        .map(|(clock, peer, text)| format!("[{clock}] {peer}\n{text}"))
        .collect::<Vec<_>>()
        .join("\n\n---\n\n")
}

/// Gabungkan field Web Share Target teks (`title`, `text`, `url`) dengan `\n`.
pub fn format_shared_text(title: &str, text: &str, url: &str) -> String {
    [title, text, url]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// URL undangan `#join=KODE`.
pub fn build_join_url(origin: &str, pathname: &str, code: &str) -> String {
    format!("{origin}{pathname}#join={code}")
}

/// Ekstrak kode 6 karakter dari hash URL (`join=([A-Za-z0-9]{6})`).
pub fn join_hash_code(hash: &str) -> Option<String> {
    let mut from = 0usize;
    while let Some(i) = hash[from..].find("join=") {
        let s = from + i + 5;
        let cand: String = hash[s..].chars().take(6).collect();
        if cand.chars().count() == 6 && cand.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Some(cand);
        }
        from = s;
    }
    None
}

/// Cek query string `?share=1` atau `&share=1`.
pub fn should_read_share(search: &str) -> bool {
    let bytes = search.as_bytes();
    bytes.windows(8).enumerate().any(|(i, w)| {
        (w[0] == b'?' || w[0] == b'&')
            && &w[1..] == b"share=1"
            && matches!(bytes.get(i + 8), None | Some(b'&') | Some(b'#'))
    })
}

/// Deteksi iOS / iPadOS (termasuk iPadOS yang menyamar sebagai Macintosh).
pub fn is_ios_ua(ua: &str, touch_points: i32) -> bool {
    ua.contains("iPhone")
        || ua.contains("iPad")
        || ua.contains("iPod")
        || (ua.contains("Macintosh") && touch_points > 1)
}

/// Service worker hanya didaftarkan di HTTPS, localhost, atau 127.0.0.1.
pub fn can_register_sw(protocol: &str, hostname: &str) -> bool {
    protocol == "https:" || hostname == "localhost" || hostname == "127.0.0.1"
}

/// Tombol Pasang hanya muncul di beranda, bukan mode standalone, dan bila prompt atau iOS tersedia.
pub fn can_show_install(standalone: bool, has_event: bool, is_ios: bool, on_home: bool) -> bool {
    !standalone && (has_event || is_ios) && on_home
}

/// Aturan kirim teks saat menekan Enter (di perangkat sentuh perlu Ctrl/Meta).
pub fn should_send_on_enter(key: &str, shift: bool, composing: bool, coarse: bool, ctrl: bool, meta: bool) -> bool {
    key == "Enter" && !shift && !composing && (!coarse || ctrl || meta)
}

/// Abaikan tempel file global bila fokus sedang di `INPUT` atau `TEXTAREA`.
pub fn should_ignore_paste_tag(tag: &str) -> bool {
    let t = tag.to_ascii_uppercase();
    t == "INPUT" || t == "TEXTAREA"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linkify_handles_safe_and_unsafe_urls() {
        let parts = linkify_parts("lihat https://example.com/a?b=1 dan http://localhost:8080/ok selesai");
        assert_eq!(
            parts,
            vec![
                LinkPart::Text("lihat ".into()),
                LinkPart::Link { href: "https://example.com/a?b=1".into(), label: "https://example.com/a?b=1".into() },
                LinkPart::Text(" dan ".into()),
                LinkPart::Link { href: "http://localhost:8080/ok".into(), label: "http://localhost:8080/ok".into() },
                LinkPart::Text(" selesai".into()),
            ]
        );
        // javascript: tidak pernah dijadikan tautan; http:// tanpa host dibiarkan teks biasa
        assert_eq!(linkify_parts("javascript:alert(1)"), vec![LinkPart::Text("javascript:alert(1)".into())]);
        assert_eq!(linkify_parts("x http:// y"), vec![LinkPart::Text("x http:// y".into())]);
        assert_eq!(linkify_parts("halo"), vec![LinkPart::Text("halo".into())]);
        assert_eq!(linkify_parts(""), vec![]);
    }

    #[test]
    fn linkify_stops_at_angle_and_quotes() {
        let parts = linkify_parts("https://a.test/x<b>y</b>");
        assert_eq!(
            parts,
            vec![
                LinkPart::Link { href: "https://a.test/x".into(), label: "https://a.test/x".into() },
                LinkPart::Text("<b>y</b>".into()),
            ]
        );
    }

    #[test]
    fn status_and_summaries() {
        assert_eq!(status_text(State::Queue, ItemDir::Out, 0.0, 0.0, None), "Antre");
        assert_eq!(status_text(State::Active, ItemDir::Out, 0.424, 0.0, None), "42%");
        assert_eq!(status_text(State::Active, ItemDir::In, 0.5, 1024.0, None), "50% · 1.00 KB/s");
        assert_eq!(status_text(State::Done, ItemDir::In, 1.0, 0.0, None), "Diterima");
        assert_eq!(status_text(State::Done, ItemDir::Out, 1.0, 0.0, None), "Terkirim");
        assert_eq!(status_text(State::Error, ItemDir::Out, 0.1, 0.0, Some("Putus")), "Putus");
        assert_eq!(status_text(State::Error, ItemDir::Out, 0.1, 0.0, None), "Gagal");

        assert_eq!(unsaved_summary(2, 1), "2 file dan 1 teks belum kamu simpan");
        assert_eq!(unsaved_summary(3, 0), "3 file belum kamu simpan");
        assert_eq!(unsaved_summary(0, 1), "1 teks belum kamu simpan");
        assert_eq!(
            format_unsaved_texts(&[
                ("10:00".into(), "HP".into(), "A".into()),
                ("10:01".into(), "PC".into(), "B".into()),
            ]),
            "[10:00] HP\nA\n\n---\n\n[10:01] PC\nB"
        );
        assert_eq!(format_shared_text("Judul", "", "https://x.test"), "Judul\nhttps://x.test");
    }

    #[test]
    fn thumbs_and_preview_suffix() {
        assert!(is_image_thumb_eligible("image", 100.0, true));
        assert!(!is_image_thumb_eligible("image", 40e6, true));
        assert!(!is_image_thumb_eligible("video", 100.0, true));
        assert!(!is_image_thumb_eligible("image", 100.0, false));
        assert_eq!(preview_text_suffix(200_000.0), "");
        assert!(preview_text_suffix(200_001.0).contains("200 KB"));
    }

    #[test]
    fn pwa_and_input_rules() {
        assert_eq!(join_hash_code("#join=abc234").as_deref(), Some("abc234"));
        assert_eq!(join_hash_code("#foo=1&join=K7M2XQ&z=2").as_deref(), Some("K7M2XQ"));
        assert_eq!(join_hash_code("#join=ab"), None);
        assert_eq!(build_join_url("https://e.io", "/SyncLutio/", "ABC234"), "https://e.io/SyncLutio/#join=ABC234");

        assert!(should_read_share("?share=1"));
        assert!(should_read_share("?a=2&share=1"));
        assert!(!should_read_share("?share=0"));
        assert!(!should_read_share(""));

        assert!(is_ios_ua("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0)", 5));
        assert!(is_ios_ua("Mozilla/5.0 (Macintosh; Intel Mac OS X)", 5));
        assert!(!is_ios_ua("Mozilla/5.0 (Macintosh; Intel Mac OS X)", 0));

        assert!(can_register_sw("https:", "example.com"));
        assert!(can_register_sw("http:", "localhost"));
        assert!(can_register_sw("http:", "127.0.0.1"));
        assert!(!can_register_sw("http:", "example.com"));

        assert!(can_show_install(false, true, false, true));
        assert!(can_show_install(false, false, true, true));
        assert!(!can_show_install(true, true, true, true));
        assert!(!can_show_install(false, true, true, false));

        assert!(should_send_on_enter("Enter", false, false, false, false, false));
        assert!(!should_send_on_enter("Enter", true, false, false, false, false));
        assert!(!should_send_on_enter("Enter", false, true, false, false, false));
        assert!(!should_send_on_enter("Enter", false, false, true, false, false));
        assert!(should_send_on_enter("Enter", false, false, true, true, false));
        assert!(should_send_on_enter("Enter", false, false, true, false, true));

        assert!(should_ignore_paste_tag("INPUT"));
        assert!(should_ignore_paste_tag("textarea"));
        assert!(!should_ignore_paste_tag("DIV"));
    }
}
