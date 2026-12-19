// Uji aturan kedaluwarsa titipan Bagikan (static/js/sweep.js). Jalankan: node e2e/sweep-test.mjs
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
const { expired, TTL } = createRequire(import.meta.url)('../static/js/sweep.js');

const H = 3600 * 1000, now = 1_800_000_000_000;
assert.equal(TTL, 24 * H);
assert.equal(expired(now - 1 * H, now), false, 'baru 1 jam = belum kedaluwarsa');
assert.equal(expired(now - 23 * H, now), false);
assert.equal(expired(now - 24 * H - 1, now), true, 'lewat 24 jam = kedaluwarsa');
assert.equal(expired(now - 48 * H, now), true);
assert.equal(expired(String(now - 2 * H), now), false, 'header berupa string tetap terbaca');
assert.equal(expired(undefined, now), true, 'tanpa cap waktu = kedaluwarsa');
assert.equal(expired(null, now), true);
assert.equal(expired('abc', now), true);
assert.equal(expired(0, now), true);
assert.equal(expired(now + 5 * H, now), false, 'jam perangkat mundur: jangan hapus sembarangan');
assert.equal(expired(now - 2 * H, now, 1 * H), true, 'TTL kustom');
console.log('sweep-test: semua lolos');
