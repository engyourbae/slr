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

init().catch(function (e) {
  console.error('SyncLutio gagal memuat WASM', e);
  var m = document.querySelector('#preboot main');
  if (m) { var p = document.createElement('p'); p.className = 'muted'; p.textContent = 'Gagal memuat aplikasi. Muat ulang halaman, atau gunakan browser yang mendukung WebAssembly.'; m.prepend(p); }
});
