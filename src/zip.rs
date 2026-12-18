//! Pembuat ZIP "store" (tanpa kompresi) ditulis sendiri, lengkap dengan CRC32 (port js/zip.js).
//! Inti (`Crc32`, header, `build_bytes`) murni dan dites native (dicocokkan dengan `unzip`/zipfile);
//! `build_zip` membaca Blob per potongan 4 MB sehingga file besar tidak dimuat utuh ke memori WASM.
use std::collections::HashSet;

pub const MAX_TOTAL: u64 = 0xf000_0000;
pub const MAX_ENTRIES: usize = 65_000;
pub const TOO_BIG: &str = "Terlalu besar untuk satu ZIP (maks ±3,9 GB).";
const STEP: f64 = 4.0 * 1024.0 * 1024.0;

const fn make_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[n] = c;
        n += 1;
    }
    t
}
static TABLE: [u32; 256] = make_table();

/// CRC32 (IEEE) inkremental.
#[derive(Clone, Copy)]
pub struct Crc32(u32);

impl Default for Crc32 {
    fn default() -> Self {
        Crc32(0xffff_ffff)
    }
}

impl Crc32 {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn update(&mut self, data: &[u8]) {
        let mut c = self.0;
        for &b in data {
            c = TABLE[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
        }
        self.0 = c;
    }
    pub fn finish(self) -> u32 {
        self.0 ^ 0xffff_ffff
    }
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut c = Crc32::new();
    c.update(data);
    c.finish()
}

/// (time, date) format DOS dari komponen waktu lokal. Tahun < 1980 dijepit ke 1980.
pub fn dos_time(year: u32, month: u32, day: u32, hour: u32, min: u32, sec: u32) -> (u16, u16) {
    let time = (hour << 11) | (min << 5) | (sec >> 1);
    let date = ((year.max(1980) - 1980) << 9) | (month << 5) | day;
    (time as u16, date as u16)
}

/// Nama unik: "a.txt", "a (2).txt", "a (3).txt", ... (titik di indeks 0 bukan ekstensi).
pub fn unique_name(name: &str, used: &mut HashSet<String>) -> String {
    if used.insert(name.to_string()) {
        return name.to_string();
    }
    let (base, ext) = match name.rfind('.') {
        Some(d) if d > 0 => (&name[..d], &name[d..]),
        _ => (name, ""),
    };
    let mut i = 2;
    loop {
        let n = format!("{base} ({i}){ext}");
        if used.insert(n.clone()) {
            return n;
        }
        i += 1;
    }
}

fn p16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn p32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

/// Local file header (30 byte) + nama. Flag 0x0800 = nama UTF-8, metode 0 = store.
pub fn local_header(name: &[u8], crc: u32, size: u32, time: u16, date: u16) -> Vec<u8> {
    let mut v = Vec::with_capacity(30 + name.len());
    p32(&mut v, 0x0403_4b50);
    p16(&mut v, 20);
    p16(&mut v, 0x0800);
    p16(&mut v, 0);
    p16(&mut v, time);
    p16(&mut v, date);
    p32(&mut v, crc);
    p32(&mut v, size);
    p32(&mut v, size);
    p16(&mut v, name.len() as u16);
    p16(&mut v, 0);
    v.extend_from_slice(name);
    v
}

/// Central directory header (46 byte) + nama.
pub fn central_header(name: &[u8], crc: u32, size: u32, time: u16, date: u16, offset: u32) -> Vec<u8> {
    let mut v = Vec::with_capacity(46 + name.len());
    p32(&mut v, 0x0201_4b50);
    p16(&mut v, 20);
    p16(&mut v, 20);
    p16(&mut v, 0x0800);
    p16(&mut v, 0);
    p16(&mut v, time);
    p16(&mut v, date);
    p32(&mut v, crc);
    p32(&mut v, size);
    p32(&mut v, size);
    p16(&mut v, name.len() as u16);
    p16(&mut v, 0); // extra
    p16(&mut v, 0); // komentar
    p16(&mut v, 0); // disk
    p16(&mut v, 0); // atribut internal
    p32(&mut v, 0); // atribut eksternal
    p32(&mut v, offset);
    v.extend_from_slice(name);
    v
}

pub fn end_record(count: u16, central_size: u32, central_offset: u32) -> Vec<u8> {
    let mut v = Vec::with_capacity(22);
    p32(&mut v, 0x0605_4b50);
    p16(&mut v, 0);
    p16(&mut v, 0);
    p16(&mut v, count);
    p16(&mut v, count);
    p32(&mut v, central_size);
    p32(&mut v, central_offset);
    p16(&mut v, 0);
    v
}

pub fn check_limits(count: usize, total: u64) -> Result<(), String> {
    if total > MAX_TOTAL || count > MAX_ENTRIES {
        Err(TOO_BIG.to_string())
    } else {
        Ok(())
    }
}

/// ZIP lengkap di memori (untuk tes dan data kecil). `now` = (time, date) DOS.
pub fn build_bytes(entries: &[(String, Vec<u8>)], now: (u16, u16)) -> Result<Vec<u8>, String> {
    check_limits(entries.len(), entries.iter().map(|e| e.1.len() as u64).sum())?;
    let mut used = HashSet::new();
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in entries {
        let n = unique_name(name, &mut used);
        let crc = crc32(data);
        let offset = out.len() as u32;
        out.extend(local_header(n.as_bytes(), crc, data.len() as u32, now.0, now.1));
        out.extend_from_slice(data);
        central.extend(central_header(n.as_bytes(), crc, data.len() as u32, now.0, now.1, offset));
    }
    let (coff, csize) = (out.len() as u32, central.len() as u32);
    out.extend(central);
    out.extend(end_record(entries.len() as u16, csize, coff));
    Ok(out)
}

/// ZIP dari Blob: CRC dihitung per potongan 4 MB; isi Blob disambung langsung ke Blob hasil (tanpa salinan penuh).
pub async fn build_zip(entries: Vec<(String, web_sys::Blob)>, on_progress: Option<&dyn Fn(f64)>) -> Result<web_sys::Blob, String> {
    use js_sys::{Array, Uint8Array};
    use wasm_bindgen_futures::JsFuture;
    let js = |e: wasm_bindgen::JsValue| format!("{e:?}");
    check_limits(entries.len(), entries.iter().map(|e| e.1.size() as u64).sum())?;
    let d = js_sys::Date::new_0();
    let now = dos_time(d.get_full_year(), d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes(), d.get_seconds());
    let mut used = HashSet::new();
    let parts = Array::new();
    let mut central: Vec<u8> = Vec::new();
    let mut offset: u64 = 0;
    let total = entries.len().max(1) as f64;
    for (i, (name, blob)) in entries.iter().enumerate() {
        let n = unique_name(name, &mut used);
        let size = blob.size();
        let mut crc = Crc32::new();
        let mut o = 0.0;
        while o < size {
            let end = (o + STEP).min(size);
            let slice = blob.slice_with_f64_and_f64(o, end).map_err(js)?;
            let buf = JsFuture::from(slice.array_buffer()).await.map_err(js)?;
            crc.update(&Uint8Array::new(&buf).to_vec());
            o = end;
        }
        let crc = crc.finish();
        let lh = local_header(n.as_bytes(), crc, size as u32, now.0, now.1);
        let lh_len = lh.len() as u64;
        parts.push(&Uint8Array::from(lh.as_slice()));
        parts.push(blob);
        central.extend(central_header(n.as_bytes(), crc, size as u32, now.0, now.1, offset as u32));
        offset += lh_len + size as u64;
        if let Some(p) = on_progress {
            p((i + 1) as f64 / total);
        }
    }
    let csize = central.len() as u32;
    parts.push(&Uint8Array::from(central.as_slice()));
    parts.push(&Uint8Array::from(end_record(entries.len() as u16, csize, offset as u32).as_slice()));
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type("application/zip");
    web_sys::Blob::new_with_blob_sequence_and_options(&parts, &opts).map_err(js)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::Command;

    #[test]
    fn crc_known_vectors() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b"The quick brown fox jumps over the lazy dog"), 0x414f_a339);
        let mut c = Crc32::new();
        c.update(b"1234");
        c.update(b"56789");
        assert_eq!(c.finish(), 0xcbf4_3926);
    }

    #[test]
    fn unique_names() {
        let mut u = HashSet::new();
        assert_eq!(unique_name("a.txt", &mut u), "a.txt");
        assert_eq!(unique_name("a.txt", &mut u), "a (2).txt");
        assert_eq!(unique_name("a.txt", &mut u), "a (3).txt");
        assert_eq!(unique_name(".env", &mut u), ".env");
        assert_eq!(unique_name(".env", &mut u), ".env (2)");
        assert_eq!(unique_name("tanpa", &mut u), "tanpa");
        assert_eq!(unique_name("tanpa", &mut u), "tanpa (2)");
    }

    #[test]
    fn dos() {
        assert_eq!(dos_time(1980, 1, 1, 0, 0, 0), (0, 0x21));
        assert_eq!(dos_time(1970, 1, 1, 0, 0, 0).1, 0x21);
        let (t, d) = dos_time(2026, 12, 18, 13, 45, 31);
        assert_eq!(t, (13 << 11) | (45 << 5) | 15);
        assert_eq!(d, (46 << 9) | (12 << 5) | 18);
    }

    #[test]
    fn layout_sizes() {
        let z = build_bytes(&[("a".into(), vec![1, 2, 3])], (0, 0x21)).unwrap();
        assert_eq!(z.len(), 30 + 1 + 3 + 46 + 1 + 22);
        assert_eq!(&z[..4], &[0x50, 0x4b, 0x03, 0x04]);
        assert_eq!(&z[z.len() - 22..z.len() - 18], &[0x50, 0x4b, 0x05, 0x06]);
    }

    #[test]
    fn empty_zip_is_valid_end_record() {
        let z = build_bytes(&[], (0, 0x21)).unwrap();
        assert_eq!(z, end_record(0, 0, 0));
    }

    #[test]
    fn limits() {
        assert!(check_limits(65_001, 0).is_err());
        assert!(check_limits(1, MAX_TOTAL + 1).is_err());
        assert!(check_limits(65_000, MAX_TOTAL).is_ok());
    }

    /// Bukti sesungguhnya: arsip hasil kita dibaca `unzip` (bila ada) dan isinya sama persis byte-per-byte.
    #[test]
    fn real_unzip_roundtrip_with_empty_and_binary_and_utf8_names() {
        if Command::new("unzip").arg("-v").output().is_err() {
            eprintln!("unzip tidak tersedia, tes dilewati");
            return;
        }
        let big: Vec<u8> = (0..3_000_000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        let entries = vec![
            ("kosong.txt".to_string(), vec![]),
            ("biner.bin".to_string(), big.clone()),
            ("biner.bin".to_string(), vec![9u8; 10]),
            ("Foto Liburan é.jpg".to_string(), b"hello".to_vec()),
        ];
        let z = build_bytes(&entries, dos_time(2026, 12, 18, 10, 0, 0)).unwrap();
        let dir = std::env::temp_dir().join(format!("sl-zip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let zp = dir.join("t.zip");
        std::fs::File::create(&zp).unwrap().write_all(&z).unwrap();
        let t = Command::new("unzip").arg("-tq").arg(&zp).output().unwrap();
        assert!(t.status.success(), "unzip -t gagal: {}", String::from_utf8_lossy(&t.stdout));
        let out = dir.join("out");
        let x = Command::new("unzip").arg("-qq").arg("-o").arg(&zp).arg("-d").arg(&out).output().unwrap();
        assert!(x.status.success(), "{}", String::from_utf8_lossy(&x.stderr));
        assert_eq!(std::fs::read(out.join("kosong.txt")).unwrap().len(), 0);
        assert_eq!(std::fs::read(out.join("biner.bin")).unwrap(), big);
        assert_eq!(std::fs::read(out.join("biner (2).bin")).unwrap(), vec![9u8; 10]);
        assert_eq!(std::fs::read(out.join("Foto Liburan é.jpg")).unwrap(), b"hello");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
