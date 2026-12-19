//! DIHASILKAN dari index.html lama oleh scripts/gen_shell.py, lalu diedit tangan.
//! Struktur DOM, class, dan id sengaja 1:1 dengan versi JS supaya css/app.css bekerja tanpa diubah.
use leptos::*;
use crate::ui::state::{Route, Tab};

/// Tautan lewati ke konten.
#[component]
#[allow(unused_variables)]
pub fn SkipLink() -> impl IntoView {
    let route = expect_context::<RwSignal<Route>>();
    let tab = expect_context::<RwSignal<Tab>>();
    view! {
        <a class="skip" href="#main">
            "Lewati ke konten"
        </a>
    }
}

/// Bilah atas: merek, pill status, Pasang, Keluar, Pengaturan.
#[component]
#[allow(unused_variables)]
pub fn Header() -> impl IntoView {
    let route = expect_context::<RwSignal<Route>>();
    let tab = expect_context::<RwSignal<Tab>>();
    view! {
        <header class="top">
            <div class="wrap top-in">
                <a class="brand" href="./" aria-label="SyncLutio, beranda">
                    <svg class="mark" viewBox="0 0 32 32" aria-hidden="true" inner_html=r#"<rect class="bg" width="32" height="32" rx="9"/><path class="a1" d="M9 11.5h13M18.5 8l3.5 3.5-3.5 3.5"/><path class="a2" d="M23 20.5H10M13.5 17L10 20.5l3.5 3.5"/>"#/>
                    <span class="brand-name">
                        "Sync"
                        <b>
                            "Lutio"
                        </b>
                    </span>
                    <span class="rust-tag">
                        "RUST"
                    </span>
                </a>
                <div class="top-r">
                    <span id="pill" class="pill" hidden=true/>
                    <button id="btn-install" class="btn sm" hidden=true type="button">
                        <svg class="i" inner_html=r##"<use href="#i-down"/>"##/>
                        <span>
                            "Pasang"
                        </span>
                    </button>
                    <button id="btn-leave-top" class="btn sm out-danger" hidden=move || route.get() != Route::Room type="button">
                        <svg class="i" inner_html=r##"<use href="#i-logout"/>"##/>
                        <span>
                            "Keluar"
                        </span>
                    </button>
                    <button id="btn-settings" class="icon-btn" type="button" aria-label="Pengaturan">
                        <svg class="i" inner_html=r##"<use href="#i-sliders"/>"##/>
                    </button>
                </div>
            </div>
        </header>
    }
}

/// Skeleton awal (tampil sampai app-ready).
#[component]
#[allow(unused_variables)]
pub fn SkelView() -> impl IntoView {
    let route = expect_context::<RwSignal<Route>>();
    let tab = expect_context::<RwSignal<Tab>>();
    view! {
        <section id="skel" class="view" aria-hidden="true">
            <div class="skel-grid">
                <div class="skel-stack">
                    <span class="sk r w-40 h-28"/>
                    <span class="sk w-100 h-28"/>
                    <span class="sk w-85 h-28"/>
                    <span class="sk w-70 h-14"/>
                    <span class="sk w-30 h-44"/>
                </div>
                <span class="sk w-100 h-260"/>
            </div>
            <div class="skel-stack mt">
                <span class="sk w-30 h-20"/>
                <span class="sk w-100 h-200"/>
            </div>
        </section>
    }
}

/// Beranda: hero, Mulai (tab), Kenapa aman (accordion).
#[component]
#[allow(unused_variables)]
pub fn HomeView() -> impl IntoView {
    let route = expect_context::<RwSignal<Route>>();
    let tab = expect_context::<RwSignal<Tab>>();
    view! {
        <section id="view-home" class="view" hidden=move || route.get() != Route::Home>
            <div class="hero">
                <div>
                    <p class="eyebrow mono">
                        <i/>
                        "HP · TABLET · LAPTOP · ICEBOARD"
                    </p>
                    <h1>
                        "Kirim file antar perangkat, "
                        <span class="hl">
                            "langsung dan aman."
                        </span>
                    </h1>
                    <p class="lede">
                        "Scan QR atau ketik kode. File berpindah langsung dari satu perangkat ke perangkat lain, tanpa akun dan tanpa singgah di server."
                    </p>
                    <ul class="trust">
                        <li>
                            <svg class="i" inner_html=r##"<use href="#i-lock"/>"##/>
                            "Terenkripsi"
                        </li>
                        <li>
                            <svg class="i" inner_html=r##"<use href="#i-link"/>"##/>
                            "Langsung"
                        </li>
                        <li>
                            <svg class="i" inner_html=r##"<use href="#i-shield"/>"##/>
                            "Seizin host"
                        </li>
                    </ul>
                </div>
                <div class="hero-v" aria-hidden="true">
                    <svg class="net" viewBox="0 0 320 240" inner_html=r##"
          <path class="ln" d="M62 56L160 120M258 56L160 120M62 184L160 120M258 184L160 120"/>
          <path class="fl" d="M62 56L160 120"/><path class="fl r" d="M258 56L160 120"/><path class="fl" d="M62 184L160 120"/><path class="fl r" d="M258 184L160 120"/>
          <circle class="nd" cx="62" cy="56" r="28"/><circle class="nd" cx="258" cy="56" r="28"/><circle class="nd" cx="62" cy="184" r="28"/><circle class="nd" cx="258" cy="184" r="28"/>
          <use class="ic" href="#i-phone" x="49" y="43" width="26" height="26"/><use class="ic" href="#i-tablet" x="245" y="43" width="26" height="26"/>
          <use class="ic" href="#i-laptop" x="49" y="171" width="26" height="26"/><use class="ic" href="#i-board" x="245" y="171" width="26" height="26"/>
          <text x="62" y="102" text-anchor="middle">HP</text><text x="258" y="102" text-anchor="middle">TABLET</text>
          <text x="62" y="230" text-anchor="middle">LAPTOP</text><text x="258" y="230" text-anchor="middle">ICEBOARD</text>
          <circle class="ring" cx="160" cy="120" r="30"/><circle class="core" cx="160" cy="120" r="30"/>
          <use class="core-i" href="#i-shield" x="145" y="105" width="30" height="30"/>
        "##/>
                </div>
            </div>
            <div class="sec">
                <span class="n mono">
                    "01"
                </span>
                <div>
                    <h2>
                        "Mulai"
                    </h2>
                    <p>
                        "Pilih peran perangkat ini."
                    </p>
                </div>
            </div>
            <div class="card start">
                <div class="start-h">
                    <div class="seg" role="tablist" aria-label="Peran perangkat">
                        <button id="tab-host" role="tab" aria-selected=move || (tab.get() == Tab::Host).to_string() aria-controls="pane-host" type="button" on:click=move |_| tab.set(Tab::Host)>
                            "Buat ruang"
                        </button>
                        <button id="tab-join" role="tab" aria-selected=move || (tab.get() == Tab::Join).to_string() aria-controls="pane-join" type="button" on:click=move |_| tab.set(Tab::Join)>
                            "Gabung"
                        </button>
                    </div>
                    <span class="muted">
                        "Perangkat pertama membuat, yang lain bergabung."
                    </span>
                </div>
                <div id="pane-host" class="pane" role="tabpanel" aria-labelledby="tab-host" hidden=move || tab.get() != Tab::Host>
                    <h3>
                        "Buat ruang baru"
                    </h3>
                    <p>
                        "Kamu mendapat kode enam karakter dan QR. Perangkat lain tinggal scan atau mengetik kodenya."
                    </p>
                    <button id="btn-host" class="btn primary lg" type="button">
                        <svg class="i" inner_html=r##"<use href="#i-qr"/>"##/>
                        "Buat ruang"
                    </button>
                </div>
                <div id="pane-join" class="pane" role="tabpanel" aria-labelledby="tab-join" hidden=move || tab.get() != Tab::Join>
                    <h3>
                        "Gabung ke ruang"
                    </h3>
                    <form id="join-form" autocomplete="off">
                        <label class="sr" for="code">
                            "Kode ruang 6 karakter"
                        </label>
                        <input id="code" class="code-input mono" inputmode="text" autocapitalize="characters" autocorrect="off" spellcheck="false" maxlength="7" placeholder="KODE123" enterkeyhint="go"/>
                        <div class="row form-row">
                            <button class="btn primary lg" type="submit">
                                "Gabung"
                            </button>
                            <button id="btn-scan" class="btn lg" type="button">
                                <svg class="i" inner_html=r##"<use href="#i-camera"/>"##/>
                                "Scan QR"
                            </button>
                        </div>
                    </form>
                    <p class="muted small">
                        "Iceboard atau perangkat tanpa kamera: ketik kodenya."
                    </p>
                </div>
            </div>
            <div id="aman" class="sec">
                <span class="n mono">
                    "02"
                </span>
                <div>
                    <h2>
                        "Kenapa aman"
                    </h2>
                    <p>
                        "Ketuk satu untuk melihat penjelasannya."
                    </p>
                </div>
            </div>
            <div class="acc" id="acc-home">
                <div class="acc-i">
                    <button class="acc-b" type="button" aria-expanded="false" aria-controls="p-1">
                        <span class="acc-ic">
                            <svg class="i" inner_html=r##"<use href="#i-link"/>"##/>
                        </span>
                        "Langsung antar-perangkat"
                        <svg class="i acc-ch" inner_html=r##"<use href="#i-chev"/>"##/>
                    </button>
                    <div class="acc-p" id="p-1">
                        <div class="acc-pi">
                            <p>
                                "File berjalan lewat sambungan peer-to-peer (WebRTC) dari satu perangkat ke perangkat lain, tidak diunggah dan tidak disimpan di server mana pun. Server perkenalan hanya mempertemukan dua perangkat, melihat kode ruang dan alamat jaringan, tetapi tidak pernah melihat isi file."
                            </p>
                        </div>
                    </div>
                </div>
                <div class="acc-i">
                    <button class="acc-b" type="button" aria-expanded="false" aria-controls="p-2">
                        <span class="acc-ic">
                            <svg class="i" inner_html=r##"<use href="#i-lock"/>"##/>
                        </span>
                        "Terenkripsi dan bisa diverifikasi"
                        <svg class="i acc-ch" inner_html=r##"<use href="#i-chev"/>"##/>
                    </button>
                    <div class="acc-p" id="p-2">
                        <div class="acc-pi">
                            <p>
                                "Seluruh data dienkripsi ujung ke ujung oleh WebRTC (DTLS). Tiap sambungan punya kode verifikasi 6 digit: kalau angkanya sama di dua layar, tidak ada pihak ketiga di tengah."
                            </p>
                        </div>
                    </div>
                </div>
                <div class="acc-i">
                    <button class="acc-b" type="button" aria-expanded="false" aria-controls="p-3">
                        <span class="acc-ic">
                            <svg class="i" inner_html=r##"<use href="#i-shield"/>"##/>
                        </span>
                        "Kamu yang memutuskan"
                        <svg class="i acc-ch" inner_html=r##"<use href="#i-chev"/>"##/>
                    </button>
                    <div class="acc-p" id="p-3">
                        <div class="acc-pi">
                            <p>
                                "Setiap perangkat yang ingin masuk harus kamu izinkan lebih dulu. Kode ruang acak dan dibuat baru setiap sesi. Perangkat yang sudah keluar harus minta izin lagi."
                            </p>
                        </div>
                    </div>
                </div>
                <div class="acc-i">
                    <button class="acc-b" type="button" aria-expanded="false" aria-controls="p-4">
                        <span class="acc-ic">
                            <svg class="i" inner_html=r##"<use href="#i-wifi"/>"##/>
                        </span>
                        "Satu WiFi"
                        <svg class="i acc-ch" inner_html=r##"<use href="#i-chev"/>"##/>
                    </button>
                    <div class="acc-p" id="p-4">
                        <div class="acc-pi">
                            <p>
                                "Biasanya tersambung lewat jaringan lokal, dan lencana di daftar perangkat menunjukkan jenis sambungannya. Aktifkan Mode lokal ketat di Pengaturan untuk membatasi ke jaringan yang sama. WiFi publik dengan AP isolation bisa memblokir sambungan langsung."
                            </p>
                        </div>
                    </div>
                </div>
                <div class="acc-i">
                    <button class="acc-b" type="button" aria-expanded="false" aria-controls="p-5">
                        <span class="acc-ic">
                            <svg class="i" inner_html=r##"<use href="#i-trash"/>"##/>
                        </span>
                        "Tanpa akun, hilang saat keluar"
                        <svg class="i acc-ch" inner_html=r##"<use href="#i-chev"/>"##/>
                    </button>
                    <div class="acc-p" id="p-5">
                        <div class="acc-pi">
                            <p>
                                "Tanpa login, iklan, cookie, atau analitik. Riwayat disimpan sementara di browser agar selamat dari refresh, lalu dihapus permanen saat kamu menekan Keluar."
                            </p>
                        </div>
                    </div>
                </div>
            </div>
        </section>
    }
}

/// Layar menunggu / menyambung dengan skeleton ruang.
#[component]
#[allow(unused_variables)]
pub fn WaitView() -> impl IntoView {
    let route = expect_context::<RwSignal<Route>>();
    let tab = expect_context::<RwSignal<Tab>>();
    view! {
        <section id="view-wait" class="view" hidden=move || route.get() != Route::Wait>
            <div class="wait-head">
                <p class="label mono" id="wait-label">
                    "MENGHUBUNGKAN"
                </p>
                <h2 id="wait-title">
                    "Menghubungkan…"
                </h2>
                <p class="muted" id="wait-text"/>
                <div class="row">
                    <button id="btn-wait-retry" class="btn primary" type="button" hidden=true>
                        "Coba lagi"
                    </button>
                    <button id="btn-wait-cancel" class="btn" type="button">
                        "Batal"
                    </button>
                </div>
            </div>
            <div class="skel-room" aria-hidden="true">
                <div class="skel-stack">
                    <div class="skel-tiles">
                        <span class="sk"/>
                        <span class="sk"/>
                        <span class="sk"/>
                        <span class="sk"/>
                        <span class="sk"/>
                        <span class="sk"/>
                    </div>
                    <span class="sk w-100 h-120"/>
                    <span class="sk w-100 h-56"/>
                </div>
                <div class="skel-stack">
                    <span class="sk w-30 h-20"/>
                    <span class="sk w-100 h-120"/>
                    <div class="skel-row">
                        <span class="sk sq"/>
                        <div class="skel-stack">
                            <span class="sk w-55 h-14"/>
                            <span class="sk w-30 h-10"/>
                        </div>
                    </div>
                    <div class="skel-row">
                        <span class="sk sq"/>
                        <div class="skel-stack">
                            <span class="sk w-40 h-14"/>
                            <span class="sk w-20 h-10"/>
                        </div>
                    </div>
                </div>
            </div>
        </section>
    }
}

/// Ruang: kode, QR, perangkat, kirim, riwayat.
#[component]
#[allow(unused_variables)]
pub fn RoomView() -> impl IntoView {
    let route = expect_context::<RwSignal<Route>>();
    let tab = expect_context::<RwSignal<Tab>>();
    view! {
        <section id="view-room" class="view" hidden=move || route.get() != Route::Room>
            <div class="room">
                <aside class="rail">
                    <div class="card code-card">
                        <div class="card-h">
                            <span class="label mono">
                                "KODE RUANG"
                            </span>
                            <span class="row">
                                <button id="btn-copylink" class="icon-btn sm" type="button" aria-label="Salin tautan undangan" title="Salin tautan undangan">
                                    <svg class="i" inner_html=r##"<use href="#i-link"/>"##/>
                                </button>
                                <button id="btn-share" class="icon-btn sm" type="button" aria-label="Bagikan" title="Bagikan" hidden=true>
                                    <svg class="i" inner_html=r##"<use href="#i-ext"/>"##/>
                                </button>
                            </span>
                        </div>
                        <button id="code-tiles" class="code" type="button" aria-label="Salin kode ruang"/>
                        <div class="acc flat" id="acc-qr">
                            <div class="acc-i" id="qr-item">
                                <button class="acc-b" type="button" aria-expanded="false" aria-controls="qr-p">
                                    <span>
                                        "Undang lewat QR"
                                    </span>
                                    <svg class="i acc-ch" inner_html=r##"<use href="#i-chev"/>"##/>
                                </button>
                                <div class="acc-p" id="qr-p">
                                    <div class="acc-pi">
                                        <div>
                                            <div id="qr" class="qr"/>
                                            <p class="muted small center">
                                                "Arahkan kamera HP atau tablet ke QR ini, atau ketik kodenya di perangkat lain."
                                            </p>
                                        </div>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>
                    <div class="card">
                        <div class="sec mini">
                            <div>
                                <h3>
                                    "Perangkat"
                                </h3>
                            </div>
                            <span id="dev-count" class="mono muted"/>
                        </div>
                        <ul id="devices" class="devices"/>
                        <p id="dev-empty" class="muted small">
                            "Belum ada perangkat lain. Buka “Undang lewat QR” lalu scan dari perangkat kedua."
                        </p>
                        <div id="dev-verify" class="acc flat" hidden=true>
                            <div class="acc-i">
                                <button class="acc-b" type="button" aria-expanded="false" aria-controls="ver-p">
                                    <span>
                                        "Cara cek kode verifikasi"
                                    </span>
                                    <svg class="i acc-ch" inner_html=r##"<use href="#i-chev"/>"##/>
                                </button>
                                <div class="acc-p" id="ver-p">
                                    <div class="acc-pi">
                                        <p>
                                            "Di bawah nama tiap perangkat ada kode 6 digit. Bandingkan dengan yang tampil di layar perangkat itu. Kalau sama, sambungan aman. Kalau beda, keluar lalu buat ruang baru."
                                        </p>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>
                </aside>
                <section class="stage">
                    <div class="sec">
                        <span class="n mono">
                            "01"
                        </span>
                        <div>
                            <h2>
                                "Kirim"
                            </h2>
                            <p>
                                "Tarik file ke kotak, atau tulis teks dan tautan."
                            </p>
                        </div>
                    </div>
                    <div class="send-bar" id="send-bar" hidden=true>
                        <p class="label mono">
                            "KE"
                        </p>
                        <div id="targets" class="targets" role="group" aria-label="Pilih tujuan"/>
                    </div>
                    <div id="shared-tray" class="tray" hidden=true>
                        <p>
                            <b id="tray-n"/>
                            " file dari menu Bagikan siap dikirim."
                        </p>
                        <div class="row">
                            <button id="tray-send" class="btn primary sm" type="button">
                                "Kirim"
                            </button>
                            <button id="tray-drop" class="btn ghost sm" type="button">
                                "Buang"
                            </button>
                        </div>
                    </div>
                    <div id="drop" class="drop" tabindex="0" role="button" aria-label="Pilih file untuk dikirim">
                        <svg class="i xl" inner_html=r##"<use href="#i-up"/>"##/>
                        <p class="drop-t">
                            "Tarik file ke sini"
                        </p>
                        <p class="muted small">
                            "atau pilih dari perangkat ini. Boleh banyak file, tanpa batas ukuran. Ctrl+V untuk menempel gambar."
                        </p>
                        <div class="row center">
                            <button id="pick-files" class="btn primary" type="button">
                                <svg class="i" inner_html=r##"<use href="#i-file"/>"##/>
                                "File"
                            </button>
                            <button id="pick-media" class="btn" type="button">
                                <svg class="i" inner_html=r##"<use href="#i-image"/>"##/>
                                "Foto & video"
                            </button>
                            <button id="pick-cam" class="btn touch-only" type="button">
                                <svg class="i" inner_html=r##"<use href="#i-camera"/>"##/>
                                "Kamera"
                            </button>
                        </div>
                        <input id="in-files" type="file" multiple=true hidden=true/>
                        <input id="in-media" type="file" accept="image/*,video/*,audio/*" multiple=true hidden=true/>
                        <input id="in-cam" type="file" accept="image/*,video/*" capture="environment" hidden=true/>
                    </div>
                    <form id="text-form" class="textbox">
                        <label class="sr" for="text-in">
                            "Kirim teks atau tautan"
                        </label>
                        <textarea id="text-in" rows="1" maxlength="20000" placeholder="Kirim teks atau tautan…"/>
                        <button class="btn sm primary" type="submit">
                            <svg class="i" inner_html=r##"<use href="#i-send"/>"##/>
                            "Kirim"
                        </button>
                    </form>
                    <div class="sec">
                        <span class="n mono">
                            "02"
                        </span>
                        <div>
                            <h3>
                                "Riwayat "
                                <span id="item-count" class="mono muted"/>
                            </h3>
                            <p>
                                "Preview dan unduh. Semua hilang permanen saat kamu keluar."
                            </p>
                        </div>
                        <div class="row">
                            <button id="btn-zip" class="btn sm" type="button" hidden=true>
                                <svg class="i" inner_html=r##"<use href="#i-zip"/>"##/>
                                "Unduh semua"
                            </button>
                            <button id="btn-clear" class="btn sm ghost" type="button" hidden=true>
                                "Bersihkan"
                            </button>
                        </div>
                    </div>
                    <ul id="items" class="items"/>
                    <div id="empty" class="empty">
                        <p>
                            "Belum ada yang dikirim."
                        </p>
                        <p class="muted small">
                            "File yang masuk dan keluar tampil di sini."
                        </p>
                    </div>
                </section>
            </div>
        </section>
    }
}

/// Kaki halaman.
#[component]
#[allow(unused_variables)]
pub fn Footer() -> impl IntoView {
    let route = expect_context::<RwSignal<Route>>();
    let tab = expect_context::<RwSignal<Tab>>();
    view! {
        <footer class="foot wrap">
            <span class="mono">
                "SyncLutio "
                <span id="ver">
                    {concat!("v", env!("CARGO_PKG_VERSION"))}
                </span>
            </span>
            <span>
                "Kode terbuka · tanpa pelacak · "
                <a href="#dlg-safe" id="foot-safe" hidden=move || route.get() != Route::Home>
                    "keamanan"
                </a>
            </span>
        </footer>
    }
}

/// Dialog #dlg-scan.
#[component]
#[allow(unused_variables)]
pub fn DlgScan() -> impl IntoView {
    let route = expect_context::<RwSignal<Route>>();
    let tab = expect_context::<RwSignal<Tab>>();
    view! {
        <dialog id="dlg-scan" class="dlg">
            <div class="dlg-h">
                <h3>
                    "Scan QR ruang"
                </h3>
                <button class="icon-btn" data-close="" type="button" aria-label="Tutup">
                    <svg class="i" inner_html=r##"<use href="#i-x"/>"##/>
                </button>
            </div>
            <div class="scan">
                <video id="scan-video" muted=true playsinline=true/>
                <i class="frame"/>
            </div>
            <p id="scan-msg" class="muted small center">
                "Arahkan kamera ke QR yang tampil di layar perangkat host."
            </p>
        </dialog>
    }
}

/// Dialog #dlg-ask.
#[component]
#[allow(unused_variables)]
pub fn DlgAsk() -> impl IntoView {
    let route = expect_context::<RwSignal<Route>>();
    let tab = expect_context::<RwSignal<Tab>>();
    view! {
        <dialog id="dlg-ask" class="dlg sm">
            <div class="dlg-h">
                <h3>
                    "Izinkan perangkat ini?"
                </h3>
            </div>
            <div class="ask">
                <svg class="i xl" inner_html=r##"<use href="#i-phone"/>"##/>
                <p>
                    <b id="ask-name"/>
                    " ingin bergabung ke ruangmu."
                </p>
                <div class="sas-box">
                    <span class="label mono">
                        "KODE VERIFIKASI"
                    </span>
                    <b id="ask-sas" class="sas mono"/>
                </div>
                <p class="muted small">
                    "Pastikan kode ini sama dengan yang tampil di perangkat itu. Izinkan hanya jika itu perangkatmu atau orang yang kamu kenal."
                </p>
                <div class="row center">
                    <button id="ask-no" class="btn" type="button">
                        "Tolak"
                    </button>
                    <button id="ask-yes" class="btn primary" type="button">
                        "Izinkan"
                    </button>
                </div>
            </div>
        </dialog>
    }
}

/// Dialog #dlg-prev.
#[component]
#[allow(unused_variables)]
pub fn DlgPrev() -> impl IntoView {
    let route = expect_context::<RwSignal<Route>>();
    let tab = expect_context::<RwSignal<Tab>>();
    view! {
        <dialog id="dlg-prev" class="dlg big">
            <div class="dlg-h">
                <div class="prev-title">
                    <h3 id="prev-name"/>
                    <p id="prev-meta" class="mono muted small"/>
                </div>
                <div class="row">
                    <button id="prev-dl" class="btn sm primary" type="button">
                        <svg class="i" inner_html=r##"<use href="#i-down"/>"##/>
                        "Unduh"
                    </button>
                    <button class="icon-btn" data-close="" type="button" aria-label="Tutup">
                        <svg class="i" inner_html=r##"<use href="#i-x"/>"##/>
                    </button>
                </div>
            </div>
            <div id="prev-stage" class="prev-stage"/>
            <div class="prev-nav">
                <button id="prev-l" class="icon-btn" type="button" aria-label="Sebelumnya">
                    <svg class="i" inner_html=r##"<use href="#i-left"/>"##/>
                </button>
                <span id="prev-pos" class="mono muted small"/>
                <button id="prev-r" class="icon-btn" type="button" aria-label="Berikutnya">
                    <svg class="i" inner_html=r##"<use href="#i-right"/>"##/>
                </button>
            </div>
        </dialog>
    }
}

/// Dialog #dlg-leave.
#[component]
#[allow(unused_variables)]
pub fn DlgLeave() -> impl IntoView {
    let route = expect_context::<RwSignal<Route>>();
    let tab = expect_context::<RwSignal<Tab>>();
    view! {
        <dialog id="dlg-leave" class="dlg sm">
            <div class="dlg-h">
                <h3>
                    "Keluar dari ruang?"
                </h3>
            </div>
            <div class="leave">
                <div id="lv-warn" class="warn" hidden=true>
                    <svg class="i" inner_html=r##"<use href="#i-alert"/>"##/>
                    <div>
                        <b id="lv-n"/>
                        <ul id="lv-list"/>
                    </div>
                </div>
                <p id="lv-text" class="muted"/>
                <div class="lv-actions">
                    <button id="lv-dl" class="btn primary" type="button" hidden=true>
                        <svg class="i" inner_html=r##"<use href="#i-down"/>"##/>
                        "Unduh dulu"
                    </button>
                    <button id="lv-go" class="btn danger" type="button">
                        <svg class="i" inner_html=r##"<use href="#i-logout"/>"##/>
                        <span id="lv-go-t">
                            "Keluar & hapus"
                        </span>
                    </button>
                    <button id="lv-cancel" class="btn ghost" type="button">
                        "Batal"
                    </button>
                </div>
            </div>
        </dialog>
    }
}

/// Dialog #dlg-kick (konfirmasi host mengeluarkan tamu; pengganti window.confirm bawaan browser).
#[component]
pub fn DlgKick() -> impl IntoView {
    view! {
        <dialog id="dlg-kick" class="dlg sm">
            <div class="dlg-h">
                <h3>
                    "Keluarkan perangkat?"
                </h3>
            </div>
            <div class="ask">
                <svg class="i xl" inner_html=r##"<use href="#i-logout"/>"##/>
                <p>
                    <b id="kick-name"/>
                    " akan dikeluarkan dari ruang."
                </p>
                <p class="muted small">
                    "Perangkat itu langsung terputus dan harus meminta izin lagi untuk bergabung."
                </p>
                <div class="row center">
                    <button id="kick-no" class="btn" type="button">
                        "Batal"
                    </button>
                    <button id="kick-go" class="btn danger" type="button">
                        "Keluarkan"
                    </button>
                </div>
            </div>
        </dialog>
    }
}

/// Dialog #dlg-install.
#[component]
#[allow(unused_variables)]
pub fn DlgInstall() -> impl IntoView {
    let route = expect_context::<RwSignal<Route>>();
    let tab = expect_context::<RwSignal<Tab>>();
    view! {
        <dialog id="dlg-install" class="dlg sm">
            <div class="dlg-h">
                <h3>
                    "Pasang SyncLutio"
                </h3>
                <button class="icon-btn" data-close="" type="button" aria-label="Tutup">
                    <svg class="i" inner_html=r##"<use href="#i-x"/>"##/>
                </button>
            </div>
            <div class="inst">
                <div class="inst-hero">
                    <svg class="mark" viewBox="0 0 32 32" aria-hidden="true" inner_html=r#"<rect class="bg" width="32" height="32" rx="9"/><path class="a1" d="M9 11.5h13M18.5 8l3.5 3.5-3.5 3.5"/><path class="a2" d="M23 20.5H10M13.5 17L10 20.5l3.5 3.5"/>"#/>
                    <div>
                        <b>
                            "SyncLutio "
                            <span class="rust-tag">
                                "RUST"
                            </span>
                        </b>
                        <span class="muted small">
                            "Aplikasi web · gratis · tanpa akun"
                        </span>
                    </div>
                </div>
                <ul class="inst-list">
                    <li>
                        <svg class="i" inner_html=r##"<use href="#i-check"/>"##/>
                        "Buka dari layar utama, seperti aplikasi biasa"
                    </li>
                    <li>
                        <svg class="i" inner_html=r##"<use href="#i-check"/>"##/>
                        "Terima file langsung lewat menu Bagikan (Android)"
                    </li>
                    <li>
                        <svg class="i" inner_html=r##"<use href="#i-check"/>"##/>
                        "Ringan, tanpa toko aplikasi dan tanpa pelacak"
                    </li>
                </ul>
                <ol id="inst-ios" hidden=true>
                    <li>
                        "Ketuk tombol Bagikan di Safari."
                    </li>
                    <li>
                        "Pilih “Tambahkan ke Layar Utama”."
                    </li>
                </ol>
                <div class="row">
                    <button id="inst-no" class="btn" type="button">
                        "Nanti saja"
                    </button>
                    <button id="inst-go" class="btn primary grow" type="button">
                        "Pasang sekarang"
                    </button>
                </div>
            </div>
        </dialog>
    }
}

/// Dialog #dlg-set.
#[component]
#[allow(unused_variables)]
pub fn DlgSet() -> impl IntoView {
    let route = expect_context::<RwSignal<Route>>();
    let tab = expect_context::<RwSignal<Tab>>();
    view! {
        <dialog id="dlg-set" class="dlg sm">
            <div class="dlg-h">
                <h3>
                    "Pengaturan"
                </h3>
                <button class="icon-btn" data-close="" type="button" aria-label="Tutup">
                    <svg class="i" inner_html=r##"<use href="#i-x"/>"##/>
                </button>
            </div>
            <form class="set" id="set-form" method="dialog">
                <div class="field">
                    <span>
                        "Tema"
                    </span>
                    <div class="seg" role="radiogroup" aria-label="Tema">
                        <label>
                            <input type="radio" name="theme" value="light"/>
                            <span>
                                "Terang"
                            </span>
                        </label>
                        <label>
                            <input type="radio" name="theme" value="dark"/>
                            <span>
                                "Gelap"
                            </span>
                        </label>
                    </div>
                </div>
                <label class="field">
                    <span>
                        "Nama perangkat"
                    </span>
                    <input id="set-name" type="text" maxlength="32" autocomplete="off" placeholder="Contoh: Tablet Budi"/>
                </label>
                <label class="switch">
                    <input id="set-approve" type="checkbox"/>
                    <span>
                        <b>
                            "Setujui perangkat baru"
                        </b>
                        <em>
                            "Host harus menekan Izinkan sebelum perangkat lain masuk."
                        </em>
                    </span>
                </label>
                <label class="switch">
                    <input id="set-strict" type="checkbox"/>
                    <span>
                        <b>
                            "Mode lokal ketat"
                        </b>
                        <em>
                            "Hanya sambungan di jaringan yang sama, tanpa server STUN. Lebih privat, tetapi bisa gagal di jaringan tertentu."
                        </em>
                    </span>
                </label>
                <p class="muted small">
                    "Nama dan mode berlaku untuk ruang berikutnya."
                </p>
                <div class="row">
                    <button class="btn primary grow" type="submit">
                        "Simpan"
                    </button>
                </div>
            </form>
        </dialog>
    }
}

/// Wadah toast di tengah layar.
#[component]
#[allow(unused_variables)]
pub fn Toasts() -> impl IntoView {
    let route = expect_context::<RwSignal<Route>>();
    let tab = expect_context::<RwSignal<Tab>>();
    view! {
        <div id="toasts" class="toasts" role="status" aria-live="polite"/>
    }
}

/// Dialog #dlg-confirm: konfirmasi kustom (hapus, bersihkan, unduh) pengganti confirm() bawaan browser.
#[component]
pub fn DlgConfirm() -> impl IntoView {
    view! {
        <dialog id="dlg-confirm" class="dlg sm">
            <div class="dlg-h">
                <h3 id="cf-title"/>
            </div>
            <div class="ask">
                <svg class="i xl" inner_html=r##"<use id="cf-use" href="#i-alert"/>"##/>
                <p id="cf-text" class="cf-text"/>
                <div class="row center">
                    <button id="cf-no" class="btn" type="button">
                        "Batal"
                    </button>
                    <button id="cf-go" class="btn danger" type="button">
                        <span id="cf-go-t"/>
                    </button>
                </div>
            </div>
        </dialog>
    }
}

/// Dialog #dlg-safe: keamanan, kredit, dan lisensi (layar penuh).
#[component]
pub fn DlgSafe() -> impl IntoView {
    view! {
        <dialog id="dlg-safe" class="dlg full">
            <div class="dlg-h">
                <h3>
                    "Keamanan, kredit & lisensi"
                </h3>
                <button class="icon-btn" data-close="" type="button" aria-label="Tutup">
                    <svg class="i" inner_html=r##"<use href="#i-x"/>"##/>
                </button>
            </div>
            <div class="safe-body">
                <div class="safe-in">
                    <section class="safe-sec">
                        <h4>
                            <svg class="i" inner_html=r##"<use href="#i-shield"/>"##/>
                            "Keamanan"
                        </h4>
                        <ul>
                            <li>
                                "File dikirim langsung dari perangkat ke perangkat lewat WebRTC. Tidak diunggah dan tidak disimpan di server mana pun."
                            </li>
                            <li>
                                "Semua data dienkripsi ujung ke ujung (DTLS). Bandingkan kode verifikasi 6 digit di kedua layar; kalau sama, tidak ada pihak ketiga di tengah."
                            </li>
                            <li>
                                "Setiap perangkat harus diizinkan host. Kode ruang acak dan dibuat baru tiap sesi."
                            </li>
                            <li>
                                "Server perkenalan (PeerJS) hanya mempertemukan dua perangkat. Ia melihat kode ruang dan alamat jaringan, tidak pernah isi file."
                            </li>
                            <li>
                                "Mode lokal ketat membatasi sambungan ke WiFi yang sama, tanpa server STUN."
                            </li>
                            <li>
                                "Riwayat sesi hanya ada di perangkatmu dan dihapus permanen saat kamu keluar dari ruang."
                            </li>
                            <li>
                                "Tanpa akun, tanpa iklan, tanpa pelacak."
                            </li>
                        </ul>
                    </section>
                    <section class="safe-sec">
                        <h4>
                            <svg class="i" inner_html=r##"<use href="#i-link"/>"##/>
                            "Kredit"
                        </h4>
                        <p>
                            "SyncLutio Rust dibuat oleh Daeng Tio Waldi (engyourbae), ditulis dalam Rust dan WebAssembly."
                        </p>
                        <ul>
                            <li>
                                "Rust, Leptos, wasm-bindgen, dan crate qrcode (MIT / Apache-2.0)"
                            </li>
                            <li>
                                "PeerJS 1.5.5 (MIT) untuk perkenalan antar perangkat"
                            </li>
                            <li>
                                "jsQR (Apache-2.0) untuk pemindai QR"
                            </li>
                            <li>
                                "Font Plus Jakarta Sans, JetBrains Mono, dan Bricolage Grotesque (SIL Open Font License 1.1)"
                            </li>
                        </ul>
                    </section>
                    <section class="safe-sec">
                        <h4>
                            <svg class="i" inner_html=r##"<use href="#i-doc"/>"##/>
                            "Lisensi"
                        </h4>
                        <p>
                            "SyncLutio Rust dirilis dengan Lisensi MIT."
                        </p>
                        <pre class="mono small safe-lic">
                            "Copyright (c) 2026 Daeng Tio Waldi\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."
                        </pre>
                    </section>
                </div>
            </div>
        </dialog>
    }
}

/// Semua dialog berurutan seperti di HTML lama.
#[component]
pub fn Dialogs() -> impl IntoView {
    view! {
        <DlgScan/>
        <DlgAsk/>
        <DlgPrev/>
        <DlgLeave/>
        <DlgKick/>
        <DlgInstall/>
        <DlgSet/>
        <DlgSafe/>
        <DlgConfirm/>
    }
}
