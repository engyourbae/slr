//! Acak kriptografis lewat `crypto.getRandomValues` (tanpa fallback ke Math.random: kode ruang dan id harus kuat).
use wasm_bindgen::JsValue;

pub fn random_bytes(n: usize) -> Result<Vec<u8>, JsValue> {
    let crypto = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?.crypto()?;
    let mut buf = vec![0u8; n];
    crypto.get_random_values_with_u8_array(&mut buf)?;
    Ok(buf)
}

/// Id acak heksadesimal (padanan `rid`): `bytes` byte -> `2*bytes` karakter.
pub fn rid(bytes: usize) -> Result<String, JsValue> {
    Ok(hex(&random_bytes(bytes)?))
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn hex_pads() {
        assert_eq!(super::hex(&[0, 1, 15, 16, 255]), "00010f10ff");
    }
}
