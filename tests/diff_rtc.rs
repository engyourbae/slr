//! Uji diferensial BAGIAN 4A: SAS dan jenis sambungan harus identik dengan fungsi ASLI `sasOf`/`linkKind` di js/rtc.js lama
//! (fixture: scripts/gen_rtc_fixtures.mjs mengekstrak dan menjalankan kode JS aslinya). SHA-256 di sini memakai crate `sha2`
//! hanya untuk tes; di browser dipakai SubtleCrypto.
use serde_json::Value;
use sha2::{Digest, Sha256};
use synclutio::rtc::sas::{fingerprint, sas_from_digest, sas_input};
use synclutio::rtc::stats::{kind_of, Rec};

fn fx() -> Value {
    serde_json::from_str(include_str!("fixtures/js_rtc_expected.json")).expect("fixture JSON")
}

fn rust_sas(local: &str, remote: &str) -> Option<String> {
    let (a, b) = (fingerprint(local)?, fingerprint(remote)?);
    let h = Sha256::digest(sas_input(&a, &b).as_bytes());
    sas_from_digest(&h)
}

#[test]
fn sas_equals_js() {
    let rows = fx()["sas"].as_array().unwrap().clone();
    assert!(rows.len() >= 10);
    let mut non_null = 0;
    for row in rows {
        let (l, r) = (row[0].as_str().unwrap(), row[1].as_str().unwrap());
        let want = row[2].as_str().map(str::to_string);
        assert_eq!(rust_sas(l, r), want, "local={l:?} remote={r:?}");
        if want.is_some() {
            non_null += 1;
        }
    }
    assert!(non_null >= 6, "fixture harus memuat kasus bernilai, bukan hanya null");
}

#[test]
fn sas_is_symmetric_like_js() {
    // kedua ujung memasukkan (lokal, remote) terbalik; SAS harus sama
    for row in fx()["sas"].as_array().unwrap() {
        let (l, r) = (row[0].as_str().unwrap(), row[1].as_str().unwrap());
        assert_eq!(rust_sas(l, r), rust_sas(r, l));
    }
}

#[test]
fn link_kind_equals_js() {
    let rows = fx()["kinds"].as_array().unwrap().clone();
    assert!(rows.len() >= 12);
    for row in rows {
        let name = row[0].as_str().unwrap();
        let recs: Vec<Rec> = serde_json::from_value(row[1].clone()).unwrap();
        let want = row[2].as_str();
        assert_eq!(kind_of(&recs).map(|k| k.as_str()), want, "skenario: {name}");
    }
}
