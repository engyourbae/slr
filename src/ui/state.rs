//! Status tampilan global: layar aktif (beranda / menunggu / ruang) dan tab "Buat ruang | Gabung".
use leptos::*;
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Route {
    Home,
    Wait,
    Room,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Host,
    Join,
}

thread_local! {
    static ROUTE: Cell<Option<RwSignal<Route>>> = const { Cell::new(None) };
}

/// Dipanggil sekali di dalam root Leptos. Signal bersifat Copy, jadi disimpan agar kode imperatif ikut bisa mengganti layar.
pub fn init_signals() -> (RwSignal<Route>, RwSignal<Tab>) {
    let r = create_rw_signal(Route::Home);
    let t = create_rw_signal(Tab::Host);
    ROUTE.with(|c| c.set(Some(r)));
    (r, t)
}

pub fn route() -> Option<Route> {
    ROUTE.with(|c| c.get()).map(|s| s.get_untracked())
}

/// Padanan `show(view)`: ganti layar, sembunyikan pill di luar ruang, perbarui tombol Pasang, gulir ke atas.
pub fn show(r: Route) {
    if let Some(s) = ROUTE.with(|c| c.get()) {
        s.set(r);
    }
    if r != Route::Room {
        crate::util::dom::set_hidden("pill", true);
    }
    super::pwa::refresh_install();
    crate::util::dom::scroll_top();
}
