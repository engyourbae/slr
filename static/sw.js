/* SyncLutio service worker: shell di-cache (cache-first, jadi buka aplikasi instan & offline) + penerima menu Bagikan (Android).
   Nama cache V diberi cap versi+waktu oleh scripts/build.sh pada setiap build, sehingga tiap deploy memperbarui shell. */
importScripts('js/sweep.js');
const V = 'synclutio-shell-v2.1.2-rs8';
const SHARE = 'synclutio-share';
const SHELL = [
  './', 'index.html', 'manifest.webmanifest', 'css/app.css',
  'js/theme.js', 'js/boot.js', 'js/sweep.js', 'js/vendor/jsqr.js', 'js/vendor/peerjs.min.js',
  'pkg/synclutio.js', 'pkg/synclutio_bg.wasm',
  'fonts/plus-jakarta.woff2', 'fonts/jetbrains-mono-latin-400-normal.woff2', 'fonts/jetbrains-mono-latin-600-normal.woff2',
  'icons/favicon.svg', 'icons/icon-192.png', 'icons/icon-512.png'
];

self.addEventListener('install', e => {
  e.waitUntil(caches.open(V).then(c => c.addAll(SHELL.map(u => new Request(u, { cache: 'reload' })))).then(() => self.skipWaiting()));
});

/* Orphan cleanup: cache versi lama + titipan Bagikan yang kedaluwarsa. */
async function sweep() {
  try {
    for (const k of await caches.keys()) if (k !== V && k !== SHARE) await caches.delete(k);
    const cache = await caches.open(SHARE);
    const now = Date.now();
    for (const req of await cache.keys()) {
      const res = await cache.match(req);
      if (SLSweep.expired(res && res.headers.get('X-Saved'), now)) await cache.delete(req);
    }
  } catch (_) { /* abaikan */ }
}

self.addEventListener('activate', e => {
  e.waitUntil(sweep().then(() => self.clients.claim()));
});

self.addEventListener('message', e => {
  if (e.data === 'sweep') e.waitUntil(sweep());
});

async function handleShare(req) {
  const scope = self.registration.scope;
  const fd = await req.formData();
  const cache = await caches.open(SHARE);
  for (const k of await cache.keys()) await cache.delete(k);
  const stamp = String(Date.now());
  let i = 0;
  for (const f of fd.getAll('files')) {
    if (!(f instanceof File)) continue;
    await cache.put(new Request(new URL('shared/' + i++, scope)), new Response(f, {
      headers: { 'Content-Type': f.type || 'application/octet-stream', 'X-Name': encodeURIComponent(f.name), 'X-Saved': stamp }
    }));
  }
  const t = { title: fd.get('title') || '', text: fd.get('text') || '', url: fd.get('url') || '' };
  if (t.title || t.text || t.url) {
    await cache.put(new Request(new URL('shared-text', scope)), new Response(JSON.stringify(t), { headers: { 'Content-Type': 'application/json', 'X-Saved': stamp } }));
  }
  return Response.redirect(new URL('./?share=1', scope).href, 303);
}

/* Cache-first: shell sudah ada di cache versi ini, jadi tanpa tunggu jaringan. Selain shell, ambil dari jaringan lalu simpan. */
async function cacheFirst(req, nav) {
  const cache = await caches.open(V);
  const hit = await cache.match(nav ? 'index.html' : req);
  if (hit) return hit;
  try {
    const r = await fetch(req);
    if (r.ok && !nav) cache.put(req, r.clone());
    return r;
  } catch (err) {
    const fallback = await cache.match('index.html');
    if (nav && fallback) return fallback;
    throw err;
  }
}

self.addEventListener('fetch', e => {
  const req = e.request;
  const url = new URL(req.url);
  if (url.origin !== location.origin) return;

  if (req.method === 'POST' && url.href === new URL('share-target', self.registration.scope).href) {
    e.respondWith(handleShare(req));
    return;
  }
  if (req.method !== 'GET') return;

  if (req.mode === 'navigate') {
    // hanya halaman utama (akar scope atau index.html) yang dilayani dari cache; halaman lain (mis. 404) lewat jaringan
    const root = new URL(self.registration.scope).pathname;
    const isApp = url.pathname === root || url.pathname === root + 'index.html';
    if (isApp) e.respondWith(cacheFirst(req, true));
    return;
  }
  e.respondWith(cacheFirst(req, false));
});
