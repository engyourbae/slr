// E2E Playwright untuk aplikasi produksi `dist/` (TAHAP 7).
// - Mode default (tanpa internet broker): uji DOM, tema, pengaturan, accordion, PWA SW, tombol Pasang hanya di beranda, validasi gabung, #join=.
// - Mode penuh P2P (`E2E_LIVE=1`): uji dua halaman lewat broker PeerJS publik (`0.peerjs.com`):
//   persetujuan host, SAS sama di dua ujung, kirim 6 file (0 B..25 MiB) cek SHA-256 via download,
//   refresh tamu & host tetap di ruang + riwayat bertahan (tamu disetujui masuk tanpa izin ulang),
//   keluar menghapus IndexedDB, sessionStorage, dan Cache Storage `synclutio-share`.
// Pemakaian:
//   scripts/build.sh
//   node e2e/app-e2e.mjs                  # uji lokal tanpa broker publik
//   E2E_LIVE=1 node e2e/app-e2e.mjs       # uji P2P penuh (butuh akses 0.peerjs.com)
// Catatan: untuk uji P2P offline terhadap PeerServer lokal gunakan `scripts/build-selftest.sh && node e2e/room-selftest.mjs`.
import http from 'node:http';
import { readFileSync, existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve, extname } from 'node:path';
import { createHash } from 'node:crypto';

const require = createRequire(import.meta.url);
const load = n => { try { return require(n); } catch { return require(join(process.env.NODE_PATH_EXTRA || '/opt/npm-global/lib/node_modules', n)); } };
const { chromium } = load('playwright');

const DIST = resolve(process.env.DIST_DIR || 'dist');
const LIVE = process.env.E2E_LIVE === '1';
if (!existsSync(join(DIST, 'index.html')) || !existsSync(join(DIST, 'pkg/synclutio_bg.wasm'))) {
  console.error('jalankan scripts/build.sh dulu (dist/ belum ada)');
  process.exit(2);
}

const types = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.wasm': 'application/wasm',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.woff2': 'font/woff2',
  '.webmanifest': 'application/manifest+json',
  '.json': 'application/json',
  '.xml': 'application/xml',
  '.txt': 'text/plain',
};

const web = http.createServer((req, res) => {
  const u = (req.url || '/').split('?')[0];
  const rel = u === '/' ? 'index.html' : u.replace(/^\/+/, '');
  const f = join(DIST, rel);
  if (!f.startsWith(DIST) || !existsSync(f)) { res.statusCode = 404; return res.end(); }
  res.setHeader('content-type', types[extname(f)] || 'application/octet-stream');
  res.end(readFileSync(f));
}).listen(0, '127.0.0.1');
await new Promise(r => web.once('listening', r));
const origin = `http://localhost:${web.address().port}`;

const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || undefined,
  args: ['--no-sandbox', '--disable-features=WebRtcHideLocalIpsWithMdns'],
});

let fail = 0;
const ok = (c, m) => { console.log((c ? 'OK   ' : 'GAGAL') + ' ' + m); if (!c) fail++; };

async function waitPage(ctx) {
  const p = await ctx.newPage();
  p.on('pageerror', e => console.log('  [pageerror]', e.message));
  p.on('console', m => { if (m.type() === 'error') console.log('  [console.error]', m.text()); });
  await p.goto(origin);
  await p.waitForFunction(() => document.documentElement.classList.contains('app-ready'), null, { timeout: 20000 });
  return p;
}

function makeBuf(len, seed) {
  const b = Buffer.alloc(len);
  for (let i = 0; i < len; i++) b[i] = (seed * 37 + i * 131 + (i >> 8)) & 0xff;
  return b;
}

const sha256 = buf => createHash('sha256').update(buf).digest('hex');

async function checkWiped(page, label) {
  const state = await page.evaluate(async () => {
    const sess = sessionStorage.getItem('sl.room');
    const cacheExists = typeof caches !== 'undefined' ? await caches.has('synclutio-share') : false;
    const dbs = indexedDB.databases ? await indexedDB.databases() : [];
    const hasDb = dbs.some(d => d.name === 'synclutio-session');
    return { sess, cacheExists, hasDb };
  });
  ok(state.sess === null, `${label}: sessionStorage sl.room terhapus`);
  ok(!state.cacheExists, `${label}: Cache synclutio-share terhapus`);
  ok(!state.hasDb, `${label}: IndexedDB synclutio-session terhapus`);
}

try {
  // 1. Uji UI & PWA lokal (tanpa broker)
  const ctxA = await browser.newContext({ acceptDownloads: true });
  const a = await waitPage(ctxA);
  const swReg = await a.evaluate(async () => {
    if (!('serviceWorker' in navigator)) return false;
    await navigator.serviceWorker.ready;
    return Boolean(navigator.serviceWorker.controller || (await navigator.serviceWorker.getRegistrations()).length);
  }).catch(() => false);
  ok(swReg, 'service worker terdaftar');

  // Accordion eksklusif
  const accState = await a.evaluate(() => {
    const items = [...document.querySelectorAll('#acc-home .acc-i')];
    items[0].querySelector('.acc-b').click();
    items[2].querySelector('.acc-b').click();
    return items.map(i => i.classList.contains('open') ? '1' : '0').join('');
  });
  ok(accState === '00100', `accordion eksklusif (${accState})`);

  // Tema gelap tersimpan
  await a.click('#btn-settings');
  await a.click('input[name="theme"][value="dark"]');
  await a.keyboard.press('Escape');
  const darkOk = await a.evaluate(() =>
    document.documentElement.getAttribute('data-theme') === 'dark' &&
    localStorage.getItem('sl.theme') === '"dark"'
  );
  ok(darkOk, 'tema gelap diterapkan dan tersimpan');

  // Validasi kode ruang pendek
  await a.click('#tab-join');
  await a.fill('#code', 'AB12');
  await a.click('#join-form button[type="submit"]');
  const warnToast = await a.waitForSelector('#toasts .toast.bad', { timeout: 5000 }).then(() => true).catch(() => false);
  ok(warnToast, 'validasi kode ruang pendek menampilkan toast galat');

  // Verifikasi tombol Pasang tersembunyi di luar beranda (mis. saat layar wait)
  await a.evaluate(() => { window.location.hash = '#join=ABC234'; });
  await a.waitForFunction(() => !document.getElementById('view-wait').hidden, null, { timeout: 5000 });
  const installHidden = await a.evaluate(() => document.getElementById('btn-install').hidden);
  ok(installHidden, 'tombol Pasang tersembunyi di luar beranda');
  await a.click('#btn-wait-cancel');
  await a.waitForFunction(() => !document.getElementById('view-home').hidden, null, { timeout: 5000 });
  await checkWiped(a, 'batal-wait');

  if (!LIVE) {
    console.log('LEWATI uji P2P live (set E2E_LIVE=1 untuk menjalankan lewat 0.peerjs.com).');
  } else {
    // 2. Uji P2P penuh lewat broker publik
    const ctxH = await browser.newContext({ acceptDownloads: true });
    const ctxG = await browser.newContext({ acceptDownloads: true });
    const host = await waitPage(ctxH);
    const guest = await waitPage(ctxG);

    await host.click('#btn-host');
    await host.waitForFunction(() => !document.getElementById('view-room').hidden, null, { timeout: 30000 });
    const code = await host.evaluate(() => [...document.querySelectorAll('#code-tiles span')].map(s => s.textContent).join(''));
    ok(/^[A-Z2-9]{6}$/.test(code), `host membuat ruang ${code}`);

    await guest.goto(`${origin}/#join=${code}`);
    await host.waitForSelector('#dlg-ask[open]', { timeout: 35000 });
    await guest.waitForFunction(() => /Kode verifikasi: \d{3} \d{3}/.test(document.getElementById('wait-text').textContent || ''), null, { timeout: 25000 });
    const hostSas = (await host.textContent('#ask-sas')).trim();
    const guestSas = ((await guest.textContent('#wait-text')).match(/(\d{3} \d{3})/) || [])[1];
    ok(/^\d{3} \d{3}$/.test(hostSas) && hostSas === guestSas, `SAS sama di dua ujung (${hostSas} / ${guestSas})`);

    await host.click('#ask-yes');
    await guest.waitForFunction(() => !document.getElementById('view-room').hidden, null, { timeout: 25000 });
    await host.waitForFunction(() => document.querySelectorAll('#devices .dev').length === 1, null, { timeout: 20000 });
    ok(true, 'tamu masuk ruang setelah disetujui host');

    // Kirim 6 file (termasuk kosong & 25 MiB)
    const specs = [
      { name: 'kosong.txt', mimeType: 'text/plain', buffer: Buffer.alloc(0) },
      { name: 'halo.txt', mimeType: 'text/plain', buffer: Buffer.from('SyncLutio E2E 🚀', 'utf8') },
      { name: 'sama.bin', mimeType: 'application/octet-stream', buffer: makeBuf(256, 1) },
      { name: 'sama.bin', mimeType: 'application/octet-stream', buffer: makeBuf(512, 2) },
      { name: 'sedang.bin', mimeType: 'application/octet-stream', buffer: makeBuf(2 * 1024 * 1024, 3) },
      { name: 'besar.bin', mimeType: 'application/octet-stream', buffer: makeBuf(25 * 1024 * 1024, 4) },
    ];
    const wantHashes = specs.map(s => `${s.buffer.length}:${sha256(s.buffer)}`).sort();
    await host.setInputFiles('#in-files', specs);
    await guest.waitForFunction(() => document.querySelectorAll('#items .item.in.done').length === 6, null, { timeout: 120000 });

    const gotHashes = [];
    for (let i = 0; i < 6; i++) {
      const [dl] = await Promise.all([
        guest.waitForEvent('download'),
        guest.locator('#items .item.in.done .acts button[aria-label="Unduh"]').nth(i).click(),
      ]);
      const chunks = [];
      for await (const c of await dl.createReadStream()) chunks.push(c);
      const buf = Buffer.concat(chunks);
      gotHashes.push(`${buf.length}:${sha256(buf)}`);
    }
    gotHashes.sort();
    ok(JSON.stringify(wantHashes) === JSON.stringify(gotHashes), '6 file (0 B..25 MiB) SHA-256 identik');

    // Refresh tamu & host: tetap di ruang, riwayat masih ada, tamu masuk tanpa izin ulang
    await guest.reload();
    await host.reload();
    await guest.waitForFunction(() => !document.getElementById('view-room').hidden, null, { timeout: 45000 });
    await host.waitForFunction(() => !document.getElementById('view-room').hidden, null, { timeout: 45000 });
    const gItems = await guest.locator('#items .item').count();
    const hItems = await host.locator('#items .item').count();
    ok(gItems === 6 && hItems === 6, `riwayat bertahan setelah refresh (host=${hItems}, tamu=${gItems})`);
    await host.waitForFunction(() => document.querySelectorAll('#devices .dev').length === 1, null, { timeout: 30000 });
    const reAsked = await host.evaluate(() => document.getElementById('dlg-ask').open);
    ok(!reAsked, 'tamu yang sudah disetujui masuk ulang tanpa dialog izin');

    // Keluar permanen
    for (const [p, label] of [[guest, 'tamu'], [host, 'host']]) {
      await p.click('#btn-leave-top');
      await p.click('#lv-go');
      await p.waitForFunction(() => !document.getElementById('view-home').hidden, null, { timeout: 15000 });
      await checkWiped(p, label);
    }
    await ctxH.close();
    await ctxG.close();
  }
  await ctxA.close();
} finally {
  await browser.close();
  web.close();
}
process.exit(fail ? 1 : 0);
