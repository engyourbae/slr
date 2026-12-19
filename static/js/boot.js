/* Pemuat WASM (CSP: tanpa skrip inline). Path relatif terhadap halaman, jadi aman di sub-path GitHub Pages. */
import init from '../pkg/synclutio.js';
/* Mode lokal ketat: hanya terima kandidat ICE jaringan lokal (IP privat/link-local/mDNS bertipe host).
   Kandidat publik (srflx, relay, IPv4/IPv6 publik) dibuang, jadi perangkat di WiFi lain tidak bisa tersambung.
   Bendera window.__slStrict diisi dari Rust sebelum PeerJS membuat koneksi. */
(function () {
  var PC = window.RTCPeerConnection;
  if (!PC || PC.__slGuard) return;
  function lanIp(ip) {
    ip = String(ip || '').toLowerCase();
    if (/\.local$/.test(ip)) return true;
    var m = ip.match(/^(\d+)\.(\d+)\.(\d+)\.(\d+)$/);
    if (m) {
      var a = +m[1], b = +m[2];
      return a === 10 || (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168) || (a === 169 && b === 254);
    }
    return ip === '::1' || /^fe[89ab][0-9a-f]:/.test(ip) || /^f[cd][0-9a-f]{2}:/.test(ip);
  }
  function okCand(line) {
    var f = String(line || '').replace(/^a=/, '').trim().split(/\s+/);
    return f.length >= 8 && f[7] === 'host' && lanIp(f[4]);
  }
  var addIce = PC.prototype.addIceCandidate;
  PC.prototype.addIceCandidate = function (c) {
    if (window.__slStrict && c && c.candidate && !okCand(c.candidate)) return Promise.resolve();
    return addIce.apply(this, arguments);
  };
  var setRemote = PC.prototype.setRemoteDescription;
  PC.prototype.setRemoteDescription = function (d) {
    if (window.__slStrict && d && d.sdp) {
      var sdp = d.sdp.split(/\r?\n/).filter(function (l) {
        return l.indexOf('a=candidate:') !== 0 || okCand(l);
      }).join('\r\n');
      d = { type: d.type, sdp: sdp };
    }
    return setRemote.call(this, d);
  };
  PC.__slGuard = true;
})();

/* Perilaku layar: kunci zoom/cubit, matikan seleksi dan menu tekan-lama (kecuali kolom isian), tanpa tarik-untuk-refresh,
   muat ulang hanya lewat logo/nama, dan animasi pill status "MENUNGGU" -> "N TERHUBUNG". */
(function () {
  var D = document;
  function inField(t) {
    var el = t && t.nodeType === 1 ? t : t && t.parentElement;
    return !!(el && el.closest && el.closest('input,textarea,[contenteditable="true"]'));
  }
  ['gesturestart', 'gesturechange', 'gestureend'].forEach(function (n) {
    D.addEventListener(n, function (e) { e.preventDefault(); }, { passive: false });
  });
  D.addEventListener('touchmove', function (e) { if (e.touches && e.touches.length > 1) e.preventDefault(); }, { passive: false });
  D.addEventListener('wheel', function (e) { if (e.ctrlKey) e.preventDefault(); }, { passive: false });
  D.addEventListener('selectstart', function (e) { if (!inField(e.target)) e.preventDefault(); });
  D.addEventListener('contextmenu', function (e) { if (!inField(e.target)) e.preventDefault(); });
  D.addEventListener('dragstart', function (e) {
    var t = e.target && e.target.tagName;
    if (t === 'IMG' || t === 'A') e.preventDefault();
  });
  // satu-satunya cara muat ulang: ketuk logo atau tulisan SyncLutio
  D.addEventListener('click', function (e) {
    var a = e.target && e.target.closest && e.target.closest('a.brand');
    if (a) { e.preventDefault(); window.location.reload(); }
  });

  // pill: saat berubah dari "wait" (tengah atas layar) ke "on" (posisi di header), terbang lalu membaur ke posisinya
  var prev = null, first = null, timer = 0;
  function st(p) { return p.classList.contains('wait') ? 'wait' : p.classList.contains('on') ? 'on' : 'x'; }
  function note(p) {
    if (p.hidden) return;
    var s = st(p);
    if (s === 'wait') {
      first = p.getBoundingClientRect();
      clearTimeout(timer);
      timer = setTimeout(function () { if (st(p) === 'wait') first = p.getBoundingClientRect(); }, 600);
    }
    if (prev === 'wait' && s === 'on' && first && p.animate) {
      var last = p.getBoundingClientRect();
      var dx = first.left + first.width / 2 - (last.left + last.width / 2);
      var dy = first.top + first.height / 2 - (last.top + last.height / 2);
      p.animate([
        { transform: 'translate(' + dx + 'px,' + dy + 'px) scale(1.25)', opacity: 0.9, filter: 'blur(1.5px)', offset: 0 },
        { transform: 'translate(' + dx * 0.15 + 'px,' + dy * 0.15 + 'px) scale(1.08)', opacity: 1, filter: 'blur(0)', offset: 0.72 },
        { transform: 'translate(0,0) scale(0.96)', opacity: 1, offset: 0.88 },
        { transform: 'translate(0,0) scale(1)', opacity: 1, offset: 1 }
      ], { duration: 850, easing: 'cubic-bezier(.2,.8,.2,1)' });
      first = null;
      // kata "TERHUBUNG" tampil sebentar saat terbang, lalu masuk ke dalam kotak menyisakan "• N"
      p.setAttribute('data-peek', '1');
      setTimeout(function () { p.removeAttribute('data-peek'); }, 1700);
    }
    prev = s;
  }
  new MutationObserver(function (ms) {
    for (var i = 0; i < ms.length; i++) {
      var t = ms[i].target;
      if (t && t.id === 'pill') note(t);
    }
  }).observe(D.documentElement, { subtree: true, attributes: true, attributeFilter: ['class', 'hidden'] });
})();

/* Ganti tema: lingkaran halus menyebar dari tombol tema (View Transitions). Tanpa dukungan = langsung ganti. */
(function () {
  var passing = false;
  document.addEventListener('change', function (e) {
    var t = e.target;
    if (passing || !t || t.type !== 'radio' || t.name !== 'theme') return;
    if (!document.startViewTransition) return;
    e.stopImmediatePropagation();
    var el = (t.closest && t.closest('label')) || t;
    var r = el.getBoundingClientRect();
    var x = r.left + r.width / 2, y = r.top + r.height / 2;
    var W = window.innerWidth, H = window.innerHeight;
    var R = Math.hypot(Math.max(x, W - x), Math.max(y, H - y)) + 140;
    var root = document.documentElement;
    root.style.setProperty('--sl-x', x + 'px');
    root.style.setProperty('--sl-y', y + 'px');
    root.classList.add('theme-switching');
    var vt;
    try {
      vt = document.startViewTransition(function () {
        passing = true;
        try { t.dispatchEvent(new Event('change', { bubbles: true })); } finally { passing = false; }
      });
    } catch (err) {
      root.classList.remove('theme-switching');
      passing = true;
      try { t.dispatchEvent(new Event('change', { bubbles: true })); } finally { passing = false; }
      return;
    }
    vt.ready.then(function () {
      root.animate({ '--sl-r': ['0px', R + 'px'] },
        { duration: 900, easing: 'cubic-bezier(.4,0,.2,1)', fill: 'forwards', pseudoElement: '::view-transition-new(root)' });
    }).catch(function () { /* transisi dilewati */ });
    vt.finished.then(function () { root.classList.remove('theme-switching'); },
                     function () { root.classList.remove('theme-switching'); });
  }, true);
})();

/* Startup ringan: jsQR (cadangan pemindai) baru dimuat saat senggang atau sentuhan pertama, bukan saat start.
   Sapuan penyimpanan: minta service worker membersihkan cache lama dan titipan Bagikan yang kedaluwarsa. */
(function () {
  function loadJsqr() {
    if (window.jsQR || document.getElementById('jsqr')) return;
    var s = document.createElement('script');
    s.id = 'jsqr';
    s.src = 'js/vendor/jsqr.js';
    s.async = true;
    document.head.appendChild(s);
  }
  document.addEventListener('pointerdown', loadJsqr, { once: true, capture: true });
  function idle() {
    loadJsqr();
    try {
      if (navigator.serviceWorker && navigator.serviceWorker.controller) navigator.serviceWorker.controller.postMessage('sweep');
    } catch (e) { /* abaikan */ }
  }
  window.addEventListener('load', function () {
    if (window.requestIdleCallback) window.requestIdleCallback(idle, { timeout: 4000 });
    else setTimeout(idle, 2000);
  });
})();

init().catch(function (e) {
  console.error('SyncLutio gagal memuat WASM', e);
  var m = document.querySelector('#preboot main');
  if (m) { var p = document.createElement('p'); p.className = 'muted'; p.textContent = 'Gagal memuat aplikasi. Muat ulang halaman, atau gunakan browser yang mendukung WebAssembly.'; m.prepend(p); }
});
