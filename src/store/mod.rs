//! Penyimpanan sesi (IndexedDB) supaya riwayat tidak hilang saat refresh.
pub mod idb;
pub mod quota;
pub use idb::{del, drop_blob, load_all, patch, releasable, save, wipe, Meta, Stored};
