// Smoke test tanpa browser: menjalankan WASM hasil build di jsdom dan membandingkan DOM dengan index.html lama.
// Pemakaian: npm i jsdom && node e2e/smoke-jsdom.mjs dist ../SyncLutio-main/index.html   (BUKAN pengganti e2e browser/WebRTC)
import { JSDOM } from 'jsdom';
import fs from 'node:fs';
import { pathToFileURL } from 'node:url';
const dist = process.argv[2] + '/';
const html = fs.readFileSync(dist + 'index.html', 'utf8');
const dom = new JSDOM(html, { url: 'https://example.test/synclutio-/', pretendToBeVisual: true });
const w = dom.window;
// teruskan seluruh global jsdom ke Node agar glue wasm-bindgen (instanceof Window dll) bekerja
for (const k of Object.getOwnPropertyNames(w)) {
  if (k in globalThis && !['window','document','navigator','location','history','localStorage','sessionStorage','crypto'].includes(k)) continue;
  try { Object.defineProperty(globalThis, k, { value: w[k], configurable: true, writable: true }); } catch {}
}
Object.defineProperty(globalThis, 'window', { value: w, configurable: true });
Object.defineProperty(globalThis, 'document', { value: w.document, configurable: true });
Object.defineProperty(globalThis, 'navigator', { value: w.navigator, configurable: true });
Object.defineProperty(globalThis, 'location', { value: w.location, configurable: true });
Object.defineProperty(globalThis, 'localStorage', { value: w.localStorage, configurable: true });
Object.defineProperty(globalThis, 'sessionStorage', { value: w.sessionStorage, configurable: true });
w.crypto ??= globalThis.crypto;
Object.defineProperty(w, 'crypto', { value: globalThis.crypto, configurable: true });
w.scrollTo = () => {};
w.requestAnimationFrame = cb => setTimeout(() => cb(performance.now()), 0);
HTMLDialogElement.prototype.showModal = function () { this.setAttribute('open', ''); };
HTMLDialogElement.prototype.close = function () { this.removeAttribute('open'); };
const mod = await import(pathToFileURL(dist + 'pkg/synclutio.js').href);
await mod.default({ module_or_path: fs.readFileSync(dist + 'pkg/synclutio_bg.wasm') });
await new Promise(r => setTimeout(r, 300));
const d = w.document;
console.log('app-ready:', d.documentElement.classList.contains('app-ready'), '| preboot removed:', !d.getElementById('preboot'));

// bandingkan terhadap index.html LAMA: id, tag, class, dan atribut tiap elemen bernomor id
const old = new JSDOM(fs.readFileSync(process.argv[3], 'utf8')).window.document;
const norm = el => [...el.attributes].filter(a => !['hidden','aria-selected'].includes(a.name)).map(a => a.name + '=' + a.value.trim()).sort().join('|');
let miss = [], diff = [], n = 0;
for (const o of old.body.querySelectorAll('[id]')) {
  if (o.id === 'intro' || o.id.startsWith('i-') || o.closest('.sprite')) continue;
  const c = d.getElementById(o.id);
  if (!c) { miss.push(o.id); continue; }
  n++;
  if (c.tagName !== o.tagName || norm(c) !== norm(o)) diff.push([o.id, norm(o), norm(c)]);
}
console.log('id dibandingkan:', n, '| hilang:', miss.join(',') || '-', '| beda atribut:', diff.length);
diff.slice(0, 5).forEach(x => console.log(' ', x));
// perbandingan struktur penuh <main>, header, footer, dialog (teks dinormalisasi)
const sig = el => { const t = []; (function w(e){ t.push(e.tagName + '.' + (e.getAttribute('class')||'') + '#' + (e.id||'')); [...e.children].forEach(w); })(el); return t.join('\n'); };
for (const sel of ['header.top', 'footer.foot', '#view-home', '#view-wait', '#view-room', '#dlg-scan', '#dlg-ask', '#dlg-prev', '#dlg-leave', '#dlg-install', '#dlg-set', '#toasts', '#skel']) {
  const a = old.querySelector(sel), b = d.querySelector(sel);
  const sa = a && sig(a), sb = b && sig(b);
  console.log(sel.padEnd(14), sa === sb ? 'STRUKTUR SAMA' : 'BEDA', sa && sb ? `(${sa.split('\n').length} vs ${sb.split('\n').length} node)` : '');
}
const txt = el => el.textContent.replace(/\s+/g, '');
console.log('teks #view-home sama:', txt(old.querySelector('#view-home')) === txt(d.querySelector('#view-home')), '| #view-room:', txt(old.querySelector('#view-room')) === txt(d.querySelector('#view-room')), '| dialogs:', ['dlg-ask','dlg-leave','dlg-set','dlg-install'].every(i => txt(old.getElementById(i)) === txt(d.getElementById(i))));
const A=txt(old.querySelector('#view-home')),B=txt(d.querySelector('#view-home'));let k=0;while(k<A.length&&A[k]===B[k])k++;console.log('diff@',k,JSON.stringify(A.slice(k-20,k+30)),JSON.stringify(B.slice(k-20,k+30)));const R=txt(old.querySelector('#view-room')),S=txt(d.querySelector('#view-room'));k=0;while(k<R.length&&R[k]===S[k])k++;console.log('room diff@',k,JSON.stringify(R.slice(k-20,k+30)),JSON.stringify(S.slice(k-20,k+30)));
console.log('ver:', d.getElementById('ver').textContent);

// perilaku: Buat ruang -> tampilan ruang + QR
d.getElementById('btn-host').click();
await new Promise(r => setTimeout(r, 100));
const tiles = [...d.querySelectorAll('#code-tiles span')].map(s => s.textContent).join('');
console.log('route room visible:', !d.getElementById('view-room').hidden, '| home hidden:', d.getElementById('view-home').hidden, '| kode:', tiles, '| qr svg:', !!d.querySelector('#qr svg path'), '| qr item open:', d.getElementById('qr-item').classList.contains('open'));
// accordion eksklusif di beranda
const items = [...d.querySelectorAll('#acc-home .acc-i')];
items[0].querySelector('.acc-b').click(); items[2].querySelector('.acc-b').click();
console.log('accordion eksklusif:', items.map(i => i.classList.contains('open') ? 1 : 0).join(''), '| aria-expanded item3:', items[2].querySelector('.acc-b').getAttribute('aria-expanded'));
// toast maks 3 + keluar menghapus
d.getElementById('btn-leave-top').click();
d.getElementById('lv-go').click();
await new Promise(r => setTimeout(r, 400));
console.log('setelah keluar -> home visible:', !d.getElementById('view-home').hidden, '| room hidden:', d.getElementById('view-room').hidden, '| qr kosong:', d.getElementById('qr').children.length === 0, '| toast:', d.querySelectorAll('#toasts .toast').length);
// tema
d.getElementById('btn-settings').click();
const dark = d.querySelector('input[name=theme][value=dark]'); dark.checked = true; dark.dispatchEvent(new w.Event('change', { bubbles: true }));
console.log('tema:', d.documentElement.getAttribute('data-theme'), '| localStorage sl.theme:', w.localStorage.getItem('sl.theme'), '| meta:', d.querySelector('meta[name=theme-color]').content);
process.exit(0);
