//! Uji diferensial: keluaran fungsi Rust harus identik dengan fungsi ASLI di js/util.js lama
//! (fixture dibuat oleh scripts/gen_fixtures.mjs dari kode JS yang sebenarnya, bukan ditulis tangan).
use serde_json::Value;
use synclutio::util::{device::device_name_from, fmt::format_bytes, mime::classify, text::{clean_label, clean_name}};

fn fx() -> Value {
    serde_json::from_str(include_str!("fixtures/js_expected.json")).expect("fixture JSON")
}

#[test]
fn clean_name_equals_js() {
    for row in fx()["names"].as_array().unwrap() {
        let (i, o) = (row[0].as_str().unwrap(), row[1].as_str().unwrap());
        assert_eq!(clean_name(i, "file"), o, "input {i:?}");
    }
}

#[test]
fn clean_label_equals_js() {
    for row in fx()["labels"].as_array().unwrap() {
        let (i, o) = (row[0].as_str().unwrap(), row[1].as_str().unwrap());
        assert_eq!(clean_label(i, "Perangkat"), o, "input {i:?}");
    }
}

#[test]
fn classify_equals_js() {
    for row in fx()["classes"].as_array().unwrap() {
        let (n, c) = (row[0].as_str().unwrap(), row[1].as_str().unwrap());
        let r = classify(n, c);
        assert_eq!(
            (r.kind, r.mime.as_str(), r.ext.as_str()),
            (row[2].as_str().unwrap(), row[3].as_str().unwrap(), row[4].as_str().unwrap()),
            "input {n:?} {c:?}"
        );
    }
}

#[test]
fn format_bytes_equals_js() {
    for row in fx()["sizes"].as_array().unwrap() {
        let n = match &row[0] {
            Value::String(s) if s == "NaN" => f64::NAN,
            Value::String(s) if s == "Infinity" => f64::INFINITY,
            v => v.as_f64().unwrap(),
        };
        assert_eq!(format_bytes(n), row[1].as_str().unwrap(), "input {n}");
    }
}

#[test]
fn device_name_equals_js() {
    for row in fx()["devices"].as_array().unwrap() {
        let (ua, t) = (row[0].as_str().unwrap(), row[1].as_i64().unwrap() as i32);
        assert_eq!(device_name_from(ua, t), row[2].as_str().unwrap(), "ua {ua:?}");
    }
}
