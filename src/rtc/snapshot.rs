//! Snapshot sesi ruang untuk resume setelah refresh (sessionStorage `sl.room`). Murni, dites native.
//! Format JSON identik dengan versi JS: `{v:1, role, code, id, name, known:[[id,name]], approved:[[id,name]], hostGone}`.
use super::msg::{js_string, js_truthy};
use super::{is_guest_id, P_GUEST};
use crate::util::text::clean_label;
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// "host" | "guest"
    pub role: String,
    pub code: String,
    pub id: String,
    pub name: String,
    pub known: Vec<(String, String)>,
    pub approved: Vec<(String, String)>,
    pub host_gone: bool,
}

/// `^[A-Z2-9]{6}$` (sengaja SAMA dengan JS: lebih longgar dari alfabet kode ruang, mis. 'O' dan '0'-'1' tidak sama).
pub fn valid_code(code: &str) -> bool {
    code.len() == 6 && code.bytes().all(|b| b.is_ascii_uppercase() || (b'2'..=b'9').contains(&b))
}

impl Snapshot {
    /// Padanan `Room.valid(s)`.
    pub fn is_valid(&self) -> bool {
        (self.role == "host" || self.role == "guest") && valid_code(&self.code) && (self.role == "host" || self.id.starts_with(P_GUEST))
    }

    pub fn to_json(&self) -> String {
        let pairs = |v: &[(String, String)]| Value::Array(v.iter().map(|(i, n)| json!([i, n])).collect());
        json!({
            "v": 1, "role": self.role, "code": self.code, "id": self.id, "name": self.name,
            "known": pairs(&self.known), "approved": pairs(&self.approved), "hostGone": self.host_gone
        })
        .to_string()
    }

    /// Baca dari nilai JSON apa pun. None bila bukan snapshot sah. Daftar `known`/`approved` disaring (id tamu saja)
    /// dan namanya dibersihkan, persis yang dilakukan `resume()` di JS.
    pub fn from_value(v: &Value) -> Option<Snapshot> {
        let o = v.as_object()?;
        let list = |k: &str| -> Vec<(String, String)> {
            let Some(arr) = o.get(k).and_then(Value::as_array) else { return vec![] };
            arr.iter()
                .filter_map(|p| {
                    let p = p.as_array()?;
                    let id = js_string(p.first());
                    if !is_guest_id(&id) {
                        return None;
                    }
                    let name = match p.get(1) {
                        None | Some(Value::Null) => String::new(),
                        n => js_string(n),
                    };
                    Some((id, clean_label(&name, "Perangkat")))
                })
                .collect()
        };
        let s = Snapshot {
            role: o.get("role").and_then(Value::as_str)?.to_string(),
            code: o.get("code").and_then(Value::as_str).unwrap_or("").to_string(),
            id: js_string(o.get("id")),
            name: match o.get("name") {
                None | Some(Value::Null) => String::new(),
                n => js_string(n),
            },
            known: list("known"),
            approved: list("approved"),
            host_gone: js_truthy(o.get("hostGone")),
        };
        s.is_valid().then_some(s)
    }

    pub fn from_json(raw: &str) -> Option<Snapshot> {
        Snapshot::from_value(&serde_json::from_str(raw).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: &str = "synclutio-g-0123456789abcdef";
    const G2: &str = "synclutio-g-fedcba9876543210";

    fn sample() -> Snapshot {
        Snapshot { role: "guest".into(), code: "ABC234".into(), id: G.into(), name: "HP".into(), known: vec![(G2.into(), "Tab".into())], approved: vec![], host_gone: true }
    }

    #[test]
    fn roundtrip() {
        let s = sample();
        assert_eq!(Snapshot::from_json(&s.to_json()), Some(s));
    }

    #[test]
    fn reads_js_authored_snapshot() {
        let raw = format!(r#"{{"v":1,"role":"host","code":"K7M2XQ","id":"synclutio-K7M2XQ","name":"Laptop","known":[["{G}","A"]],"approved":[["{G}","A"],["{G2}","B"]],"hostGone":false}}"#);
        let s = Snapshot::from_json(&raw).unwrap();
        assert_eq!(s.role, "host");
        assert_eq!(s.approved.len(), 2);
        assert!(!s.host_gone);
    }

    #[test]
    fn validity_rules() {
        assert!(valid_code("ABC234"));
        assert!(valid_code("OOOOOO")); // [A-Z2-9] menerima O (alfabet kode tidak) - sama dengan JS
        assert!(!valid_code("ABC231")); // '1' di luar 2-9
        assert!(!valid_code("ABC20"));
        assert!(!valid_code("abc234"));
        assert!(!valid_code("ABC2345"));
        assert!(!valid_code(""));
        // tamu wajib punya id awalan tamu; host tidak
        let mut s = sample();
        s.id = "synclutio-ABC234".into();
        assert!(!s.is_valid());
        s.role = "host".into();
        assert!(s.is_valid());
        s.role = "admin".into();
        assert!(!s.is_valid());
    }

    #[test]
    fn filters_non_guest_ids_and_cleans_names() {
        let raw = format!(r#"{{"role":"host","code":"ABC234","id":"x","known":[["evil","E"],["{G}","<b>N</b>"],["{G2}",null],7],"approved":"nope"}}"#);
        let s = Snapshot::from_json(&raw).unwrap();
        assert_eq!(s.known, vec![(G.to_string(), "bN/b".to_string()), (G2.to_string(), "Perangkat".to_string())]);
        assert!(s.approved.is_empty());
    }

    #[test]
    fn rejects_bad_input() {
        for raw in ["", "null", "[]", "42", r#"{"role":"guest","code":"ABC234","id":"nope"}"#, r#"{"code":"ABC234"}"#, r#"{"role":"host","code":"bad"}"#] {
            assert_eq!(Snapshot::from_json(raw), None, "{raw:?}");
        }
    }
}
