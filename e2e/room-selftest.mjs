// Uji `Room` (BAGIAN 4B) di Chromium sungguhan: host + 2 tamu, gerbang persetujuan, SAS sama di kedua ujung,
// mesh antar-tamu, kirim 6 file (termasuk 0 byte dan 25 MiB) dengan SHA-256 sama, kirim teks, dan `bye` menghapus dari `approved`.
// Syarat: `npm i peer playwright`, `scripts/build-selftest.sh`, Chromium untuk Playwright.
// Pemakaian: node e2e/room-selftest.mjs   (PEER_PORT, SELFTEST_PKG, CHROME_PATH, NODE_PATH_EXTRA opsional)
import http from 'node:http';
import { readFileSync, existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve, extname } from 'node:path';

const require = createRequire(import.meta.url);
const load = n => { try { return require(n); } catch { return require(join(process.env.NODE_PATH_EXTRA || '/opt/npm-global/lib/node_modules', n)); } };
const { PeerServer } = load('peer');
const { chromium } = load('playwright');

const PKG = resolve(process.env.SELFTEST_PKG || 'target/selftest-pkg');
const PORT = Number(process.env.PEER_PORT || 9101);
if (!existsSync(join(PKG, 'synclutio_bg.wasm'))) { console.error('jalankan scripts/build-selftest.sh dulu'); process.exit(2); }

const peerSrv = PeerServer({ port: PORT, host: '127.0.0.1', path: '/', allow_discovery: false });
const types = { '.js': 'text/javascript', '.wasm': 'application/wasm', '.html': 'text/html' };
const web = http.createServer((req, res) => {
  const u = req.url.split('?')[0];
  if (u === '/') {
    res.setHeader('content-type', 'text/html');
    return res.end(`<!doctype html><meta charset=utf-8><script src="/peerjs.min.js"></script><script type="module">import init,{TestRoom} from "/synclutio.js"; await init(); window.__TestRoom=TestRoom; window.__ready=true;</script>`);
  }
  const f = join(PKG, u);
  if (!f.startsWith(PKG) || !existsSync(f)) { res.statusCode = 404; return res.end(); }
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

async function waitFor(fn, label, ms = 25000) {
  const end = Date.now() + ms;
  for (;;) {
    const v = await fn();
    if (v) return v;
    if (Date.now() > end) throw new Error(`timeout: ${label}`);
    await new Promise(r => setTimeout(r, 150));
  }
}

try {
  const mk = async name => {
    const p = await (await browser.newContext()).newPage();
    p.on('console', m => { if (m.type() === 'error') console.log(`  [${name}:console.error]`, m.text()); });
    p.on('pageerror', e => console.log(`  [${name}:pageerror]`, e.message));
    await p.goto(origin);
    await p.waitForFunction('window.__ready === true', null, { timeout: 20000 });
    await p.evaluate(([n, port]) => { window.__room = new window.__TestRoom(n, true, '127.0.0.1', port); }, [name, PORT]);
    return p;
  };

  const [host, g1, g2] = await Promise.all([mk('Host'), mk('Tamu'), mk('Tamu')]);

  const code = await host.evaluate(() => window.__room.host());
  ok(/^[A-Z2-9]{6}$/.test(code), `host membuat ruang (${code})`);

  await g1.evaluate(c => window.__room.join(c), code);
  const req1 = await waitFor(async () => {
    const list = await host.evaluate(() => window.__room.take_requests());
    return list[0] || null;
  }, 'request g1');
  const g1Id = await g1.evaluate(() => window.__room.peer_id());
  const g1Sas = await waitFor(() => g1.evaluate(() => window.__room.sas_host()), 'sas g1');
  ok(/^\d{3} \d{3}$/.test(req1.sas || '') && req1.sas === g1Sas, `SAS host=g1 (${req1.sas} / ${g1Sas})`);
  ok(await host.evaluate(id => window.__room.approve(id), req1.id), 'host menyetujui g1');
  await waitFor(() => g1.evaluate(() => window.__room.status() === 'online'), 'g1 online');

  await g2.evaluate(c => window.__room.join(c), code);
  const req2 = await waitFor(async () => {
    const list = await host.evaluate(() => window.__room.take_requests());
    return list[0] || null;
  }, 'request g2');
  const g2Id = await g2.evaluate(() => window.__room.peer_id());
  const g2Sas = await waitFor(() => g2.evaluate(() => window.__room.sas_host()), 'sas g2');
  ok(/^\d{3} \d{3}$/.test(req2.sas || '') && req2.sas === g2Sas, `SAS host=g2 (${req2.sas} / ${g2Sas})`);
  ok(await host.evaluate(id => window.__room.approve(id), req2.id), 'host menyetujui g2');
  await waitFor(() => g2.evaluate(() => window.__room.status() === 'online'), 'g2 online');

  // Nama kembar ("Tamu") harus diberi nomor di host; g1 dan g2 harus saling kenal (mesh).
  const hostDevs = await waitFor(async () => {
    const d = await host.evaluate(() => window.__room.devices());
    return d.length === 2 ? d : null;
  }, 'host lihat 2 tamu');
  ok(hostDevs.map(d => d.name).sort().join(',') === 'Tamu 1,Tamu 2', `penomoran nama kembar (${hostDevs.map(d => d.name).join(', ')})`);

  const g1Mesh = await waitFor(async () => {
    const d = await g1.evaluate(() => window.__room.devices());
    return d.some(x => x.id === g2Id) ? d : null;
  }, 'g1 terhubung mesh ke g2');
  const g2Mesh = await waitFor(async () => {
    const d = await g2.evaluate(() => window.__room.devices());
    return d.some(x => x.id === g1Id) ? d : null;
  }, 'g2 terhubung mesh ke g1');
  ok(Boolean(g1Mesh && g2Mesh), 'mesh langsung g1 <-> g2 terbuka');

  // Host mengirim 6 file (kosong, teks UTF-8, nama kembar, kecil biner, 2 MiB, 25 MiB) + 1 teks.
  const expected = await host.evaluate(async () => {
    const hex = buf => [...new Uint8Array(buf)].map(b => b.toString(16).padStart(2, '0')).join('');
    const fill = (len, seed) => {
      const u = new Uint8Array(len);
      for (let i = 0; i < len; i++) u[i] = (seed * 37 + i * 131 + (i >> 8)) & 0xff;
      return u;
    };
    const specs = [
      ['kosong.txt', new Uint8Array(0), 'text/plain'],
      ['catatan é.txt', new TextEncoder().encode('Halo SyncLutio 🌍'), 'text/plain'],
      ['sama.bin', fill(128, 1), 'application/octet-stream'],
      ['sama.bin', fill(256, 2), 'application/octet-stream'],
      ['sedang.bin', fill(2 * 1024 * 1024, 3), 'application/octet-stream'],
      ['besar.bin', fill(25 * 1024 * 1024, 4), 'application/octet-stream'],
    ];
    const files = specs.map(([n, data, type]) => new File([data], n, { type }));
    const hashes = [];
    for (const f of files) {
      const d = await crypto.subtle.digest('SHA-256', await f.arrayBuffer());
      hashes.push({ name: f.name, size: f.size, sha256: hex(d) });
    }
    window.__room.send_files(files, null);
    window.__room.send_text('Halo dari Host', null);
    return hashes;
  });

  const checkRecv = async (page, label) => {
    const items = await waitFor(async () => {
      const list = await page.evaluate(() => window.__room.items());
      const doneFiles = list.filter(i => i.dir === 'in' && i.kind === 'file' && i.state === 'done');
      const doneText = list.find(i => i.dir === 'in' && i.kind === 'text' && i.text === 'Halo dari Host');
      return doneFiles.length === 6 && doneText ? doneFiles : null;
    }, `${label} terima 6 file + teks`, 60000);
    const got = await page.evaluate(async ids => {
      const hex = buf => [...new Uint8Array(buf)].map(b => b.toString(16).padStart(2, '0')).join('');
      const out = [];
      for (const id of ids) {
        const b = window.__room.item_blob(id);
        const d = await crypto.subtle.digest('SHA-256', await b.arrayBuffer());
        out.push({ size: b.size, sha256: hex(d) });
      }
      return out;
    }, items.map(i => i.id));
    const wantSet = expected.map(e => `${e.size}:${e.sha256}`).sort().join('|');
    const gotSet = got.map(g => `${g.size}:${g.sha256}`).sort().join('|');
    ok(wantSet === gotSet, `${label}: 6 file (0 B..25 MiB) SHA-256 identik`);
  };
  await Promise.all([checkRecv(g1, 'g1'), checkRecv(g2, 'g2')]);

  // Mesh langsung: g1 mengirim file khusus ke g2.
  const meshHash = await g1.evaluate(async targetId => {
    const hex = buf => [...new Uint8Array(buf)].map(b => b.toString(16).padStart(2, '0')).join('');
    const data = new Uint8Array(100_000).map((_, i) => (i * 17) & 0xff);
    const f = new File([data], 'mesh.bin', { type: 'application/octet-stream' });
    const d = await crypto.subtle.digest('SHA-256', data);
    window.__room.send_files([f], [targetId]);
    return hex(d);
  }, g2Id);
  const meshGot = await waitFor(async () => {
    return await g2.evaluate(async () => {
      const it = window.__room.items().find(i => i.name === 'mesh.bin' && i.state === 'done');
      if (!it) return null;
      const b = window.__room.item_blob(it.id);
      const d = await crypto.subtle.digest('SHA-256', await b.arrayBuffer());
      return [...new Uint8Array(d)].map(x => x.toString(16).padStart(2, '0')).join('');
    });
  }, 'g2 terima mesh.bin');
  ok(meshGot === meshHash, 'mesh g1 -> g2 SHA-256 identik');

  // g1 exit() mengirim `bye`: host menghapus g1 dari approved.
  const snapBefore = await g1.evaluate(() => window.__room.snapshot_json());
  await g1.evaluate(() => window.__room.exit());
  await waitFor(async () => {
    const appr = await host.evaluate(() => window.__room.approved_ids());
    return !appr.includes(g1Id);
  }, 'g1 terhapus dari approved');
  ok(true, 'bye menghapus g1 dari approved host');

  // g1 bergabung ulang memakai snapshot yang sama (id sama): wajib diminta izin lagi karena sudah `bye`.
  await g1.evaluate(([name, port, snap]) => {
    window.__room = new window.__TestRoom(name, true, '127.0.0.1', port);
    return window.__room.resume(snap);
  }, ['Tamu', PORT, snapBefore]);
  const reqAgain = await waitFor(async () => {
    const list = await host.evaluate(() => window.__room.take_requests());
    return list.find(r => r.id === g1Id) || null;
  }, 'g1 diminta izin ulang setelah bye');
  ok(Boolean(reqAgain), 'setelah bye, tamu harus disetujui ulang oleh host');

  await Promise.all([
    host.evaluate(() => window.__room.leave(true)),
    g1.evaluate(() => window.__room.leave(true)),
    g2.evaluate(() => window.__room.leave(true)),
  ]);
} finally {
  await browser.close();
  web.close();
  peerSrv.close?.();
}
process.exit(fail ? 1 : 0);
