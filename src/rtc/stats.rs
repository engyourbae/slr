//! Jenis sambungan dari `RTCPeerConnection.getStats()`: SATU WIFI / LANGSUNG / RELAY (padanan `linkKind` di js/rtc.js).
//! `kind_of` murni (diferensial dites terhadap fungsi JS asli); `link_kind` membaca laporan sungguhan.
use super::{PROBE_FIRST_MS, PROBE_MAX, PROBE_NEXT_MS};
use serde::Deserialize;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::RtcPeerConnection;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Local,
    Direct,
    Relay,
}

impl Kind {
    /// Nilai kelas CSS (`dev-s local|direct|relay`), sama dengan app.js lama.
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Local => "local",
            Kind::Direct => "direct",
            Kind::Relay => "relay",
        }
    }
}

/// Label lencana. `None` = belum terukur.
pub fn label(k: Option<Kind>) -> &'static str {
    match k {
        Some(Kind::Local) => "SATU WIFI",
        Some(Kind::Direct) => "LANGSUNG",
        Some(Kind::Relay) => "RELAY",
        None => "MENGUKUR…",
    }
}

/// Satu entri laporan statistik (hanya field yang dipakai). Bentuk JSON = objek RTCStats apa adanya.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Rec {
    pub id: String,
    #[serde(rename = "type")]
    pub typ: String,
    pub selected_candidate_pair_id: Option<String>,
    pub state: Option<String>,
    pub nominated: bool,
    pub selected: bool,
    pub local_candidate_id: Option<String>,
    pub remote_candidate_id: Option<String>,
    pub candidate_type: Option<String>,
}

fn find<'a>(recs: &'a [Rec], id: &Option<String>) -> Option<&'a Rec> {
    let id = id.as_ref()?;
    recs.iter().find(|r| &r.id == id)
}

/// Padanan `linkKind` tanpa `pc`: urutan `recs` = urutan iterasi Map JS (yang terakhir menang).
pub fn kind_of(recs: &[Rec]) -> Option<Kind> {
    let mut pair: Option<&Rec> = None;
    for r in recs {
        if r.typ == "transport" && r.selected_candidate_pair_id.is_some() {
            pair = find(recs, &r.selected_candidate_pair_id);
        }
    }
    if pair.is_none() {
        for r in recs {
            if r.typ == "candidate-pair" && r.state.as_deref() == Some("succeeded") && (r.nominated || r.selected) {
                pair = Some(r);
            }
        }
    }
    let pair = pair?;
    let l = find(recs, &pair.local_candidate_id).and_then(|r| r.candidate_type.as_deref());
    let r = find(recs, &pair.remote_candidate_id).and_then(|r| r.candidate_type.as_deref());
    Some(classify_types(l, r))
}

/// `relay` bila salah satu relay; `local` bila keduanya host/prflx; selain itu `direct` (tipe hilang = bukan host).
pub fn classify_types(l: Option<&str>, r: Option<&str>) -> Kind {
    if l == Some("relay") || r == Some("relay") {
        return Kind::Relay;
    }
    let lan = |t: Option<&str>| matches!(t, Some("host" | "prflx"));
    if lan(l) && lan(r) {
        Kind::Local
    } else {
        Kind::Direct
    }
}

/// Baca getStats sungguhan. None bila belum ada pasangan terpilih atau getStats gagal.
pub async fn link_kind(pc: &RtcPeerConnection) -> Option<Kind> {
    let report = JsFuture::from(pc.get_stats()).await.ok()?;
    let mut recs = Vec::new();
    for entry in js_sys::try_iter(&report).ok()??.flatten() {
        // maplike: tiap elemen = [id, stat]
        let stat = js_sys::Reflect::get_u32(&entry, 1).unwrap_or(JsValue::UNDEFINED);
        if let Ok(r) = serde_wasm_bindgen::from_value::<Rec>(stat) {
            recs.push(r);
        }
    }
    kind_of(&recs)
}

/// Jadwal probe lencana: 600 ms lalu ulang tiap 900 ms, maks 4 pengulangan.
pub fn probe_delay_ms(attempt: usize) -> Option<i32> {
    match attempt {
        0 => Some(PROBE_FIRST_MS),
        n if n <= PROBE_MAX => Some(PROBE_NEXT_MS),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn recs(v: serde_json::Value) -> Vec<Rec> {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn local_direct_relay() {
        let mk = |lt: &str, rt: &str| {
            recs(json!([
                {"id":"T","type":"transport","selectedCandidatePairId":"P"},
                {"id":"P","type":"candidate-pair","localCandidateId":"L","remoteCandidateId":"R","state":"succeeded"},
                {"id":"L","type":"local-candidate","candidateType":lt},
                {"id":"R","type":"remote-candidate","candidateType":rt}
            ]))
        };
        assert_eq!(kind_of(&mk("host", "host")), Some(Kind::Local));
        assert_eq!(kind_of(&mk("host", "prflx")), Some(Kind::Local));
        assert_eq!(kind_of(&mk("srflx", "host")), Some(Kind::Direct));
        assert_eq!(kind_of(&mk("relay", "host")), Some(Kind::Relay));
        assert_eq!(kind_of(&mk("srflx", "relay")), Some(Kind::Relay));
    }

    #[test]
    fn fallback_to_nominated_pair_and_none() {
        let r = recs(json!([
            {"id":"P","type":"candidate-pair","state":"succeeded","nominated":true,"localCandidateId":"L","remoteCandidateId":"R"},
            {"id":"L","type":"local-candidate","candidateType":"host"},
            {"id":"R","type":"remote-candidate","candidateType":"host"}
        ]));
        assert_eq!(kind_of(&r), Some(Kind::Local));
        assert_eq!(kind_of(&recs(json!([{"id":"P","type":"candidate-pair","state":"waiting","nominated":true}]))), None);
        assert_eq!(kind_of(&[]), None);
    }

    #[test]
    fn label_and_probe() {
        assert_eq!(label(None), "MENGUKUR…");
        assert_eq!(label(Some(Kind::Local)), "SATU WIFI");
        assert_eq!(Kind::Relay.as_str(), "relay");
        let delays: Vec<_> = (0..7).map(probe_delay_ms).collect();
        assert_eq!(delays, vec![Some(600), Some(900), Some(900), Some(900), Some(900), None, None]);
    }
}
