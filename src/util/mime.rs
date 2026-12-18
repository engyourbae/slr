//! Jenis file dan MIME yang aman (port EXT / SAFE_MIME / classify). MIME pengirim hanya dipakai
//! bila ada di daftar aman; selain itu `application/octet-stream`. Preview hanya untuk jenis aman.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Class {
    pub kind: &'static str,
    pub mime: String,
    pub ext: String,
}

fn ext_entry(ext: &str) -> Option<(&'static str, &'static str)> {
    const OCT: &str = "application/octet-stream";
    Some(match ext {
        "png" => ("image", "image/png"),
        "jpg" | "jpeg" | "jfif" => ("image", "image/jpeg"),
        "gif" => ("image", "image/gif"),
        "webp" => ("image", "image/webp"),
        "avif" => ("image", "image/avif"),
        "bmp" => ("image", "image/bmp"),
        "svg" => ("image", "image/svg+xml"),
        "ico" => ("image", "image/x-icon"),
        "mp4" | "m4v" => ("video", "video/mp4"),
        "webm" => ("video", "video/webm"),
        "mov" => ("video", "video/quicktime"),
        "ogv" => ("video", "video/ogg"),
        "mkv" => ("video", "video/x-matroska"),
        "mp3" => ("audio", "audio/mpeg"),
        "m4a" => ("audio", "audio/mp4"),
        "aac" => ("audio", "audio/aac"),
        "wav" => ("audio", "audio/wav"),
        "ogg" | "oga" | "opus" => ("audio", "audio/ogg"),
        "flac" => ("audio", "audio/flac"),
        "pdf" => ("pdf", "application/pdf"),
        "txt" | "md" | "csv" | "json" | "log" | "xml" | "yml" | "yaml" | "js" | "ts" | "css" | "html" | "py" | "java" | "c"
        | "cpp" | "sh" | "sql" | "ini" | "srt" => ("text", "text/plain"),
        "zip" => ("archive", "application/zip"),
        "rar" | "7z" => ("archive", OCT),
        "gz" => ("archive", "application/gzip"),
        "tar" => ("archive", "application/x-tar"),
        "doc" | "docx" | "odt" => ("doc", OCT),
        "xls" | "xlsx" | "ods" => ("sheet", OCT),
        "ppt" | "pptx" | "odp" => ("slide", OCT),
        "apk" => ("app", "application/vnd.android.package-archive"),
        _ => return None,
    })
}

fn safe_mime_kind(mime: &str) -> Option<&'static str> {
    Some(match mime {
        "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/avif" | "image/bmp" => "image",
        "video/mp4" | "video/webm" | "video/quicktime" | "video/ogg" => "video",
        "audio/mpeg" | "audio/mp4" | "audio/aac" | "audio/wav" | "audio/ogg" | "audio/flac" | "audio/webm" => "audio",
        "application/pdf" => "pdf",
        "text/plain" => "text",
        _ => return None,
    })
}

/// Ekstensi (1 sampai 5 karakter a-z0-9 setelah titik terakhir), huruf asli; padanan /\.([a-z0-9]{1,5})$/i.
fn extension(name: &str) -> Option<&str> {
    let i = name.rfind('.')?;
    let e = &name[i + 1..];
    (!e.is_empty() && e.len() <= 5 && e.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(e)
}

/// Menentukan kind + MIME aman. Ekstensi didahulukan; MIME dari pengirim hanya dipakai bila ada di daftar aman.
pub fn classify(name: &str, claimed: &str) -> Class {
    let ext = extension(name).map(|e| e.to_ascii_lowercase());
    if let Some(e) = &ext {
        if let Some((kind, mime)) = ext_entry(e) {
            return Class { kind, mime: mime.to_string(), ext: e.clone() };
        }
    }
    let c = claimed.to_lowercase();
    let c = c.split(';').next().unwrap_or("").trim().to_string();
    if let Some(kind) = safe_mime_kind(&c) {
        return Class { kind, mime: c, ext: ext.unwrap_or_default() };
    }
    Class { kind: "other", mime: "application/octet-stream".to_string(), ext: ext.unwrap_or_default() }
}

/// Ikon sprite untuk tiap jenis (padanan `kindIcon`).
pub fn kind_icon(kind: &str) -> &'static str {
    match kind {
        "image" => "image",
        "video" => "video",
        "audio" => "music",
        "pdf" | "text" | "doc" | "sheet" | "slide" => "doc",
        "archive" => "archive",
        _ => "file",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ext_wins() {
        let c = classify("Foto.JPG", "application/x-evil");
        assert_eq!((c.kind, c.mime.as_str(), c.ext.as_str()), ("image", "image/jpeg", "jpg"));
        assert_eq!(classify("a.html", "text/html").mime, "text/plain");
        assert_eq!(classify("a.svg", "").kind, "image");
    }

    #[test]
    fn claimed_only_if_safe() {
        assert_eq!(classify("noext", "image/png; charset=x").kind, "image");
        assert_eq!(classify("noext", "text/html").mime, "application/octet-stream");
        assert_eq!(classify("a.unknownext", "application/pdf").kind, "pdf");
        assert_eq!(classify("x.bin", "").kind, "other");
    }

    #[test]
    fn long_extension_is_not_extension() {
        assert_eq!(classify("a.abcdefg", "").ext, "");
        assert_eq!(classify("a.tar.gz", "").kind, "archive");
    }

    #[test]
    fn icons() {
        assert_eq!(kind_icon("audio"), "music");
        assert_eq!(kind_icon("pdf"), "doc");
        assert_eq!(kind_icon("zzz"), "file");
    }
}
