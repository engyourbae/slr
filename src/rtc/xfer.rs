//! Mesin status transfer yang MURNI: status item, kecepatan (EMA), settle kirim, validasi terima. Dipakai Room (4B/4C)
//! dan dites native. Semua angka/teks sama dengan js/rtc.js lama.

/// Status item riwayat. String = nilai `data-state`/kelas yang dipakai UI.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Queue,
    Active,
    Done,
    Partial,
    Error,
    Cancel,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Queue => "queue",
            State::Active => "active",
            State::Done => "done",
            State::Partial => "partial",
            State::Error => "error",
            State::Cancel => "cancel",
        }
    }

    /// `active` atau `queue`: masih bisa dibatalkan.
    pub fn is_running(self) -> bool {
        matches!(self, State::Active | State::Queue)
    }
}

/// Id item masuk: `<linkId>:<msgId>`.
pub fn incoming_id(link_id: &str, msg_id: &str) -> String {
    format!("{link_id}:{msg_id}")
}

/// Persentase 0..=1; ukuran 0 langsung 1.
pub fn progress(bytes: f64, size: f64) -> f64 {
    if size > 0.0 {
        (bytes / size).min(1.0)
    } else {
        1.0
    }
}

/// Byte terkirim rata-rata per target (kirim ke banyak perangkat): jumlah / max(1, jumlah target).
pub fn outgoing_bytes(sent: impl IntoIterator<Item = f64>, targets: usize) -> f64 {
    sent.into_iter().sum::<f64>() / targets.max(1) as f64
}

/// Penghitung kecepatan: EMA 0,6/0,4, sampel tiap >= 400 ms.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Speed {
    lt: Option<f64>,
    lb: f64,
    pub bps: f64,
}

impl Speed {
    pub fn tick(&mut self, now_ms: f64, bytes: f64) {
        match self.lt {
            // JS: `!it.lt` (belum ada sampel atau 0)
            None => {
                self.lt = Some(now_ms);
                self.lb = bytes;
            }
            Some(t) if t == 0.0 => {
                self.lt = Some(now_ms);
                self.lb = bytes;
            }
            Some(t) if now_ms - t >= 400.0 => {
                let inst = (bytes - self.lb) / ((now_ms - t) / 1000.0);
                self.bps = if self.bps != 0.0 { self.bps * 0.6 + inst * 0.4 } else { inst };
                self.lt = Some(now_ms);
                self.lb = bytes;
            }
            Some(_) => {}
        }
    }

    pub fn reset(&mut self) {
        self.bps = 0.0;
    }
}

/// Hasil `_settle` untuk item keluar.
#[derive(Debug, Clone, PartialEq)]
pub enum Settle {
    /// Masih ada target yang belum selesai/gagal.
    Pending,
    Done,
    /// Sebagian berhasil: `(State::Partial, "N perangkat gagal")`.
    Partial { failed: usize },
    /// Semua gagal: `cancelled` menentukan `Cancel`/`Error`.
    Failed { cancelled: bool },
}

pub fn settle(done: usize, failed: usize, targets: usize, cancelled: bool) -> Settle {
    if done + failed < targets {
        Settle::Pending
    } else if failed == 0 {
        Settle::Done
    } else if done > 0 {
        Settle::Partial { failed }
    } else {
        Settle::Failed { cancelled }
    }
}

impl Settle {
    /// (status akhir, pesan galat) atau None bila masih Pending.
    pub fn outcome(&self) -> Option<(State, Option<String>)> {
        match self {
            Settle::Pending => None,
            Settle::Done => Some((State::Done, None)),
            Settle::Partial { failed } => Some((State::Partial, Some(format!("{failed} perangkat gagal")))),
            Settle::Failed { cancelled: true } => Some((State::Cancel, Some("Dibatalkan".into()))),
            Settle::Failed { cancelled: false } => Some((State::Error, Some("Gagal terkirim".into()))),
        }
    }
}

pub const ERR_OVERSIZE: &str = "Data melebihi ukuran yang dijanjikan";
pub const ERR_MISMATCH: &str = "Ukuran tidak cocok";
pub const ERR_INTERRUPTED: &str = "Terputus di tengah jalan";
pub const ERR_LINK_REPLACED: &str = "Koneksi diganti";
pub const ERR_LINK_LOST: &str = "Koneksi terputus";
pub const ERR_CANCEL_BY_SENDER: &str = "Dibatalkan pengirim";
pub const ERR_CANCEL: &str = "Dibatalkan";

/// Akumulator sisi penerima. Total byte tidak boleh melebihi `size`; saat `end` harus tepat sama.
#[derive(Debug, Clone, PartialEq)]
pub struct Incoming {
    pub size: f64,
    pub got: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chunk {
    Ok,
    /// Melebihi ukuran yang dijanjikan: kirim `abort`, item gagal dengan `ERR_OVERSIZE`.
    TooMuch,
}

impl Incoming {
    pub fn new(size: f64) -> Incoming {
        Incoming { size, got: 0.0 }
    }

    pub fn on_chunk(&mut self, len: usize) -> Chunk {
        self.got += len as f64;
        if self.got > self.size {
            Chunk::TooMuch
        } else {
            Chunk::Ok
        }
    }

    pub fn on_end(&self) -> Result<(), &'static str> {
        if self.got == self.size {
            Ok(())
        } else {
            Err(ERR_MISMATCH)
        }
    }
}

/// Potongan berikut pada `off` dengan ukuran `chunk` dari total `size`: (mulai, akhir) atau None bila selesai.
pub fn next_range(off: f64, size: f64, chunk: usize) -> Option<(f64, f64)> {
    if off >= size {
        None
    } else {
        Some((off, (off + chunk as f64).min(size)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_and_bytes() {
        assert_eq!(progress(50.0, 100.0), 0.5);
        assert_eq!(progress(150.0, 100.0), 1.0);
        assert_eq!(progress(0.0, 0.0), 1.0);
        assert_eq!(outgoing_bytes([100.0, 300.0], 2), 200.0);
        assert_eq!(outgoing_bytes([], 0), 0.0);
    }

    #[test]
    fn speed_ema() {
        let mut s = Speed::default();
        s.tick(1000.0, 0.0); // sampel awal
        s.tick(1200.0, 100.0); // < 400 ms: abaikan
        assert_eq!(s.bps, 0.0);
        s.tick(1500.0, 500.0); // 500 byte / 0,5 s = 1000
        assert_eq!(s.bps, 1000.0);
        s.tick(2000.0, 1500.0); // inst = 1000/0,5 = 2000 -> 1000*0,6 + 2000*0,4 = 1400
        assert!((s.bps - 1400.0).abs() < 1e-9);
        s.reset();
        assert_eq!(s.bps, 0.0);
    }

    #[test]
    fn speed_treats_zero_timestamp_as_unset() {
        let mut s = Speed::default();
        s.tick(0.0, 0.0);
        s.tick(10.0, 5.0); // lt == 0 -> diperlakukan belum ada sampel (seperti `!it.lt`)
        s.tick(500.0, 105.0);
        assert!((s.bps - (100.0 / 0.49)).abs() < 1e-9);
    }

    #[test]
    fn settle_matrix() {
        assert_eq!(settle(0, 0, 2, false), Settle::Pending);
        assert_eq!(settle(1, 0, 2, false), Settle::Pending);
        assert_eq!(settle(2, 0, 2, false).outcome(), Some((State::Done, None)));
        assert_eq!(settle(1, 1, 2, false).outcome(), Some((State::Partial, Some("1 perangkat gagal".into()))));
        assert_eq!(settle(0, 2, 2, false).outcome(), Some((State::Error, Some("Gagal terkirim".into()))));
        assert_eq!(settle(0, 2, 2, true).outcome(), Some((State::Cancel, Some("Dibatalkan".into()))));
        assert_eq!(settle(0, 0, 0, false).outcome(), Some((State::Done, None))); // tanpa target: selesai
        assert_eq!(settle(0, 0, 2, false).outcome(), None);
    }

    #[test]
    fn incoming_rules() {
        let mut i = Incoming::new(100.0);
        assert_eq!(i.on_chunk(60), Chunk::Ok);
        assert_eq!(i.on_end(), Err(ERR_MISMATCH));
        assert_eq!(i.on_chunk(40), Chunk::Ok); // tepat 100 masih boleh
        assert_eq!(i.on_end(), Ok(()));
        assert_eq!(i.on_chunk(1), Chunk::TooMuch);
        // file kosong: tanpa chunk, end langsung sah
        assert_eq!(Incoming::new(0.0).on_end(), Ok(()));
        assert_eq!(Incoming::new(0.0).on_chunk(1), Chunk::TooMuch);
    }

    #[test]
    fn ranges_cover_file_exactly() {
        let size = 150_000.0;
        let (mut off, mut total, mut n) = (0.0, 0.0, 0);
        while let Some((a, b)) = next_range(off, size, 65_536) {
            assert_eq!(a, off);
            total += b - a;
            off = b;
            n += 1;
        }
        assert_eq!((total, n), (size, 3));
        assert_eq!(next_range(0.0, 0.0, 65_536), None); // file kosong: tidak ada chunk
    }

    #[test]
    fn ids_and_states() {
        assert_eq!(incoming_id("synclutio-g-ab", "m1"), "synclutio-g-ab:m1");
        assert!(State::Queue.is_running() && State::Active.is_running() && !State::Done.is_running());
        assert_eq!(State::Partial.as_str(), "partial");
    }
}
