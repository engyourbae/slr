// Membuat tests/fixtures/js_expected.json dari fungsi ASLI di js/util.js lama, untuk uji diferensial terhadap Rust.
// Pemakaian: node scripts/gen_fixtures.mjs ../SyncLutio-main/js/util.js > tests/fixtures/js_expected.json
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';
const u = await import(pathToFileURL(resolve(process.argv[2])).href);

const names = ['foto.jpg', '../../etc/passwd', 'a<b>c:d', 'a<>:b', '...hidden', '   ', '', 'a\u0000b\u001fc', 'C:\\Users\\x\\file.TXT',
  'x'.repeat(300) + '.mp4', 'y'.repeat(300), 'é'.repeat(200) + '.png', '😀'.repeat(100) + '.jpg', ' .  lead.txt', 'a|b?c*d.pdf', 'tab\there.txt',
  'a'.repeat(179) + '😀.zip', 'noext', '.env', 'arsip.tar.gz', 'FILE.JPEG', 'a.abcdefg', 'ab\u00a0cd', '\ufeff.x', 'CON:', '..', 'a'.repeat(170) + '.' + 'b'.repeat(11)];
const labels = ['  Tablet <Budi>  ', '<>', 'a'.repeat(50), 'Nama\u0007Aneh', '', '😀'.repeat(20), 'x\u00a0', '\u3000 spasi lebar \u3000'];
const classes = [['Foto.JPG', 'application/x-evil'], ['a.html', 'text/html'], ['noext', 'image/png; charset=x'], ['noext', 'text/html'], ['a.unknownext', 'application/pdf'],
  ['x.bin', ''], ['a.abcdefg', ''], ['a.tar.gz', ''], ['musik.M4A', ''], ['lagu.opus', ''], ['x.apk', ''], ['doc.DOCX', 'application/zip'], ['v.mov', ''], ['n.svg', ''], ['n', 'AUDIO/MPEG'], ['a.', ''], ['.png', '']];
const sizes = [0, 1, 1023, 1024, 1025, 1536, 10239, 10240, 102399, 102400, 1048576, 26214400, 1073741824, 5e12, 1e15, -5, NaN, Infinity, 1023.5, 999999];
const uas = [
  ['Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120.0 Safari/537.36', 0],
  ['Mozilla/5.0 (Linux; Android 14; SM-S918B) AppleWebKit/537.36 Chrome/120.0 Mobile Safari/537.36', 5],
  ['Mozilla/5.0 (Linux; Android 13; SM-X700) AppleWebKit/537.36 Chrome/120.0 Safari/537.36', 5],
  ['Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Version/17.0 Safari/605.1.15', 5],
  ['Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Version/17.0 Safari/605.1.15', 0],
  ['Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148 Safari/604.1', 5],
  ['Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 Chrome/120.0 Safari/537.36', 0],
  ['Mozilla/5.0 (X11; Linux x86_64; rv:121.0) Gecko/20100101 Firefox/121.0', 0],
  ['Mozilla/5.0 (Windows NT 10.0) AppleWebKit/537.36 Chrome/120.0 Safari/537.36 Edg/120.0', 0],
  ['Mozilla/5.0 (Linux; Android 12; SAMSUNG SM-T500) AppleWebKit/537.36 SamsungBrowser/23.0 Chrome/115 Safari/537.36', 5],
  ['Mozilla/5.0 (Linux; U; Android 4.4; Silk/3.0) Tablet', 5], ['', 0], ['Foo Tablet Bar', 0]];
// guessDeviceName membaca navigator; kita tiru lewat global
const guess = (ua, t) => { Object.defineProperty(globalThis, 'navigator', { value: { userAgent: ua, maxTouchPoints: t }, configurable: true }); return u.guessDeviceName(); };
console.log(JSON.stringify({
  names: names.map(n => [n, u.cleanName(n, 'file')]),
  labels: labels.map(n => [n, u.cleanLabel(n, 'Perangkat')]),
  classes: classes.map(([n, c]) => { const r = u.classify(n, c); return [n, c, r.kind, r.mime, r.ext]; }),
  sizes: sizes.map(n => [Number.isNaN(n) ? 'NaN' : n === Infinity ? 'Infinity' : n, u.formatBytes(n)]),
  devices: uas.map(([ua, t]) => [ua, t, guess(ua, t)])
}, null, 1));
