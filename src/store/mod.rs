//! Penyimpanan sesi (IndexedDB) supaya riwayat tidak hilang saat refresh.
pub mod idb;
pub use idb::{del, load_all, patch, save, wipe, Meta, Stored};
