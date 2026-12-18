/* Dijalankan sinkron di <head> sebelum cat pertama: pasang tema (terang = utama) dan putuskan intro. */
(function () {
  var d = document.documentElement, t = 'light';
  try { var s = JSON.parse(localStorage.getItem('sl.theme')); if (s === 'dark') t = 'dark'; } catch (e) { /* abaikan */ }
  d.setAttribute('data-theme', t);
  var m = document.querySelector('meta[name="theme-color"]');
  if (m) m.setAttribute('content', t === 'dark' ? '#0a0c0f' : '#ffffff');
  try {
    // intro selalu tampil, kecuali saat refresh di dalam ruang (supaya langsung kembali ke ruang)
    if (sessionStorage.getItem('sl.room')) d.classList.add('no-intro');
  } catch (e) { /* abaikan */ }
})();
