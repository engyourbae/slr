/* Inti SyncLutio: ruang P2P (mesh) + transfer file lewat WebRTC DataChannel.
   - Host membuka ruang dengan kode 6 karakter. Tamu mengetuk pintu, host menyetujui.
   - Setelah disetujui, host memperkenalkan tamu baru ke tamu lain, lalu semuanya terhubung langsung.
   - Refresh tidak mengeluarkan: sesi bisa dilanjutkan (resume) dengan identitas yang sama.
   - Setiap sambungan punya kode verifikasi (dari sidik jari DTLS kedua ujung) agar server perkenalan tidak bisa menyusup.
   - File dipecah per 64 KB dengan backpressure, tidak pernah lewat server. */
import { rid, cleanName, cleanLabel, classify } from './util.js';

const CFG = window.SYNCLUTIO;
const ALPHA = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789'; // tanpa 0/O/1/I agar tidak ambigu
const P_HOST = 'synclutio-';
const P_GUEST = 'synclutio-g-';
const sleep = ms => new Promise(r => setTimeout(r, ms));

export function genCode() {
  const a = new Uint8Array(6);
  crypto.getRandomValues(a);
  return [...a].map(b => ALPHA[b & 31]).join('');
}
export function normCode(s) {
  return [...String(s || '').toUpperCase()].filter(c => ALPHA.includes(c)).join('').slice(0, 6);
}

class Emitter {
  #h = {};
  on(e, f) { (this.#h[e] ||= []).push(f); return this; }
  emit(e, ...a) { (this.#h[e] || []).forEach(f => { try { f(...a); } catch (err) { console.error(err); } }); }
}

function drain(dc, high = 1 << 20) {
  if (dc.bufferedAmount <= high) return Promise.resolve();
  return new Promise(res => {
    dc.bufferedAmountLowThreshold = 256 * 1024;
    const done = () => {
      dc.removeEventListener('bufferedamountlow', done);
      dc.removeEventListener('close', done);
      clearTimeout(t);
      res();
    };
    const t = setTimeout(done, 1500);
    dc.addEventListener('bufferedamountlow', done);
    dc.addEventListener('close', done);
  });
}

async function linkKind(pc) {
  try {
    const stats = await pc.getStats();
    let pair;
    stats.forEach(r => { if (r.type === 'transport' && r.selectedCandidatePairId) pair = stats.get(r.selectedCandidatePairId); });
    if (!pair) stats.forEach(r => { if (r.type === 'candidate-pair' && r.state === 'succeeded' && (r.nominated || r.selected)) pair = r; });
    if (!pair) return null;
    const l = stats.get(pair.localCandidateId), r = stats.get(pair.remoteCandidateId);
    const t = [l?.candidateType, r?.candidateType];
    if (t.includes('relay')) return 'relay';
    if (t.every(x => x === 'host' || x === 'prflx')) return 'local';
    return 'direct';
  } catch { return null; }
}

/** Kode verifikasi 6 digit dari sidik jari sertifikat DTLS lokal + remote. Kedua layar harus menampilkan angka sama. */
async function sasOf(pc) {
  const fp = s => /a=fingerprint:\S+\s+([0-9A-Fa-f:]+)/.exec(s || '')?.[1]?.toUpperCase();
  for (let i = 0; i < 8; i++) {
    const a = fp(pc.localDescription?.sdp), b = fp(pc.remoteDescription?.sdp);
    if (a && b) {
      const [x, y] = [a, b].sort();
      const h = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(x + '|' + y)));
      const n = ((h[0] << 16) | (h[1] << 8) | h[2]) % 1000000;
      const s = String(n).padStart(6, '0');
      return s.slice(0, 3) + ' ' + s.slice(3);
    }
    await sleep(250);
  }
  return null;
}

export class Room extends Emitter {
  constructor(name, { strict = false, approve = true } = {}) {
    super();
    this.me = { id: null, name: cleanLabel(name) };
    this.strict = strict;
    this.approve = approve;
    this.role = null;
    this.code = null;
    this.status = 'idle';
    this.peer = null;
    this.links = new Map();   // id -> link
    this.known = new Map();   // id -> name (diumumkan host)
    this.approved = new Map();// host: id -> name (sudah disetujui, boleh kembali setelah refresh)
    this.stray = new Map();   // koneksi masuk yang belum dikenal
    this.items = new Map();
    this.urls = new Map();
    this.hostLink = null;
    this.hostGone = false;
    this.destroyed = false;
    this._rd = false;
  }

  /* ---------- siklus hidup ---------- */
  _setStatus(s, info) { this.status = s; this.emit('status', s, info); }

  _ice() { return this.strict ? [] : CFG.stun.map(urls => ({ urls })); }

  _open(id) {
    return new Promise((resolve, reject) => {
      const s = CFG.signal;
      const peer = new window.Peer(id, { host: s.host, port: s.port, path: s.path, secure: s.secure, config: { iceServers: this._ice() }, debug: 0 });
      let opened = false;
      const timer = setTimeout(() => { if (!opened) { peer.destroy(); reject({ type: 'timeout' }); } }, 12000);
      peer.on('open', () => {
        opened = true; clearTimeout(timer);
        this.peer = peer; this.me.id = peer.id;
        peer.on('connection', c => this._incoming(c));
        peer.on('disconnected', () => {
          if (this.destroyed) return;
          setTimeout(() => { try { if (!this.destroyed && peer.disconnected) peer.reconnect(); } catch { /* sudah dihancurkan */ } }, 1500);
        });
        peer.on('error', err => this._peerError(err));
        resolve(peer);
      });
      peer.on('error', err => { if (!opened) { clearTimeout(timer); peer.destroy(); reject(err); } });
    });
  }

  /** Setelah refresh, ID lama bisa masih tercatat di server beberapa detik. Coba lagi sampai bebas. */
  async _openRetry(id, tries) {
    for (let i = 0; ; i++) {
      try { return await this._open(id); }
      catch (e) {
        if (e?.type === 'unavailable-id' && i < tries && !this.destroyed) { await sleep(1500); continue; }
        throw e;
      }
    }
  }

  _peerError(err) {
    const t = err?.type;
    if (t === 'peer-unavailable') return; // ditangani saat join / redial
    if (t === 'network' || t === 'socket-error' || t === 'socket-closed' || t === 'server-error')
      return this.emit('notice', 'Sambungan ke server perkenalan terganggu, mencoba lagi…');
    this.emit('notice', 'Gangguan: ' + (t || 'tidak dikenal'));
  }

  async host() {
    this.role = 'host';
    this._setStatus('connecting');
    for (let i = 0; i < 6; i++) {
      const code = genCode();
      try { await this._open(P_HOST + code); this.code = code; break; }
      catch (e) { if (e?.type === 'unavailable-id') continue; this._setStatus('error', this._explain(e)); throw e; }
    }
    if (!this.code) { this._setStatus('error', 'Gagal membuat kode ruang. Coba lagi.'); throw new Error('code'); }
    this._setStatus('online');
    return this.code;
  }

  _dialHost() {
    const c = this.peer.connect(P_HOST + this.code, { serialization: 'raw', reliable: true });
    const l = this._wire(c, 'host');
    l.isHost = true;
    this.hostLink = l;
    return l;
  }

  async join(code) {
    this.role = 'guest';
    this.code = code;
    this._setStatus('connecting');
    try { await this._open(P_GUEST + rid(8)); }
    catch (e) { this._setStatus('error', this._explain(e)); throw e; }

    const link = this._dialHost();
    const conn = link.conn;
    let opened = false;
    conn.on('open', () => { opened = true; clearTimeout(timer); this._setStatus('waiting'); });
    const fail = msg => { if (!this.destroyed && this.status !== 'online') { this._setStatus('error', msg); this.leave(true); } };
    const timer = setTimeout(() => { if (!opened) fail('Ruang tidak ditemukan atau tidak terjangkau. Periksa kodenya.'); }, 20000);
    this.peer.on('error', e => { if (e?.type === 'peer-unavailable' && !opened) { clearTimeout(timer); fail('Kode ruang tidak ditemukan. Periksa lagi atau minta host membuat ruang baru.'); } });
  }

  /* ---------- lanjutkan sesi setelah refresh ---------- */
  snapshot() {
    return { v: 1, role: this.role, code: this.code, id: this.peer?.id || this.me.id, name: this.me.name,
      known: [...this.known], approved: [...this.approved], hostGone: this.hostGone };
  }

  static valid(s) {
    return !!s && (s.role === 'host' || s.role === 'guest') && /^[A-Z2-9]{6}$/.test(s.code || '')
      && (s.role === 'host' || String(s.id).startsWith(P_GUEST));
  }

  async resume(s) {
    this.role = s.role; this.code = s.code; this.hostGone = !!s.hostGone;
    for (const [i, n] of s.known || []) if (String(i).startsWith(P_GUEST)) this.known.set(i, cleanLabel(n));
    for (const [i, n] of s.approved || []) if (String(i).startsWith(P_GUEST)) this.approved.set(i, cleanLabel(n));
    this._setStatus('connecting');
    try { await this._openRetry(s.role === 'host' ? P_HOST + s.code : s.id, 25); }
    catch (e) { this._setStatus('error', this._explain(e)); throw e; }
    this.me.id = this.peer.id;
    this._setStatus('online');
    if (this.role === 'guest') this._redial();
  }

  /** Tamu: sambungkan ulang ke host (dan ke sesama tamu bila host tak kunjung kembali). */
  _redial() {
    if (this._rd || this.role !== 'guest') return;
    this._rd = true;
    let n = 0;
    const tick = () => {
      if (this.destroyed || this.hostGone) { this._rd = false; return; }
      const h = this.links.get(P_HOST + this.code);
      if (h && h.conn.open && h.ready) { this._rd = false; return; }
      if (!h || (!h.conn.open && Date.now() - h.joinedAt > 8000)) this._dialHost();
      if (n >= 2) for (const [id, name] of this.known) if (this.peer.id > id && !this.links.has(id)) this._dial(id, name);
      if (++n > 60) { this._rd = false; this.emit('notice', 'Host belum kembali. Perangkat lain yang terhubung tetap bisa dipakai.'); return; }
      setTimeout(tick, 5000);
    };
    tick();
  }

  _dial(id, name) {
    const ex = this.links.get(id);
    if (ex && ex.conn.open) return ex;
    const c = this.peer.connect(id, { serialization: 'raw', reliable: true });
    const l = this._wire(c, 'out');
    l.name = name;
    c.on('open', () => { l.ready = true; l.role = l.role || 'guest'; this._markReady(l); });
    return l;
  }

  _explain(e) {
    const t = e?.type;
    if (t === 'timeout' || t === 'network' || t === 'server-error' || t === 'socket-error')
      return 'Tidak bisa menjangkau server perkenalan. Periksa koneksi internet lalu coba lagi.';
    if (t === 'unavailable-id') return 'Sesi ini masih terbuka di tab lain. Tutup tab itu lalu muat ulang.';
    return 'Gagal memulai: ' + (t || 'kesalahan tidak dikenal');
  }

  /** Keluar sungguhan: beri tahu semua perangkat, lalu putus dan bersihkan memori. */
  async exit() {
    for (const l of this.links.values()) if (l.ready) this._tx(l.conn, { t: 'bye' });
    await sleep(250);
    this.leave(true);
  }

  leave(silent = false) {
    this.destroyed = true;
    for (const l of this.links.values()) { l.replaced = true; try { l.conn.close(); } catch { /* */ } }
    for (const c of this.stray.values()) { clearTimeout(c.t); try { c.conn.close(); } catch { /* */ } }
    try { this.peer?.destroy(); } catch { /* */ }
    for (const u of this.urls.values()) URL.revokeObjectURL(u);
    this.urls.clear();
    for (const it of this.items.values()) { it.blob = it.file = it.parts = null; }
    this.items.clear();
    this.links.clear(); this.stray.clear(); this.known.clear(); this.approved.clear();
    this.hostLink = null;
    if (!silent) this._setStatus('closed');
  }

  /** Pulihkan riwayat dari penyimpanan sesi (setelah refresh). */
  restore(list) {
    for (const m of list) {
      const it = { ...m, state: 'done', progress: 1, bytes: m.size || 0, speed: 0, persisted: true, targets: [], done: new Set(), failed: new Set() };
      if (it.kind === 'file') { if (it.dir === 'out') it.file = m.blob; else it.blob = m.blob; }
      delete it.blobRef;
      this._put(it, false);
    }
  }

  /* ---------- kabel koneksi ---------- */
  _wire(conn, via) {
    const old = this.links.get(conn.peer);
    if (old && old.conn !== conn) {
      old.replaced = true;
      if (old.in) { this._finish(old.in, 'error', 'Koneksi diganti'); old.in = null; }
      try { old.conn.close(); } catch { /* */ }
    }
    const link = {
      id: conn.peer, conn, name: null, role: null, ready: false, via, isHost: false,
      queue: Promise.resolve(), abort: new Set(), in: null, kind: null, sas: null, joinedAt: Date.now()
    };
    this.links.set(conn.peer, link);
    link.sasP = new Promise(res => {
      const go = () => sasOf(conn.peerConnection).then(res, () => res(null));
      if (conn.open) go(); else conn.on('open', go);
    }).then(s => { link.sas = s; this.emit('sas', link); this.emit('peers'); return s; });
    const hello = () => this._tx(conn, { t: 'hello', v: 1, name: this.me.name, role: this.role });
    if (conn.open) hello(); else conn.on('open', hello);
    conn.on('data', d => this._rx(link, d));
    conn.on('close', () => this._closed(link));
    conn.on('error', () => this._closed(link));
    conn.on('iceStateChanged', st => {
      if (st === 'failed') this.emit('notice', this.strict
        ? 'Koneksi langsung gagal. Matikan "Mode lokal ketat" di Pengaturan atau pastikan satu WiFi.'
        : 'Koneksi langsung ke perangkat lain gagal. Pastikan keduanya satu WiFi.');
    });
    return link;
  }

  _tx(conn, obj) { try { if (conn.open) conn.send(JSON.stringify(obj)); } catch { /* kanal tertutup */ } }

  _incoming(conn) {
    conn.on('error', () => {});
    if (this.role === 'host') { this._wire(conn, 'in'); return; }
    // tamu: hanya terima perangkat yang sudah diumumkan host
    if (this.known.has(conn.peer)) { this._wire(conn, 'in').name = this.known.get(conn.peer); return; }
    const e = { conn, buf: [], t: setTimeout(() => { this.stray.delete(conn.peer); try { conn.close(); } catch { /* */ } }, 10000) };
    conn.on('data', d => { if (e.buf) e.buf.push(d); });
    this.stray.set(conn.peer, e);
  }

  _adopt(id) {
    const e = this.stray.get(id);
    if (!e) return;
    clearTimeout(e.t);
    this.stray.delete(id);
    const l = this._wire(e.conn, 'in');
    l.name = this.known.get(id);
    const b = e.buf; e.buf = null;
    b.forEach(d => this._rx(l, d));
  }

  _closed(link) {
    if (this.destroyed || link.replaced || this.links.get(link.id) !== link) return;
    this.links.delete(link.id);
    this.emit('gone', link.id);
    if (link.in) { this._finish(link.in, 'error', 'Koneksi terputus'); link.in = null; }
    for (const it of this.items.values()) {
      if (it.dir === 'out' && it.kind === 'file' && it.targets.includes(link.id) && !it.done.has(link.id) && !it.failed.has(link.id)) {
        it.failed.add(link.id); this._settle(it);
      }
    }
    if (link.ready) this.emit('notice', link.left ? `${link.name || 'Perangkat'} keluar dari ruang` : `${link.name || 'Perangkat'} terputus`);
    if (link === this.hostLink && this.status !== 'online') this._setStatus('error', 'Host menutup sambungan sebelum menyetujui.');
    else if (link === this.hostLink) {
      if (link.left) this.emit('notice', 'Host keluar. Perangkat yang sudah terhubung tetap bisa saling kirim.');
      else this._redial();
    }
    this.emit('peers');
  }

  /* ---------- penerimaan pesan ---------- */
  _rx(link, d) {
    if (typeof d !== 'string') return this._chunk(link, d);
    let m; try { m = JSON.parse(d); } catch { return; }
    if (!m || typeof m.t !== 'string') return;

    if (m.t === 'hello') {
      if (link.role) return;
      link.role = m.role === 'host' ? 'host' : 'guest';
      link.name = cleanLabel(m.name);
      if (this.role === 'host' && link.via === 'in') return this._gate(link);
      if (this.role === 'guest' && link.via === 'in') { link.ready = true; this._markReady(link); }
      return;
    }

    // pesan kontrol dari host
    if (this.role === 'guest' && link === this.hostLink) {
      if (m.t === 'welcome') {
        link.ready = true;
        this.me.id = this.peer.id;
        if (this.status !== 'online') this._setStatus('online');
        const peers = Array.isArray(m.peers) ? m.peers.slice(0, 30) : [];
        for (const p of peers) {
          if (typeof p?.id !== 'string' || !p.id.startsWith(P_GUEST) || p.id === this.peer.id) continue;
          this.known.set(p.id, cleanLabel(p.name));
          this._dial(p.id, this.known.get(p.id));
        }
        this._markReady(link);
        return;
      }
      if (m.t === 'denied') { this._setStatus('error', 'Host menolak permintaanmu.'); this.leave(true); return; }
      if (m.t === 'joined' && typeof m.id === 'string' && m.id.startsWith(P_GUEST)) {
        this.known.set(m.id, cleanLabel(m.name));
        this._adopt(m.id);
        return;
      }
    }

    if (!link.ready) return;
    switch (m.t) {
      case 'bye':
        link.left = true;
        this.known.delete(link.id); this.approved.delete(link.id);
        if (link.isHost) this.hostGone = true;
        return;
      case 'file': return this._fileStart(link, m);
      case 'end': return this._fileEnd(link, m);
      case 'cancel': if (link.in && link.in.mid === m.id) { this._finish(link.in, 'cancel', 'Dibatalkan pengirim'); link.in = null; } return;
      case 'abort': if (typeof m.id === 'string') link.abort.add(m.id); return;
      case 'text': return this._textIn(link, m);
    }
  }

  /* host: gerbang persetujuan */
  _gate(link) {
    const admit = () => {
      if (this.links.get(link.id) !== link || link.ready) return;
      this.approved.set(link.id, link.name);
      const existing = [...this.links.values()].filter(l => l.ready && l !== link);
      for (const l of existing) this._tx(l.conn, { t: 'joined', id: link.id, name: link.name });
      this._tx(link.conn, { t: 'welcome', peers: existing.map(l => ({ id: l.id, name: l.name })), host: this.me.name });
      link.ready = true;
      this._markReady(link);
    };
    const deny = () => { this._tx(link.conn, { t: 'denied' }); setTimeout(() => { try { link.conn.close(); } catch { /* */ } }, 300); };
    // perangkat yang sudah pernah disetujui (mis. setelah refresh) masuk lagi tanpa ditanya
    if (!this.approve || this.approved.has(link.id)) return admit();
    link.sasP.then(sas => { if (this.links.get(link.id) === link) this.emit('request', { id: link.id, name: link.name, sas, approve: admit, deny }); });
  }

  _markReady(link) {
    if (!link.ready) return;
    this.emit('peers');
    const probe = n => linkKind(link.conn.peerConnection).then(k => {
      if (k) { link.kind = k; this.emit('peers'); } else if (n < 4) setTimeout(() => probe(n + 1), 900);
    });
    setTimeout(() => probe(0), 600);
  }

  /** Daftar perangkat siap (nama dibedakan bila kembar). */
  devices() {
    const list = [...this.links.values()].filter(l => l.ready && l.name);
    const count = {};
    list.forEach(l => { count[l.name] = (count[l.name] || 0) + 1; });
    const seen = {};
    return list.map(l => {
      let label = l.name;
      if (count[l.name] > 1) { seen[l.name] = (seen[l.name] || 0) + 1; label += ' ' + seen[l.name]; }
      return { id: l.id, name: label, role: l.isHost ? 'host' : 'guest', kind: l.kind, sas: l.sas };
    });
  }
  nameOf(id) { return this.devices().find(d => d.id === id)?.name || 'Perangkat'; }

  /* ---------- item ---------- */
  _put(it, created = false) { this.items.set(it.id, it); this.emit('item', it, created); }
  _tick(it) {
    const now = performance.now();
    const b = it.dir === 'out'
      ? Object.values(it.sent).reduce((a, c) => a + c, 0) / Math.max(1, it.targets.length)
      : it.got;
    it.bytes = b;
    it.progress = it.size ? Math.min(1, b / it.size) : 1;
    if (!it.lt) { it.lt = now; it.lb = b; }
    else if (now - it.lt >= 400) { const inst = (b - it.lb) / ((now - it.lt) / 1000); it.speed = it.speed ? it.speed * 0.6 + inst * 0.4 : inst; it.lt = now; it.lb = b; }
    this.emit('item', it, false);
  }
  _finish(it, state, err) {
    it.state = state; it.error = err || null; it.speed = 0;
    if (state === 'done') { it.progress = 1; it.bytes = it.size; it.parts = null; }
    if (it.parts && state !== 'done') it.parts = null;
    it.endedAt = Date.now();
    this.emit('item', it, false);
  }
  _settle(it) {
    if (it.done.size + it.failed.size < it.targets.length) return;
    if (it.failed.size === 0) this._finish(it, 'done');
    else if (it.done.size > 0) this._finish(it, 'partial', `${it.failed.size} perangkat gagal`);
    else this._finish(it, it.cancelled ? 'cancel' : 'error', it.cancelled ? 'Dibatalkan' : 'Gagal terkirim');
  }

  /** Blob URL untuk preview/unduh (dibuat sekali, dicabut saat item dihapus). */
  urlFor(it) {
    const src = this.blobOf(it);
    if (!src) return null;
    if (!this.urls.has(it.id)) this.urls.set(it.id, URL.createObjectURL(src));
    return this.urls.get(it.id);
  }
  blobOf(it) { return (it.dir === 'out' ? it.file : it.blob) || null; }

  remove(id) {
    const it = this.items.get(id);
    if (!it) return;
    if (it.state === 'active' || it.state === 'queue') this.cancel(id);
    const u = this.urls.get(id); if (u) { URL.revokeObjectURL(u); this.urls.delete(id); }
    it.blob = it.file = it.parts = null;
    this.items.delete(id);
    this.emit('removed', id);
  }

  cancel(id) {
    const it = this.items.get(id);
    if (!it || !['active', 'queue'].includes(it.state)) return;
    if (it.dir === 'out') {
      it.cancelled = true;
      for (const t of it.targets) { const l = this.links.get(t); if (l && !it.done.has(t) && !it.failed.has(t)) this._tx(l.conn, { t: 'cancel', id: it.id }); }
    } else {
      const l = this.links.get(it.from);
      if (l) { this._tx(l.conn, { t: 'abort', id: it.mid }); if (l.in === it) l.in = null; }
      this._finish(it, 'cancel', 'Dibatalkan');
    }
  }

  /* ---------- kirim ---------- */
  _targets(ids) {
    const ready = [...this.links.values()].filter(l => l.ready);
    return ids?.length ? ready.filter(l => ids.includes(l.id)) : ready;
  }

  sendFiles(files, ids) {
    const targets = this._targets(ids);
    if (!targets.length) { this.emit('notice', 'Belum ada perangkat terhubung.'); return []; }
    const out = [];
    for (const f of files) {
      const name = cleanName(f.name, 'file');
      const c = classify(name, f.type);
      const it = {
        id: rid(8), dir: 'out', kind: 'file', name, size: f.size, mime: c.mime, type: c.kind, file: f,
        targets: targets.map(t => t.id), peerName: targets.length === 1 ? this.nameOf(targets[0].id) : `${targets.length} perangkat`,
        sent: {}, done: new Set(), failed: new Set(), state: 'queue', progress: 0, bytes: 0, speed: 0, at: Date.now()
      };
      this._put(it, true);
      for (const l of targets) l.queue = l.queue.then(() => this._pump(l, it)).catch(() => {});
      out.push(it);
    }
    return out;
  }

  async _pump(link, it) {
    const fail = reason => { if (!it.failed.has(link.id) && !it.done.has(link.id)) { it.failed.add(link.id); this._settle(it); } return reason; };
    if (it.cancelled || !link.conn.open || !this.items.has(it.id)) return fail();
    const conn = link.conn, dc = conn.dataChannel, CH = CFG.chunk;
    it.sent[link.id] = 0;
    it.state = 'active';
    this._tx(conn, { t: 'file', id: it.id, name: it.name, size: it.size, mime: it.mime });
    try {
      let off = 0;
      while (off < it.size) {
        if (it.cancelled || link.abort.has(it.id) || !conn.open) throw new Error('stop');
        await drain(dc);
        const buf = await it.file.slice(off, off + CH).arrayBuffer();
        if (!conn.open) throw new Error('closed');
        conn.send(buf);
        off += buf.byteLength;
        it.sent[link.id] = off;
        this._tick(it);
      }
      this._tx(conn, { t: 'end', id: it.id });
      it.done.add(link.id);
      this._settle(it);
    } catch {
      if (conn.open && !link.abort.has(it.id)) this._tx(conn, { t: 'cancel', id: it.id });
      fail();
    }
    link.abort.delete(it.id);
  }

  sendText(text, ids) {
    text = String(text || '').slice(0, CFG.maxText);
    if (!text.trim()) return null;
    const targets = this._targets(ids);
    if (!targets.length) { this.emit('notice', 'Belum ada perangkat terhubung.'); return null; }
    const it = {
      id: rid(8), dir: 'out', kind: 'text', text, name: 'Teks', size: text.length, state: 'done', progress: 1,
      targets: targets.map(t => t.id), peerName: targets.length === 1 ? this.nameOf(targets[0].id) : `${targets.length} perangkat`,
      done: new Set(), failed: new Set(), at: Date.now(), saved: true
    };
    for (const l of targets) this._tx(l.conn, { t: 'text', id: it.id, text });
    this._put(it, true);
    return it;
  }

  /* ---------- terima ---------- */
  _fileStart(link, m) {
    if (link.in) { this._finish(link.in, 'error', 'Terputus di tengah jalan'); link.in = null; }
    const size = Number(m.size);
    if (typeof m.id !== 'string' || m.id.length > 40 || !Number.isFinite(size) || size < 0) return;
    const name = cleanName(m.name, 'file');
    const c = classify(name, m.mime);
    const it = {
      id: `${link.id}:${m.id}`, mid: m.id, dir: 'in', kind: 'file', name, size, mime: c.mime, type: c.kind,
      from: link.id, peerName: link.name, parts: [], got: 0, state: 'active', progress: 0, bytes: 0, speed: 0, at: Date.now()
    };
    link.in = it;
    this._put(it, true);
    if (size === 0) this._fileEnd(link, { id: m.id });
  }

  _chunk(link, buf) {
    const it = link.in;
    if (!it || !link.ready || !(buf instanceof ArrayBuffer)) return;
    it.got += buf.byteLength;
    if (it.got > it.size) {
      this._tx(link.conn, { t: 'abort', id: it.mid });
      this._finish(it, 'error', 'Data melebihi ukuran yang dijanjikan');
      link.in = null; return;
    }
    it.parts.push(buf);
    this._tick(it);
  }

  _fileEnd(link, m) {
    const it = link.in;
    if (!it || it.mid !== m.id) return;
    link.in = null;
    if (it.got !== it.size) return this._finish(it, 'error', 'Ukuran tidak cocok');
    it.blob = new Blob(it.parts, { type: it.mime });
    this._finish(it, 'done');
  }

  _textIn(link, m) {
    if (typeof m.text !== 'string' || !m.text.trim()) return;
    const text = m.text.slice(0, CFG.maxText);
    this._put({
      id: `${link.id}:${String(m.id).slice(0, 40)}`, dir: 'in', kind: 'text', text, name: 'Teks', size: text.length,
      from: link.id, peerName: link.name, state: 'done', progress: 1, at: Date.now()
    }, true);
  }
}
