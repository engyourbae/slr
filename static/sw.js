/* SyncLutio service worker: cache shell agar bisa dibuka offline + penerima menu Bagikan (Android). */
const V = 'synclutio-shell-v1.1.1-rs3';
const SHARE = 'synclutio-share';
const SHELL = [
  './', 'index.html', 'manifest.webmanifest', 'css/app.css',
  'js/theme.js', 'js/boot.js', 'js/vendor/jsqr.js', 'js/vendor/peerjs.min.js',
  'pkg/synclutio.js', 'pkg/synclutio_bg.wasm',
  'fonts/plus-jakarta.woff2', 'fonts/jetbrains-mono-latin-400-normal.woff2', 'fonts/jetbrains-mono-latin-600-normal.woff2',
  'icons/favicon.svg', 'icons/icon-192.png', 'icons/icon-512.png'
];

self.addEventListener('install', e => {
  e.waitUntil(caches.open(V).then(c => c.addAll(SHELL.map(u => new Request(u, { cache: 'reload' })))).then(() => self.skipWaiting()));
});

self.addEventListener('activate', e => {
  e.waitUntil(
    caches.keys().then(keys => Promise.all(keys.filter(k => k !== V && k !== SHARE).map(k => caches.delete(k))))
      .then(() => self.clients.claim())
  );
});

async function handleShare(req) {
  const scope = self.registration.scope;
  const fd = await req.formData();
  const cache = await caches.open(SHARE);
  for (const k of await cache.keys()) await cache.delete(k);
  let i = 0;
  for (const f of fd.getAll('files')) {
    if (!(f instanceof File)) continue;
    await cache.put(new Request(new URL('shared/' + i++, scope)), new Response(f, {
      headers: { 'Content-Type': f.type || 'application/octet-stream', 'X-Name': encodeURIComponent(f.name) }
    }));
  }
  const t = { title: fd.get('title') || '', text: fd.get('text') || '', url: fd.get('url') || '' };
  if (t.title || t.text || t.url) {
    await cache.put(new Request(new URL('shared-text', scope)), new Response(JSON.stringify(t), { headers: { 'Content-Type': 'application/json' } }));
  }
  return Response.redirect(new URL('./?share=1', scope).href, 303);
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
    e.respondWith(
      fetch(req, { cache: 'no-cache' }).then(r => { const c = r.clone(); caches.open(V).then(ch => ch.put('index.html', c)); return r; })
        .catch(() => caches.match('index.html'))
    );
    return;
  }
  // jaringan dulu (selalu versi terbaru, lewati cache HTTP browser), cache hanya cadangan offline
  e.respondWith(
    fetch(req, { cache: 'no-cache' }).then(r => {
      if (r.ok) { const c = r.clone(); caches.open(V).then(ch => ch.put(req, c)); }
      return r;
    }).catch(() => caches.match(req))
  );
});
