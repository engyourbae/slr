// Uji dua-peer 4A di Chromium sungguhan: PeerServer lokal (npm `peer`), dua halaman, binding PeerJS Rust, SAS, getStats, backpressure.
// Syarat: `npm i peer playwright` (atau playwright global), `scripts/build-selftest.sh`, Chromium untuk Playwright.
// Pemakaian: node e2e/rtc-selftest.mjs [ukuranByte=26214400]   (default 25 MB; PEER_PORT, SELFTEST_PKG, CHROME_PATH opsional)
import http from 'node:http';
import { readFileSync, existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve, extname } from 'node:path';

const require = createRequire(import.meta.url);
const load = n => { try { return require(n); } catch { return require(join(process.env.NODE_PATH_EXTRA || '/opt/npm-global/lib/node_modules', n)); } };
const { PeerServer } = load('peer');
const { chromium } = load('playwright');

const BYTES = Number(process.argv[2] || 25 * 1024 * 1024);
const PKG = resolve(process.env.SELFTEST_PKG || 'target/selftest-pkg');
const PORT = Number(process.env.PEER_PORT || 9100);
if (!existsSync(join(PKG, 'synclutio_bg.wasm'))) { console.error('jalankan scripts/build-selftest.sh dulu'); process.exit(2); }

const peerSrv = PeerServer({ port: PORT, host: '127.0.0.1', path: '/', allow_discovery: false });
const types = { '.js': 'text/javascript', '.wasm': 'application/wasm', '.html': 'text/html' };
const web = http.createServer((req, res) => {
  const u = req.url.split('?')[0];
  if (u === '/') { res.setHeader('content-type', 'text/html'); return res.end(`<!doctype html><meta charset=utf-8><script src="/peerjs.min.js"></script><script type="module">import init,{selftest} from "/synclutio.js"; await init(); window.__selftest=selftest; window.__ready=true;</script>`); }
  const f = join(PKG, u);
  if (!f.startsWith(PKG) || !existsSync(f)) { res.statusCode = 404; return res.end(); }
  res.setHeader('content-type', types[extname(f)] || 'application/octet-stream'); res.end(readFileSync(f));
}).listen(0, '127.0.0.1');
await new Promise(r => web.once('listening', r));
const origin = `http://localhost:${web.address().port}`;

const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || undefined,
  args: ['--no-sandbox', '--disable-features=WebRtcHideLocalIpsWithMdns'],
});
let fail = 0;
const ok = (c, m) => { console.log((c ? 'OK   ' : 'GAGAL') + ' ' + m); if (!c) fail++; };
try {
  const mk = async () => { const p = await (await browser.newContext()).newPage(); p.on('console', m => { if (m.type() === 'error') console.log('  [console.error]', m.text()); }); p.on('pageerror', e => console.log('  [pageerror]', e.message)); await p.goto(origin); await p.waitForFunction('window.__ready === true', null, { timeout: 20000 }); return p; };
  const [a, b] = [await mk(), await mk()];
  const idA = 'synclutio-g-' + 'a'.repeat(16), idB = 'synclutio-g-' + 'b'.repeat(16);
  const t0 = Date.now();
  const run = (p, role, me, other, bytes) => p.evaluate(async ([role, me, other, port, bytes]) => { try { return await window.__selftest(role, me, other, '127.0.0.1', port, bytes); } catch (e) { return { fatal: String(e) }; } }, [role, me, other, PORT, bytes]);
  const ra = run(a, 'listen', idA, idB, 0);
  await new Promise(r => setTimeout(r, 1500)); // listener harus sudah terdaftar di broker
  const rb = run(b, 'dial', idB, idA, BYTES);
  const [A, B] = await Promise.all([ra, rb]);
  const secs = ((Date.now() - t0) / 1000).toFixed(1);
  console.log('listen:', JSON.stringify(A)); console.log('dial  :', JSON.stringify(B));
  ok(!A.fatal && !B.fatal, `tanpa galat fatal (${A.fatal || ''} ${B.fatal || ''})`);
  ok(/^\d{3} \d{3}$/.test(A.sas || '') && A.sas === B.sas, `SAS sama di dua ujung (${A.sas} / ${B.sas})`);
  ok(A.got === BYTES, `penerima menerima ${A.got} dari ${BYTES} byte`);
  ok(A.sum === B.sum && A.sum > 0, `checksum FNV-1a sama (${A.sum} / ${B.sum})`);
  ok(A.errors === '' && B.errors === '', `tanpa galat protokol (${A.errors} | ${B.errors})`);
  ok(B.maxBuffered <= B.highWater + 65536 * 2, `backpressure: bufferedAmount maks ${B.maxBuffered} <= ${B.highWater}+128KB`);
  ok(A.hello === 'selftest-dial/guest' && B.hello === 'selftest-listen/host', `hello lintas-ujung (${A.hello} | ${B.hello})`);
  ok(['local', 'direct', 'relay'].includes(A.kind) && A.kind === B.kind, `link_kind terbaca (${A.kind} / ${B.kind})`);
  console.log(`total ${secs} dtk`);
} finally { await browser.close(); web.close(); peerSrv.close?.(); }
process.exit(fail ? 1 : 0);
