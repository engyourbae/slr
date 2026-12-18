//! Pesan kontrol JSON antar-perangkat. MURNI (tanpa web-sys) agar bisa dites native.
//! Kontrak: docs/PROTOKOL.md (diturunkan dari js/rtc.js lama). Parser meniru kelonggaran JS:
//! nama dibersihkan `clean_label`/`clean_name`, ukuran lewat semantik `Number()`, pesan rusak = diabaikan (None).
use super::{is_guest_id, MAX_WELCOME_PEERS};
use crate::config::MAX_TEXT;
use crate::util::text::{clean_label, clean_name};
use serde_json::{json, Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Host,
    Guest,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Host => "host",
            Role::Guest => "guest",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeerInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Hello { name: String, role: Role },
    Welcome { peers: Vec<PeerInfo>, host: String },
    Denied,
    /// Host mengeluarkan tamu dari ruang (host -> tamu).
    Kick,
    Joined { id: String, name: String },
    Bye,
    File { id: String, name: String, size: f64, mime: String },
    End { id: String },
    Cancel { id: String },
    Abort { id: String },
    Text { id: String, text: String },
}

/* ---------- semantik JS ---------- */

/// `String(x)` untuk nilai JSON (undefined = None).
pub fn js_string(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(_)) => String::new(), // String([..]) bervariasi; tidak pernah dikirim pengirim sah
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

/// `String(x ?? '')`: null/undefined jadi kosong.
fn js_string_or_empty(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        v => js_string(v),
    }
}

/// `Number(x)`; NaN bila bukan angka. (Beda kecil dari JS: "0x10" dan bentuk heksa/oktal -> NaN; tak pernah dikirim pengirim sah.)
pub fn js_number(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => {
            let t = s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
            if t.is_empty() {
                0.0
            } else if t.chars().all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E')) {
                t.parse::<f64>().unwrap_or(f64::NAN)
            } else {
                f64::NAN
            }
        }
        Some(_) => f64::NAN,
    }
}

/// Truthy ala JS untuk nilai JSON.
pub fn js_truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|x| x != 0.0 && !x.is_nan()).unwrap_or(false),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// Panjang dalam unit UTF-16 (`String.length`).
pub fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `s.slice(0, n)` dalam unit UTF-16, tanpa memotong pasangan surrogat (JS bisa meninggalkan surrogat tunggal; di sini dibuang).
pub fn truncate_utf16(s: &str, n: usize) -> String {
    let mut used = 0usize;
    let mut out = String::new();
    for c in s.chars() {
        let w = c.len_utf16();
        if used + w > n {
            break;
        }
        used += w;
        out.push(c);
    }
    out
}

/// `String.prototype.trim` JS (termasuk BOM U+FEFF).
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/* ---------- parse ---------- */

/// Parse satu pesan kontrol. None = bukan JSON, bukan objek, `t` bukan string, jenis tak dikenal, atau field wajib tak sah.
pub fn parse(raw: &str) -> Option<Msg> {
    let v: Value = serde_json::from_str(raw).ok()?;
    let o = v.as_object()?;
    let t = o.get("t")?.as_str()?;
    match t {
        "hello" => {
            let role = if o.get("role").and_then(Value::as_str) == Some("host") { Role::Host } else { Role::Guest };
            Some(Msg::Hello { name: clean_label(&js_string_or_empty(o.get("name")), "Perangkat"), role })
        }
        "welcome" => {
            let mut peers = Vec::new();
            if let Some(arr) = o.get("peers").and_then(Value::as_array) {
                for p in arr.iter().take(MAX_WELCOME_PEERS) {
                    let Some(id) = p.get("id").and_then(Value::as_str) else { continue };
                    if !is_guest_id(id) {
                        continue;
                    }
                    peers.push(PeerInfo { id: id.to_string(), name: clean_label(&js_string_or_empty(p.get("name")), "Perangkat") });
                }
            }
            Some(Msg::Welcome { peers, host: js_string_or_empty(o.get("host")) })
        }
        "denied" => Some(Msg::Denied),
        "kick" => Some(Msg::Kick),
        "joined" => {
            let id = o.get("id")?.as_str()?;
            if !is_guest_id(id) {
                return None;
            }
            Some(Msg::Joined { id: id.to_string(), name: clean_label(&js_string_or_empty(o.get("name")), "Perangkat") })
        }
        "bye" => Some(Msg::Bye),
        "file" => {
            let id = o.get("id")?.as_str()?;
            let size = js_number(o.get("size"));
            if utf16_len(id) > 40 || !size.is_finite() || size < 0.0 {
                return None;
            }
            Some(Msg::File {
                id: id.to_string(),
                name: clean_name(&js_string_or_empty(o.get("name")), "file"),
                size,
                mime: js_string_or_empty(o.get("mime")),
            })
        }
        "end" => Some(Msg::End { id: o.get("id")?.as_str()?.to_string() }),
        "cancel" => Some(Msg::Cancel { id: o.get("id")?.as_str()?.to_string() }),
        "abort" => Some(Msg::Abort { id: o.get("id")?.as_str()?.to_string() }),
        "text" => {
            let text = o.get("text")?.as_str()?;
            if js_trim(text).is_empty() {
                return None;
            }
            Some(Msg::Text { id: truncate_utf16(&js_string(o.get("id")), 40), text: truncate_utf16(text, MAX_TEXT) })
        }
        _ => None,
    }
}

/* ---------- serialisasi ---------- */

fn size_json(size: f64) -> Value {
    if size.is_finite() && size >= 0.0 && size.fract() == 0.0 && size <= 9_007_199_254_740_991.0 {
        json!(size as u64)
    } else {
        json!(size)
    }
}

pub fn to_json(m: &Msg) -> String {
    let mut o = Map::new();
    let mut put = |k: &str, v: Value| {
        o.insert(k.to_string(), v);
    };
    match m {
        Msg::Hello { name, role } => {
            put("t", json!("hello"));
            put("v", json!(1));
            put("name", json!(name));
            put("role", json!(role.as_str()));
        }
        Msg::Welcome { peers, host } => {
            put("t", json!("welcome"));
            put("peers", Value::Array(peers.iter().take(MAX_WELCOME_PEERS).map(|p| json!({"id": p.id, "name": p.name})).collect()));
            put("host", json!(host));
        }
        Msg::Denied => put("t", json!("denied")),
        Msg::Kick => put("t", json!("kick")),
        Msg::Joined { id, name } => {
            put("t", json!("joined"));
            put("id", json!(id));
            put("name", json!(name));
        }
        Msg::Bye => put("t", json!("bye")),
        Msg::File { id, name, size, mime } => {
            put("t", json!("file"));
            put("id", json!(id));
            put("name", json!(name));
            put("size", size_json(*size));
            put("mime", json!(mime));
        }
        Msg::End { id } => {
            put("t", json!("end"));
            put("id", json!(id));
        }
        Msg::Cancel { id } => {
            put("t", json!("cancel"));
            put("id", json!(id));
        }
        Msg::Abort { id } => {
            put("t", json!("abort"));
            put("id", json!(id));
        }
        Msg::Text { id, text } => {
            put("t", json!("text"));
            put("id", json!(id));
            put("text", json!(text));
        }
    }
    Value::Object(o).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: &str = "synclutio-g-0123456789abcdef";

    fn rt(m: Msg) {
        assert_eq!(parse(&to_json(&m)), Some(m));
    }

    #[test]
    fn roundtrip_all() {
        rt(Msg::Hello { name: "Tablet Budi".into(), role: Role::Guest });
        rt(Msg::Hello { name: "Laptop".into(), role: Role::Host });
        rt(Msg::Welcome { peers: vec![PeerInfo { id: G.into(), name: "HP".into() }], host: "Host".into() });
        rt(Msg::Denied);
        rt(Msg::Kick);
        rt(Msg::Joined { id: G.into(), name: "HP".into() });
        rt(Msg::Bye);
        rt(Msg::File { id: "abcd1234abcd1234".into(), name: "a.png".into(), size: 25_000_000.0, mime: "image/png".into() });
        rt(Msg::File { id: "x".into(), name: "kosong.txt".into(), size: 0.0, mime: "".into() });
        rt(Msg::End { id: "e".into() });
        rt(Msg::Cancel { id: "c".into() });
        rt(Msg::Abort { id: "a".into() });
        rt(Msg::Text { id: "t1".into(), text: "halo 😀".into() });
    }

    #[test]
    fn wire_format_matches_protocol() {
        let v: Value = serde_json::from_str(&to_json(&Msg::File { id: "i".into(), name: "n".into(), size: 3.0, mime: "m".into() })).unwrap();
        assert_eq!(v, json!({"t":"file","id":"i","name":"n","size":3,"mime":"m"}));
        // ukuran bulat harus integer JSON (bukan "3.0")
        assert!(to_json(&Msg::File { id: "i".into(), name: "n".into(), size: 25_000_000.0, mime: "".into() }).contains("\"size\":25000000"));
        let h: Value = serde_json::from_str(&to_json(&Msg::Hello { name: "N".into(), role: Role::Host })).unwrap();
        assert_eq!(h, json!({"t":"hello","v":1,"name":"N","role":"host"}));
        assert_eq!(to_json(&Msg::Bye), r#"{"t":"bye"}"#);
        assert_eq!(to_json(&Msg::Kick), r#"{"t":"kick"}"#);
    }

    #[test]
    fn parses_js_authored_messages() {
        // string persis seperti JSON.stringify di JS lama
        assert_eq!(parse(r#"{"t":"hello","v":1,"name":"Pixel 8","role":"guest"}"#), Some(Msg::Hello { name: "Pixel 8".into(), role: Role::Guest }));
        assert_eq!(
            parse(r#"{"t":"file","id":"a1b2c3d4e5f60718","name":"foto.jpg","size":1048576,"mime":"image/jpeg"}"#),
            Some(Msg::File { id: "a1b2c3d4e5f60718".into(), name: "foto.jpg".into(), size: 1_048_576.0, mime: "image/jpeg".into() })
        );
        assert_eq!(parse(r#"{"t":"abort","id":"zz"}"#), Some(Msg::Abort { id: "zz".into() }));
    }

    #[test]
    fn hello_role_defaults_to_guest_and_name_is_cleaned() {
        assert_eq!(parse(r#"{"t":"hello","role":"admin","name":"<b>Aneh</b>"}"#), Some(Msg::Hello { name: "bAneh/b".into(), role: Role::Guest }));
        assert_eq!(parse(r#"{"t":"hello"}"#), Some(Msg::Hello { name: "Perangkat".into(), role: Role::Guest }));
        assert_eq!(parse(r#"{"t":"hello","name":null,"role":"host"}"#), Some(Msg::Hello { name: "Perangkat".into(), role: Role::Host }));
    }

    #[test]
    fn rejects_garbage() {
        for s in ["", "x", "[]", "null", "42", r#"{"t":5}"#, r#"{}"#, r#"{"t":"nope"}"#, r#"["t","hello"]"#] {
            assert_eq!(parse(s), None, "{s:?}");
        }
    }

    #[test]
    fn file_header_validation() {
        let long = "x".repeat(41);
        assert_eq!(parse(&format!(r#"{{"t":"file","id":"{long}","size":1}}"#)), None);
        assert!(parse(&format!(r#"{{"t":"file","id":"{}","size":1}}"#, "x".repeat(40))).is_some());
        assert_eq!(parse(r#"{"t":"file","id":"a","size":-1}"#), None);
        assert_eq!(parse(r#"{"t":"file","id":"a"}"#), None); // Number(undefined) = NaN
        assert_eq!(parse(r#"{"t":"file","id":"a","size":"abc"}"#), None);
        assert_eq!(parse(r#"{"t":"file","id":5,"size":1}"#), None);
        // Number("12") = 12 dan Number(null) = 0 (seperti JS)
        assert!(matches!(parse(r#"{"t":"file","id":"a","size":"12"}"#), Some(Msg::File { size, .. }) if size == 12.0));
        assert!(matches!(parse(r#"{"t":"file","id":"a","size":null}"#), Some(Msg::File { size, .. }) if size == 0.0));
        // nama dibersihkan seperti cleanName, mime apa adanya (diklasifikasi kemudian)
        assert!(matches!(parse(r#"{"t":"file","id":"a","size":1,"name":"../../etc/passwd"}"#), Some(Msg::File { ref name, .. }) if !name.contains('/')));
        assert!(matches!(parse(r#"{"t":"file","id":"a","size":1}"#), Some(Msg::File { ref name, .. }) if name == "file"));
    }

    #[test]
    fn joined_and_welcome_peers_need_guest_prefix() {
        assert_eq!(parse(r#"{"t":"joined","id":"synclutio-ABC234","name":"x"}"#), None);
        assert_eq!(parse(r#"{"t":"joined","name":"x"}"#), None);
        assert_eq!(parse(&format!(r#"{{"t":"joined","id":"{G}","name":"x"}}"#)), Some(Msg::Joined { id: G.into(), name: "x".into() }));
        let m = parse(&format!(r#"{{"t":"welcome","peers":[{{"id":"{G}","name":"A"}},{{"id":"evil"}},{{"id":7}},null,"s"],"host":"H"}}"#));
        assert_eq!(m, Some(Msg::Welcome { peers: vec![PeerInfo { id: G.into(), name: "A".into() }], host: "H".into() }));
    }

    #[test]
    fn welcome_slices_30_before_filtering() {
        // JS: peers.slice(0,30) lebih dulu, baru disaring. 30 pertama tak sah -> hasil kosong walau ada yang sah di urutan 31.
        let mut items: Vec<String> = (0..30).map(|_| r#"{"id":"bad"}"#.to_string()).collect();
        items.push(format!(r#"{{"id":"{G}"}}"#));
        let m = parse(&format!(r#"{{"t":"welcome","peers":[{}]}}"#, items.join(",")));
        assert_eq!(m, Some(Msg::Welcome { peers: vec![], host: String::new() }));
        let many: Vec<String> = (0..40).map(|i| format!(r#"{{"id":"synclutio-g-{i:016x}"}}"#)).collect();
        match parse(&format!(r#"{{"t":"welcome","peers":[{}]}}"#, many.join(","))) {
            Some(Msg::Welcome { peers, .. }) => assert_eq!(peers.len(), 30),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn text_rules() {
        assert_eq!(parse(r#"{"t":"text","id":"a","text":"   "}"#), None);
        assert_eq!(parse("{\"t\":\"text\",\"id\":\"a\",\"text\":\"\\ufeff\"}"), None); // trim JS membuang BOM
        assert_eq!(parse(r#"{"t":"text","id":"a","text":5}"#), None);
        // id hilang -> "undefined" (String(undefined)); id dipotong 40
        assert_eq!(parse(r#"{"t":"text","text":"x"}"#), Some(Msg::Text { id: "undefined".into(), text: "x".into() }));
        match parse(&format!(r#"{{"t":"text","id":"{}","text":"x"}}"#, "i".repeat(60))) {
            Some(Msg::Text { id, .. }) => assert_eq!(id.len(), 40),
            other => panic!("{other:?}"),
        }
        // teks dipotong MAX_TEXT unit UTF-16
        let big = "a".repeat(MAX_TEXT + 500);
        match parse(&format!(r#"{{"t":"text","id":"a","text":"{big}"}}"#)) {
            Some(Msg::Text { text, .. }) => assert_eq!(text.len(), MAX_TEXT),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn utf16_helpers() {
        assert_eq!(utf16_len("a😀"), 3);
        assert_eq!(truncate_utf16("a😀b", 2), "a"); // emoji (2 unit) tidak muat sebagian
        assert_eq!(truncate_utf16("a😀b", 3), "a😀");
        assert_eq!(truncate_utf16("abc", 10), "abc");
    }

    #[test]
    fn number_semantics() {
        let s = |x: &str| js_number(Some(&Value::String(x.into())));
        assert_eq!(s(" 42 "), 42.0);
        assert_eq!(s(""), 0.0);
        assert!(s("12px").is_nan());
        assert!(s("Infinity").is_nan() || s("Infinity").is_infinite());
        assert_eq!(js_number(Some(&json!(true))), 1.0);
        assert!(js_number(None).is_nan());
    }
}
