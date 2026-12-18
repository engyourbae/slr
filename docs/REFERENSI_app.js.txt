/* Pengendali UI SyncLutio. */
import { $, $$, el, icon, formatBytes, formatClock, copyText, download, store, sess, guessDeviceName, cleanLabel } from './util.js';
import * as db from './store.js';
import { Room, normCode } from './rtc.js';
import { makeQR, Scanner } from './qr.js';
import { buildZip } from './zip.js';

const CFG = window.SYNCLUTIO;
let room = null;
let scanner = null;
const sel = new Set();           // tujuan terpilih (kosong = semua)
const nodes = new Map();         // id item -> {li, refs, state}
const dirty = new Set();
let pendingShare = [];
let askQueue = [];
let asking = null;
let resuming = false;
let snapTimer = null;
let qrAuto = false;

/* ---------- pengaturan ---------- */
const settings = {
  get name() { return store('name') || guessDeviceName(); },
  get approve() { return store('approve') !== false; },
  get strict() { return store('strict') === true; }
};

/* ---------- util UI ---------- */
function toast(msg, bad = false, ms = 2600) {
  const box = $('#toasts');
  while (box.children.length >= 3) box.firstChild.remove();
  const t = el('div', { class: 'toast' + (bad ? ' bad' : '') }, icon(bad ? 'alert' : 'check'), el('span', { text: msg }));
  box.append(t);
  setTimeout(() => { t.classList.add('out'); setTimeout(() => t.remove(), 230); }, ms);
}
function show(view) {
  for (const v of ['home', 'wait', 'room']) $('#view-' + v).hidden = v !== view;
  $('#foot-safe').hidden = view !== 'home';
  $('#btn-leave-top').hidden = view !== 'room';
  if (view !== 'room') { $('#pill').hidden = true; }
  refreshInstall();
  window.scrollTo({ top: 0 });
}
function joinUrl(code) { return `${location.origin}${location.pathname}#join=${code}`; }
function devIcon(name) { return /ipad|tablet/i.test(name) ? 'tablet' : /iphone|android|ponsel|\bhp\b/i.test(name) ? 'phone' : /board|panel|ifp|\btv\b/i.test(name) ? 'board' : 'laptop'; }
const kindIcon = { image: 'image', video: 'video', audio: 'music', pdf: 'doc', text: 'doc', doc: 'doc', sheet: 'doc', slide: 'doc', archive: 'archive', app: 'file', other: 'file' };

/* ---------- ruang ---------- */
function newRoom() {
  if (room) room.leave(true);
  nodes.clear(); dirty.clear(); sel.clear();
  $('#items').replaceChildren();
  const r = new Room(settings.name, { strict: settings.strict, approve: settings.approve });
  r.on('status', onStatus);
  r.on('peers', onPeers);
  r.on('item', (it, created) => { dirty.add(it.id); schedule(); if (created && it.dir === 'in') onIncoming(it); });
  r.on('removed', id => { const n = nodes.get(id); if (n) { n.li.remove(); nodes.delete(id); } db.del(id); syncList(); });
  r.on('sas', l => { if (room?.status === 'waiting' && l.isHost && l.sas) waitUi('MENUNGGU PERSETUJUAN', 'Menunggu host mengizinkan…', `Kode verifikasi: ${l.sas}. Pastikan sama dengan yang tampil di layar host sebelum dia menekan Izinkan.`); });
  r.on('request', onRequest);
  r.on('gone', id => { askQueue = askQueue.filter(q => q.id !== id); if (asking?.id === id) { $('#dlg-ask').close(); asking = null; nextAsk(); } });
  r.on('notice', m => toast(m));
  room = r;
  return r;
}

async function startHost() {
  const r = newRoom();
  show('wait'); waitUi('MEMBUKA RUANG', 'Membuat ruang…', 'Menghubungi server perkenalan. Hanya butuh sekejap.');
  try { await r.host(); } catch { /* status error sudah ditangani */ }
}

async function startJoin(code) {
  code = normCode(code);
  if (code.length !== 6) { toast('Kode ruang harus 6 karakter.', true); return; }
  const r = newRoom();
  show('wait'); waitUi('MENGHUBUNGKAN', `Menuju ruang ${code}…`, 'Mencari host di jaringan.');
  try { await r.join(code); } catch { /* status error */ }
}

function waitUi(label, title, text) {
  $('#wait-label').textContent = label; $('#wait-title').textContent = title; $('#wait-text').textContent = text;
}

function onStatus(s, info) {
  if (s === 'waiting') waitUi('MENUNGGU PERSETUJUAN', 'Menunggu host mengizinkan…', `Di perangkat host muncul permintaan "Izinkan" untuk ${room.code}. Mohon tunggu sebentar.`);
  if (s === 'online') { resuming = false; $('#btn-wait-retry').hidden = true; enterRoom(); }
  if (s === 'error') {
    room?.leave(true); room = null;
    if (resuming) { show('wait'); waitUi('GAGAL MENYAMBUNG', 'Belum bisa kembali ke ruang', info || 'Periksa koneksi internet lalu coba lagi.'); $('#btn-wait-retry').hidden = false; $('#btn-wait-cancel').textContent = 'Keluar & hapus'; return; }
    show('home'); toast(info || 'Terjadi kesalahan.', true, 5000);
  }
}

function enterRoom() {
  if (!$('#view-room').hidden) { onPeers(); return; }
  show('room');
  qrAuto = false; accSet($('#qr-item'), true);
  const code = room.code;
  const tiles = $('#code-tiles');
  tiles.replaceChildren(...[...code].map(c => el('span', { text: c })));
  const qr = $('#qr'); qr.replaceChildren(makeQR(joinUrl(code), { size: 210 }));
  $('#btn-share').hidden = !navigator.share;
  $('#tray-n').textContent = pendingShare.length;
  $('#shared-tray').hidden = !pendingShare.length;
  onPeers();
  syncList();
  saveSession();
  clearInterval(snapTimer);
  snapTimer = setInterval(saveSession, 3000);
}

function saveSession() { if (room && room.status === 'online') sess('room', room.snapshot()); }

function onPeers() {
  if (!room || room.status !== 'online') return;
  const devs = room.devices();
  for (const id of [...sel]) if (!devs.some(d => d.id === id)) sel.delete(id);
  const ul = $('#devices');
  ul.replaceChildren(...devs.map(d => el('li', { class: 'dev' },
    el('span', { class: 'dev-i' }, icon(devIcon(d.name))),
    el('div', { class: 'dev-t' },
      el('div', { class: 'dev-n', text: d.name }),
      el('div', { class: 'dev-s ' + (d.kind || ''), text: d.kind === 'local' ? 'SATU WIFI' : d.kind === 'direct' ? 'LANGSUNG' : d.kind === 'relay' ? 'RELAY' : 'MENGUKUR…' }),
      el('div', { class: 'dev-v', text: d.sas ? 'KODE ' + d.sas : 'MEMVERIFIKASI…' }))
  )));
  $('#dev-empty').hidden = devs.length > 0;
  $('#dev-verify').hidden = devs.length === 0;
  $('#send-bar').hidden = devs.length < 2;
  if (devs.length && !qrAuto) { qrAuto = true; accSet($('#qr-item'), false); }
  saveSession();
  $('#dev-count').textContent = devs.length ? String(devs.length) : '';
  const pill = $('#pill');
  pill.hidden = false;
  pill.className = 'pill ' + (devs.length ? 'on' : 'wait');
  pill.textContent = devs.length ? `${devs.length} TERHUBUNG` : 'MENUNGGU';
  renderTargets(devs);
  $('#drop').classList.toggle('off', !devs.length);
}

function renderTargets(devs) {
  const box = $('#targets');
  const all = el('button', { class: 'chip', type: 'button', 'aria-pressed': String(sel.size === 0), onclick: () => { sel.clear(); renderTargets(room.devices()); } }, 'Semua');
  box.replaceChildren(all, ...devs.map(d => el('button', {
    class: 'chip', type: 'button', 'aria-pressed': String(sel.has(d.id)),
    onclick: () => { sel.has(d.id) ? sel.delete(d.id) : sel.add(d.id); renderTargets(room.devices()); }
  }, icon(devIcon(d.name)), d.name)));
}

function targetIds() {
  if (!sel.size) return null;
  const ids = [...sel].filter(id => room.links.get(id)?.ready);
  if (!ids.length) { sel.clear(); renderTargets(room.devices()); toast('Perangkat tujuan terputus. Pilih ulang.', true); return false; }
  return ids;
}

/* ---------- persetujuan host ---------- */
function onRequest(req) { askQueue.push(req); if (!asking) nextAsk(); }
function nextAsk() {
  asking = askQueue.shift() || null;
  if (!asking) return;
  $('#ask-name').textContent = asking.name;
  $('#ask-sas').textContent = asking.sas || '—';
  $('#dlg-ask').showModal();
}
$('#ask-yes').addEventListener('click', () => { const a = asking; asking = null; $('#dlg-ask').close(); a?.approve(); nextAsk(); });
$('#ask-no').addEventListener('click', () => { const a = asking; asking = null; $('#dlg-ask').close(); a?.deny(); nextAsk(); });
$('#dlg-ask').addEventListener('cancel', e => e.preventDefault());

/* ---------- daftar transfer ---------- */
function schedule() { if (!schedule.p) { schedule.p = true; requestAnimationFrame(flush); } }
function flush() {
  schedule.p = false;
  for (const id of dirty) { const it = room?.items.get(id); if (it) { upsert(it); persist(it); } }
  dirty.clear();
  syncList();
  wake(activeCount() > 0);
}
function persist(it) {
  if (it.persisted || it.state !== 'done') return;
  it.persisted = true;
  const meta = { id: it.id, dir: it.dir, kind: it.kind, name: it.name, size: it.size, mime: it.mime, type: it.type, peerName: it.peerName, at: it.at, text: it.text, saved: !!it.saved };
  const blob = it.kind !== 'file' ? null : it.dir === 'in' ? it.blob : (it.size <= 100e6 ? it.file : null);
  db.save(meta, blob).catch(() => { if (!persist.warned) { persist.warned = true; toast('Penyimpanan penuh: riwayat mungkin tidak bertahan setelah refresh.', true, 5000); } });
}
function markSaved(it) { if (it.saved) return; it.saved = true; db.patch(it.id, { saved: true }); }

function activeCount() { return room ? [...room.items.values()].filter(i => i.kind === 'file' && (i.state === 'active' || i.state === 'queue')).length : 0; }

function syncList() {
  const n = nodes.size;
  $('#empty').hidden = n > 0;
  $('#item-count').textContent = n ? `(${n})` : '';
  const inDone = room ? [...room.items.values()].filter(i => i.dir === 'in' && i.kind === 'file' && i.state === 'done').length : 0;
  $('#btn-zip').hidden = inDone < 2;
  $('#btn-clear').hidden = !room || ![...room.items.values()].some(i => !['active', 'queue'].includes(i.state));
}

function onIncoming(it) {
  if (it.kind === 'text') toast(`Teks dari ${it.peerName}`);
}

function upsert(it) {
  let n = nodes.get(it.id);
  if (!n) {
    n = it.kind === 'text' ? buildText(it) : buildFile(it);
    nodes.set(it.id, n);
    $('#items').prepend(n.li);
    if (it.dir === 'in') { n.li.classList.add('fresh'); setTimeout(() => n.li.classList.remove('fresh'), 3500); }
  }
  if (it.kind === 'text') return;
  const prev = n.state; n.state = it.state;
  updateFile(n, it);
  if (it.dir === 'in' && prev !== 'done' && it.state === 'done') gotFile(it.name);
}

let gotN = 0, gotT = 0, gotLast = '';
function gotFile(name) {
  gotN++; gotLast = name; clearTimeout(gotT);
  gotT = setTimeout(() => { toast(gotN === 1 ? `Diterima: ${gotLast}` : `${gotN} file diterima`); gotN = 0; }, 600);
}

function ibtn(name, label, fn) { return el('button', { class: 'icon-btn', type: 'button', 'aria-label': label, title: label, onclick: fn }, icon(name)); }

function buildFile(it) {
  const thumb = el('button', { class: 'thumb', type: 'button', 'aria-label': 'Preview', onclick: () => openPreview(it.id) }, icon(kindIcon[it.type] || 'file'));
  const refs = {
    thumb,
    name: el('div', { class: 'i-name', text: it.name, title: it.name }),
    dir: el('span', { class: 'dir ' + (it.dir === 'in' ? 'in-d' : '') }),
    size: el('span', { text: formatBytes(it.size) }),
    time: el('span', { text: formatClock(it.at) }),
    status: el('span'),
    fill: el('i'),
    prev: ibtn('eye', 'Preview', () => openPreview(it.id)),
    dl: ibtn('down', 'Unduh', () => { download(room.blobOf(it), it.name); markSaved(it); }),
    cancel: ibtn('x', 'Batalkan', () => room.cancel(it.id)),
    del: ibtn('trash', 'Hapus dari daftar', () => room.remove(it.id))
  };
  refs.dir.append(icon(it.dir === 'in' ? 'down' : 'up'), el('span'));
  const li = el('li', { class: 'item ' + (it.dir === 'in' ? 'in' : 'out') },
    thumb,
    el('div', { class: 'i-main' }, refs.name, el('div', { class: 'i-meta' }, refs.dir, refs.size, refs.time, refs.status), el('div', { class: 'bar' }, refs.fill)),
    el('div', { class: 'acts' }, refs.prev, refs.dl, refs.cancel, refs.del));
  return { li, refs, state: null };
}

function updateFile(n, it) {
  const { refs, li } = n;
  const active = it.state === 'active' || it.state === 'queue';
  const ok = it.state === 'done';
  const bad = ['error', 'cancel', 'partial'].includes(it.state);
  li.classList.toggle('done', ok);
  li.classList.toggle('err', bad);
  refs.dir.lastChild.textContent = (it.dir === 'in' ? 'Dari ' : 'Ke ') + (it.peerName || 'perangkat');
  refs.fill.style.width = Math.round((it.progress || 0) * 100) + '%';
  let st = '';
  if (it.state === 'queue') st = 'Antre';
  else if (it.state === 'active') st = `${Math.round((it.progress || 0) * 100)}%${it.speed ? ' · ' + formatBytes(it.speed) + '/s' : ''}`;
  else if (ok) st = it.dir === 'in' ? 'Diterima' : 'Terkirim';
  else st = it.error || 'Gagal';
  refs.status.textContent = st;
  refs.status.className = bad ? 'st-err' : '';
  const avail = !!room.blobOf(it) && (ok || it.dir === 'out');
  refs.prev.hidden = !avail; refs.dl.hidden = !avail;
  refs.cancel.hidden = !active; refs.del.hidden = active;
  refs.thumb.classList.toggle('clk', avail);
  refs.thumb.disabled = !avail;
  if (avail && it.type === 'image' && it.size < 40e6 && !refs.img) {
    refs.img = el('img', { alt: '', loading: 'lazy', decoding: 'async', src: room.urlFor(it) });
    refs.img.addEventListener('error', () => { refs.img.remove(); refs.thumb.replaceChildren(icon('image')); });
    refs.thumb.replaceChildren(refs.img);
  }
}

function buildText(it) {
  const body = el('div', { class: 'txt' });
  linkify(body, it.text);
  const meta = el('div', { class: 'i-meta' },
    el('span', { class: 'dir ' + (it.dir === 'in' ? 'in-d' : '') }, icon(it.dir === 'in' ? 'down' : 'up'), (it.dir === 'in' ? 'Teks dari ' : 'Teks ke ') + (it.peerName || 'perangkat')),
    el('span', { text: formatClock(it.at) }));
  const li = el('li', { class: 'item text ' + (it.dir === 'in' ? 'in' : 'out') },
    el('div', {}, body, meta),
    el('div', { class: 'acts' },
      ibtn('copy', 'Salin teks', async () => { const ok = await copyText(it.text); if (ok) markSaved(it); toast(ok ? 'Teks disalin' : 'Gagal menyalin', false, 1800); }),
      ibtn('trash', 'Hapus dari daftar', () => room.remove(it.id))));
  body.addEventListener('click', () => body.classList.toggle('open'));
  return { li, refs: {}, state: 'done' };
}

function linkify(node, text) {
  const re = /https?:\/\/[^\s<>"']+/g;
  let last = 0, m;
  while ((m = re.exec(text))) {
    if (m.index > last) node.append(text.slice(last, m.index));
    let u; try { u = new URL(m[0]); } catch { u = null; }
    if (u && /^https?:$/.test(u.protocol)) node.append(el('a', { href: u.href, target: '_blank', rel: 'noopener noreferrer', text: m[0], onclick: e => e.stopPropagation() }));
    else node.append(m[0]);
    last = m.index + m[0].length;
  }
  if (last < text.length) node.append(text.slice(last));
}

/* ---------- kirim ---------- */
function send(files) {
  if (!room || room.status !== 'online') return;
  files = [...files].filter(f => f && typeof f.size === 'number');
  if (!files.length) return;
  const ids = targetIds();
  if (ids === false) return;
  room.sendFiles(files, ids);
}

$('#pick-files').addEventListener('click', e => { e.stopPropagation(); $('#in-files').click(); });
$('#pick-media').addEventListener('click', e => { e.stopPropagation(); $('#in-media').click(); });
$('#pick-cam').addEventListener('click', e => { e.stopPropagation(); $('#in-cam').click(); });
for (const id of ['in-files', 'in-media', 'in-cam']) {
  $('#' + id).addEventListener('change', e => { send(e.target.files); e.target.value = ''; });
}
$('#drop').addEventListener('click', () => $('#in-files').click());
$('#drop').addEventListener('keydown', e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); $('#in-files').click(); } });

$('#pick-paste')?.addEventListener('click', async e => {
  e.stopPropagation();
  try {
    const items = await navigator.clipboard.read();
    const files = [];
    for (const it of items) {
      const type = it.types.find(t => t.startsWith('image/'));
      if (type) { const b = await it.getType(type); files.push(new File([b], `tempel-${Date.now()}.${type.split('/')[1].replace('jpeg', 'jpg')}`, { type })); }
      else if (it.types.includes('text/plain')) { const t = await (await it.getType('text/plain')).text(); $('#text-in').value = t; autosize(); }
    }
    if (files.length) send(files); else if (!$('#text-in').value) toast('Clipboard kosong.');
  } catch { toast('Browser tidak mengizinkan akses clipboard. Coba tekan Ctrl+V.', true); }
});
document.addEventListener('paste', e => {
  if (!room || room.status !== 'online' || /INPUT|TEXTAREA/.test(document.activeElement?.tagName)) return;
  const f = [...(e.clipboardData?.files || [])];
  if (f.length) { e.preventDefault(); send(f); }
});

/* tarik & lepas (termasuk folder) */
async function filesFromDrop(dt) {
  const entries = [...(dt.items || [])].map(i => i.webkitGetAsEntry?.()).filter(Boolean);
  if (!entries.length) return [...dt.files];
  const out = [];
  const walk = async en => {
    if (en.isFile) out.push(await new Promise((res, rej) => en.file(res, rej)));
    else if (en.isDirectory) {
      const rd = en.createReader();
      for (;;) {
        const batch = await new Promise((res, rej) => rd.readEntries(res, rej));
        if (!batch.length) break;
        for (const b of batch) await walk(b);
      }
    }
  };
  try { for (const en of entries) await walk(en); } catch { return [...dt.files]; }
  return out;
}
let dragN = 0;
const drop = $('#drop');
addEventListener('dragenter', e => { if (e.dataTransfer?.types?.includes('Files')) { dragN++; drop.classList.add('over'); } });
addEventListener('dragleave', () => { dragN = Math.max(0, dragN - 1); if (!dragN) drop.classList.remove('over'); });
addEventListener('dragover', e => { if (e.dataTransfer?.types?.includes('Files')) e.preventDefault(); });
addEventListener('drop', async e => {
  if (!e.dataTransfer?.types?.includes('Files')) return;
  e.preventDefault(); dragN = 0; drop.classList.remove('over');
  if (room?.status === 'online') send(await filesFromDrop(e.dataTransfer));
});

/* teks */
const tin = $('#text-in');
function autosize() { tin.style.height = 'auto'; tin.style.height = Math.min(tin.scrollHeight, 140) + 'px'; }
tin.addEventListener('input', autosize);
tin.addEventListener('keydown', e => {
  const coarse = matchMedia('(pointer:coarse)').matches;
  if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && (!coarse || e.ctrlKey || e.metaKey)) { e.preventDefault(); $('#text-form').requestSubmit(); }
});
$('#text-form').addEventListener('submit', e => {
  e.preventDefault();
  const ids = targetIds();
  if (ids === false || !tin.value.trim()) return;
  if (room.sendText(tin.value, ids)) { tin.value = ''; autosize(); }
});

/* tray dari menu Bagikan */
$('#tray-send').addEventListener('click', () => { const f = pendingShare; pendingShare = []; $('#shared-tray').hidden = true; send(f); });
$('#tray-drop').addEventListener('click', () => { pendingShare = []; $('#shared-tray').hidden = true; });

/* ---------- salin / bagikan / keluar / bersihkan / zip ---------- */
$('#code-tiles').addEventListener('click', async () => {
  const ok = await copyText(room.code);
  $('#code-tiles').classList.add('copied'); setTimeout(() => $('#code-tiles').classList.remove('copied'), 1200);
  toast(ok ? 'Kode disalin' : 'Gagal menyalin', !ok, 1600);
});
$('#btn-copylink').addEventListener('click', async () => toast((await copyText(joinUrl(room.code))) ? 'Tautan undangan disalin' : 'Gagal menyalin', false, 1800));
$('#btn-share').addEventListener('click', () => navigator.share({ title: 'SyncLutio', text: `Gabung ruang SyncLutio ${room.code}`, url: joinUrl(room.code) }).catch(() => {}));
/* ---------- keluar: konfirmasi custom + hapus permanen ---------- */
const dlgLeave = $('#dlg-leave');
function unsaved() {
  if (!room) return [];
  return [...room.items.values()].filter(i => i.dir === 'in' && !i.saved && i.state === 'done' && (i.kind === 'text' || room.blobOf(i)));
}
function renderLeave() {
  const un = unsaved();
  $('#lv-warn').hidden = !un.length;
  $('#lv-dl').hidden = !un.length;
  if (un.length) {
    const f = un.filter(i => i.kind === 'file').length, t = un.length - f;
    $('#lv-n').textContent = `${[f && `${f} file`, t && `${t} teks`].filter(Boolean).join(' dan ')} belum kamu simpan`;
    $('#lv-list').replaceChildren(...un.slice(0, 5).map(i => el('li', { text: i.kind === 'text' ? 'Teks: ' + i.text.slice(0, 40) : i.name })), ...(un.length > 5 ? [el('li', { text: `dan ${un.length - 5} lainnya…` })] : []));
    $('#lv-text').textContent = 'Kalau keluar sekarang, semuanya hilang permanen dari perangkat ini dan tidak bisa diminta ulang. Unduh dulu agar aman.';
    $('#lv-go-t').textContent = 'Keluar tanpa unduh';
  } else {
    $('#lv-text').textContent = 'Sambungan diputus, kode ruang ditutup, dan seluruh riwayat sesi dihapus permanen dari perangkat ini. File yang sudah kamu unduh tetap aman di perangkatmu.';
    $('#lv-go-t').textContent = 'Keluar & hapus';
  }
}
function openLeave() { if (!room) return; renderLeave(); if (!dlgLeave.open) dlgLeave.showModal(); }
$('#btn-leave-top').addEventListener('click', openLeave);
$('#lv-cancel').addEventListener('click', () => dlgLeave.close());
$('#lv-go').addEventListener('click', async () => { dlgLeave.close(); await purge(); toast('Kamu sudah keluar. Semua riwayat dihapus permanen.', false, 4500); });
$('#lv-dl').addEventListener('click', async e => {
  const btn = e.currentTarget, un = unsaved();
  btn.disabled = true;
  try {
    const entries = un.filter(i => i.kind === 'file').map(i => ({ name: i.name, blob: room.blobOf(i) }));
    const texts = un.filter(i => i.kind === 'text');
    if (texts.length) entries.push({ name: 'teks-masuk.txt', blob: new Blob([texts.map(t => `[${formatClock(t.at)}] ${t.peerName}\n${t.text}`).join('\n\n---\n\n')], { type: 'text/plain' }) });
    if (entries.length === 1) download(entries[0].blob, entries[0].name);
    else download(await buildZip(entries), `SyncLutio-${room.code}.zip`);
    un.forEach(markSaved);
    toast('Terunduh. Cek folder Unduhan.', false, 2500);
  } catch (err) { toast(err.message || 'Gagal mengunduh', true); }
  btn.disabled = false;
  renderLeave();
});

/** Hapus permanen: sambungan, memori, IndexedDB, sesi, cache Bagikan, tampilan. */
async function purge() {
  const r = room; room = null;
  clearInterval(snapTimer);
  askQueue = []; asking = null; resuming = false;
  try { $('#dlg-ask').close(); $('#dlg-prev').close(); } catch { /* */ }
  sess('room', null);
  if (r) await r.exit().catch(() => {});
  nodes.clear(); dirty.clear(); sel.clear(); pendingShare = [];
  $('#items').replaceChildren(); $('#devices').replaceChildren(); $('#qr').replaceChildren(); $('#code-tiles').replaceChildren();
  tin.value = ''; autosize();
  await db.wipe();
  try { await caches.delete('synclutio-share'); } catch { /* */ }
  wake(false);
  $('#btn-wait-retry').hidden = true; $('#btn-wait-cancel').textContent = 'Batal';
  show('home');
}
$('#btn-wait-cancel').addEventListener('click', purge);
$('#btn-wait-retry').addEventListener('click', () => location.reload());
$('#btn-clear').addEventListener('click', () => {
  for (const it of [...room.items.values()]) if (!['active', 'queue'].includes(it.state)) room.remove(it.id);
});
$('#btn-zip').addEventListener('click', async e => {
  const btn = e.currentTarget;
  const list = [...room.items.values()].filter(i => i.dir === 'in' && i.kind === 'file' && i.state === 'done');
  btn.disabled = true;
  try {
    const blob = await buildZip(list.map(i => ({ name: i.name, blob: i.blob })));
    download(blob, `SyncLutio-${room.code}.zip`);
    list.forEach(markSaved);
  } catch (err) { toast(err.message || 'Gagal membuat ZIP', true); }
  btn.disabled = false;
});

/* ---------- gabung: kode & scan ---------- */
const codeIn = $('#code');
codeIn.addEventListener('input', () => { codeIn.value = normCode(codeIn.value); });
$('#join-form').addEventListener('submit', e => { e.preventDefault(); startJoin(codeIn.value); });
$('#btn-host').addEventListener('click', startHost);

const dlgScan = $('#dlg-scan');
$('#btn-scan').addEventListener('click', async () => {
  $('#scan-msg').textContent = 'Arahkan kamera ke QR yang tampil di layar perangkat host.';
  dlgScan.showModal();
  scanner = new Scanner($('#scan-video'), code => { dlgScan.close(); startJoin(code); });
  try { await scanner.start(); }
  catch (err) {
    $('#scan-msg').textContent = err?.name === 'NotAllowedError'
      ? 'Akses kamera ditolak. Izinkan kamera di pengaturan browser, atau ketik kodenya.'
      : 'Kamera tidak tersedia di perangkat ini. Ketik kodenya saja.';
  }
});
dlgScan.addEventListener('close', () => { scanner?.stop(); scanner = null; });

/* ---------- preview ---------- */
const dlgPrev = $('#dlg-prev');
let prevList = [], prevI = 0;
function previewable() { return [...room.items.values()].filter(i => i.kind === 'file' && (i.state === 'done' || i.dir === 'out')).reverse(); }
function openPreview(id) {
  prevList = previewable();
  prevI = Math.max(0, prevList.findIndex(i => i.id === id));
  renderPreview();
  if (!dlgPrev.open) dlgPrev.showModal();
}
function clearStage() {
  const st = $('#prev-stage');
  st.querySelectorAll('video,audio').forEach(m => { try { m.pause(); } catch { /* */ } });
  st.replaceChildren();
}
async function renderPreview() {
  const it = prevList[prevI];
  if (!it) return;
  const st = $('#prev-stage');
  clearStage();
  $('#prev-name').textContent = it.name;
  $('#prev-meta').textContent = `${formatBytes(it.size)} · ${it.dir === 'in' ? 'dari ' : 'ke '}${it.peerName || 'perangkat'}`;
  $('#prev-pos').textContent = `${prevI + 1} / ${prevList.length}`;
  $('#prev-l').disabled = prevI === 0; $('#prev-r').disabled = prevI === prevList.length - 1;
  $('#prev-dl').onclick = () => { download(room.blobOf(it), it.name); markSaved(it); };
  const url = room.urlFor(it);
  const none = msg => st.replaceChildren(el('div', { class: 'prev-none' }, icon(kindIcon[it.type] || 'file', 'xl'), el('p', { text: msg }),
    el('button', { class: 'btn primary', type: 'button', onclick: () => { download(room.blobOf(it), it.name); markSaved(it); } }, icon('down'), 'Unduh file')));
  if (it.type === 'image') { const im = el('img', { src: url, alt: it.name }); im.onerror = () => none('Gambar ini tidak bisa ditampilkan browser.'); st.append(im); }
  else if (it.type === 'video') { const v = el('video', { src: url, controls: true, playsinline: true, preload: 'metadata' }); v.onerror = () => none('Format video ini tidak didukung browser. Unduh untuk memutarnya.'); st.append(v); }
  else if (it.type === 'audio') { const a = el('audio', { src: url, controls: true, preload: 'metadata' }); a.onerror = () => none('Format audio ini tidak didukung browser.'); st.append(el('div', { class: 'prev-audio' }, el('div', { class: 'disc' }, icon('music')), a)); }
  else if (it.type === 'pdf') {
    st.append(el('iframe', { src: url, title: it.name }),
      el('button', { class: 'btn sm pdf-open', type: 'button', onclick: () => window.open(url, '_blank', 'noopener') }, icon('ext'), 'Buka di tab baru'));
  } else if (it.type === 'text') {
    const blob = room.blobOf(it);
    const txt = await blob.slice(0, 200000).text();
    if (prevList[prevI] !== it) return;
    st.append(el('pre', { text: txt + (blob.size > 200000 ? '\n\n… (menampilkan 200 KB pertama)' : '') }));
  } else none('Preview belum tersedia untuk jenis file ini.');
}
$('#prev-l').addEventListener('click', () => { if (prevI > 0) { prevI--; renderPreview(); } });
$('#prev-r').addEventListener('click', () => { if (prevI < prevList.length - 1) { prevI++; renderPreview(); } });
dlgPrev.addEventListener('keydown', e => { if (e.key === 'ArrowLeft') $('#prev-l').click(); if (e.key === 'ArrowRight') $('#prev-r').click(); });
dlgPrev.addEventListener('close', clearStage);
for (const d of $$('dialog')) {
  d.addEventListener('click', e => { if (e.target === d && d.id !== 'dlg-ask') d.close(); });
  d.querySelectorAll('[data-close]').forEach(b => b.addEventListener('click', () => d.close()));
}

/* ---------- pengaturan ---------- */
$('#btn-settings').addEventListener('click', () => {
  $('#set-name').value = settings.name;
  $('#set-approve').checked = settings.approve;
  $('#set-strict').checked = settings.strict;
  $$('input[name="theme"]').forEach(r => { r.checked = r.value === (document.documentElement.getAttribute('data-theme') || 'light'); });
  $('#dlg-set').showModal();
});
$('#set-form').addEventListener('submit', () => {
  store('name', cleanLabel($('#set-name').value, guessDeviceName()));
  store('approve', $('#set-approve').checked);
  store('strict', $('#set-strict').checked);
  toast('Pengaturan disimpan');
});

/* ---------- wake lock & peringatan tutup ---------- */
let lock = null;
async function wake(on) {
  try {
    if (on && !lock && navigator.wakeLock) { lock = await navigator.wakeLock.request('screen'); lock.addEventListener('release', () => { lock = null; }); }
    else if (!on && lock) { await lock.release(); lock = null; }
  } catch { /* tidak didukung */ }
}
document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'visible' && activeCount() > 0) wake(true); });
addEventListener('beforeunload', e => { if (activeCount() > 0) { e.preventDefault(); e.returnValue = ''; } });

/* ---------- PWA: dialog pasang buatan sendiri ---------- */
let installEvt = null;
const standalone = matchMedia('(display-mode: standalone)').matches || navigator.standalone === true;
const isIOS = /iPhone|iPad|iPod/.test(navigator.userAgent) || (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1);
function refreshInstall() { $('#btn-install').hidden = standalone || !(installEvt || isIOS) || !$('#view-home') || $('#view-home').hidden; }
addEventListener('beforeinstallprompt', e => { e.preventDefault(); installEvt = e; refreshInstall(); });
addEventListener('appinstalled', () => { installEvt = null; refreshInstall(); toast('SyncLutio terpasang'); });
$('#btn-install').addEventListener('click', () => {
  $('#inst-ios').hidden = !!installEvt || !isIOS;
  $('#inst-go').hidden = !installEvt;
  $('#inst-no').textContent = installEvt ? 'Nanti saja' : 'Mengerti';
  $('#dlg-install').showModal();
});
$('#inst-no').addEventListener('click', () => $('#dlg-install').close());
$('#inst-go').addEventListener('click', async () => {
  if (!installEvt) return;
  $('#dlg-install').close();
  installEvt.prompt();                       // konfirmasi akhir tetap milik browser, tidak bisa dihilangkan
  const r = await installEvt.userChoice.catch(() => null);
  installEvt = null; refreshInstall();
  if (r?.outcome === 'dismissed') toast('Pemasangan dibatalkan');
});

if ('serviceWorker' in navigator && (location.protocol === 'https:' || location.hostname === 'localhost' || location.hostname === '127.0.0.1')) {
  navigator.serviceWorker.register('sw.js').catch(() => {});
}

async function readShared() {
  if (!/[?&]share=1/.test(location.search)) return;
  history.replaceState(null, '', location.pathname + location.hash);
  try {
    const cache = await caches.open('synclutio-share');
    for (const req of await cache.keys()) {
      const res = await cache.match(req);
      if (!res) continue;
      if (req.url.endsWith('/shared-text')) {
        const j = await res.json();
        tin.value = [j.title, j.text, j.url].filter(Boolean).join('\n'); autosize();
      } else {
        const blob = await res.blob();
        pendingShare.push(new File([blob], decodeURIComponent(res.headers.get('X-Name') || 'file'), { type: blob.type }));
      }
      await cache.delete(req);
    }
  } catch { /* cache tidak tersedia */ }
  if (pendingShare.length) toast(`${pendingShare.length} file dari Bagikan siap. Buat atau gabung ruang, lalu tekan Kirim.`, false, 6000);
}

/* ---------- tema ---------- */
function applyTheme(t) {
  document.documentElement.setAttribute('data-theme', t);
  document.querySelector('meta[name="theme-color"]')?.setAttribute('content', t === 'dark' ? '#0a0c0f' : '#ffffff');
}
$$('input[name="theme"]').forEach(r => r.addEventListener('change', () => { applyTheme(r.value); store('theme', r.value); }));

/* ---------- accordion: satu terbuka, yang lain menutup ---------- */
function accSet(item, open) {
  if (!item) return;
  item.classList.toggle('open', open);
  item.querySelector('.acc-b')?.setAttribute('aria-expanded', String(open));
  item.querySelector('.acc-p')?.toggleAttribute('inert', !open);
}
$$('.acc').forEach(acc => {
  $$('.acc-i', acc).forEach(i => accSet(i, i.classList.contains('open')));
  acc.addEventListener('click', e => {
    const b = e.target.closest('.acc-b');
    if (!b || !acc.contains(b)) return;
    const item = b.closest('.acc-i');
    const open = !item.classList.contains('open');
    $$('.acc-i.open', acc).forEach(i => { if (i !== item) accSet(i, false); });
    accSet(item, open);
  });
});

/* ---------- tab beranda ---------- */
function tab(name) {
  for (const t of ['host', 'join']) {
    $('#tab-' + t).setAttribute('aria-selected', String(t === name));
    $('#pane-' + t).hidden = t !== name;
  }
  if (name === 'join') setTimeout(() => $('#code').focus({ preventScroll: true }), 50);
}
$('#tab-host').addEventListener('click', () => tab('host'));
$('#tab-join').addEventListener('click', () => tab('join'));

/* ---------- intro & siap ---------- */
const intro = $('#intro');
if (intro) {
  const done = () => intro.remove();
  intro.addEventListener('click', () => intro.classList.add('skipped'));
  addEventListener('keydown', () => intro.classList.add('skipped'), { once: true });
  setTimeout(done, 2900);
}
function ready() { document.documentElement.classList.add('app-ready'); }

/* ---------- mulai ---------- */
$('#ver').textContent = 'v' + CFG.version;
$('#foot-safe').addEventListener('click', e => { e.preventDefault(); $('#aman').scrollIntoView({ behavior: 'smooth' }); });
function fromHash() {
  const m = /join=([A-Za-z0-9]{6})/.exec(location.hash);
  if (!m) return;
  history.replaceState(null, '', location.pathname + location.search);
  if (!room) startJoin(m[1]);
}
async function boot() {
  const snap = sess('room');
  if (!snap || !Room.valid(snap)) { sess('room', null); ready(); refreshInstall(); await db.wipe(); await readShared(); fromHash(); return; }
  // sesi masih berjalan di tab ini: lanjutkan, jangan keluar
  history.replaceState(null, '', location.pathname + location.search);
  resuming = true;
  show('wait');
  ready();
  waitUi('MENYAMBUNG KEMBALI', `Kembali ke ruang ${snap.code}…`, 'Sesimu dipertahankan. Hanya butuh beberapa detik.');
  $('#btn-wait-cancel').textContent = 'Keluar & hapus';
  const r = newRoom();
  try { r.restore(await db.loadAll()); } catch { /* riwayat tidak terbaca */ }
  await readShared();
  try { await r.resume(snap); toast('Tersambung kembali. Riwayatmu masih ada.', false, 3500); } catch { /* status error sudah menampilkan pilihan */ }
}
boot();
addEventListener('hashchange', () => { if (!sess('room')) fromHash(); });
