/* Aturan kedaluwarsa titipan menu Bagikan. Dipakai sw.js lewat importScripts dan diuji di Node (e2e/sweep-test.mjs). */
(function (root) {
  var TTL = 24 * 60 * 60 * 1000; // 24 jam
  /* savedMs: nilai header X-Saved. Tanpa cap waktu yang valid = dianggap kedaluwarsa. */
  function expired(savedMs, nowMs, ttl) {
    var s = Number(savedMs);
    if (!isFinite(s) || s <= 0) return true;
    return nowMs - s > (ttl || TTL);
  }
  var api = { TTL: TTL, expired: expired };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.SLSweep = api;
})(typeof self !== 'undefined' ? self : this);
