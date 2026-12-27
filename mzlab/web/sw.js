// @ts-strict
// Service worker of the browser version (added to the site root by tools/build_site.py; the local program does not use it).
// App files are cache-first: the cache name carries the hash of the whole site, so a file in it is the right version by construction and
// needs no revalidation. A miss is fetched, checked against the SHA-256 of static/sw-manifest.json and stored; the cache is also filled in the
// background from that manifest. Navigations are network-first (short timeout, navigation preload), so a new deploy is seen at the next page load;
// `?nav=cache` (remembered, `?nav=network` undoes it) answers them from a complete cache and shows a newer version one load later (service-worker.md).
// A page keeps the version it was loaded with, however many deploys come while it is open (`ofVersion`): never the scripts of two versions in one page.
// The big, rarely changing files (Ketcher; the Python of mzFinder) live in their own cache. Offline, everything comes from the caches.
try { importScripts("static/nomi.js"); } catch (_) { /* local testing */ }
const APPV = "__APP__";
try { importScripts("static/sw-packs.js?v=" + APPV); } catch (_) { /* without it every file is fetched on its own */ }
// What a first visit asks for while it starts, written here by `seal_sw` (tools/build_site.py): path -> SHA-256 of the page, of the files the page before the
// reload has read (`adelantar`), of the pack of the small files (PACK1) and of the big ones. Empty in the sources.
/** @type {Record<string, string>} */
const EARLY = {};
const [PACK1, PACK2] = ["first", "open"].map(n => Object.keys(EARLY).find(p => p.startsWith(`static/startup-pack-${n}-`)) || "");
const APPFX = typeof NOMI !== "undefined" ? NOMI.CACHE_APP : "mzlab-app-", APP = APPFX + APPV, BIG = (typeof NOMI !== "undefined" ? NOMI.CACHE_BIG : "mzlab-big-") + "__BIG__";
/** @type {ServiceWorkerGlobalScope} */
const sw = /** @type {any} */ (self);
const BASE = new URL("./", location.href);                       // the site root: this file sits there
const NC = { cache: /** @type {RequestCache} */ ("no-cache") };  // revalidate: GitHub Pages sends max-age=600
const NAV_MS = 3000, SKIP_MS = 20000, FILL_AFTER_MS = 2500, FILL_PARALLEL = 6, FILL_RETRY_MS = 30000, FILL_RETRY_MAX_MS = 600000;
const MARK = new URL(".fill-done", BASE).href;                   // present in the app cache once the background fill finished
const NEVER = new Set(["static/manifest.json", "static/build.json", "static/sw-manifest.json"]);   // answer for the build itself: always from the network
const T0 = Date.now();
let stale = false;     // the site on the network is a newer version than this worker: the cache is bypassed until the new worker takes over
let newApp = "";       // while stale: the version on the network
/** @type {Record<string, string>} */
let nuevo = {};        // while stale: path -> SHA-256 of the newer version, so a cached file whose bytes did not change still answers from the cache
/** @type {Promise<void> | null} */
let fill = null;
// The page-load switch, kept in a cache of its own (activate keeps it; «Delete everything» removes it). Network first is the default.
const OPZ = (typeof NOMI !== "undefined" ? NOMI.CACHE_PREFIX : "mzlab-") + "opz", NAVK = new URL(".nav-cache", BASE).href;
/** @type {Promise<boolean> | null} */
let navP = null;
const navCache = () => navP || (navP = caches.match(NAVK, { cacheName: OPZ }).then(r => {      // a lookup, not an open: no empty cache for everyone
  if (r) console.info("[mzLab] sw: page loads cache first (?nav=cache; ?nav=network for network first)");
  return !!r;
}).catch(() => false));
/** Removes one switch; the cache goes when it holds none (no empty cache left behind). */
const quitarOpz = async (/** @type {string} */ k) => {
  const otra = k === NAVK ? LIGERA : NAVK;
  if (await caches.match(otra, { cacheName: OPZ })) await (await caches.open(OPZ)).delete(k); else await caches.delete(OPZ);
};
// Light mode of the page (leggera.js): no background fill while it is on. Every page tells the worker at load and at each switch; the switch is kept
// next to the page-load one, so a worker the browser restarted remembers it before any page speaks.
const LIGERA = new URL(".light", BASE).href;
/** @type {boolean | null} */
let ligera = null;
const ligeraDe = async () => ligera ?? (ligera = !!(await caches.match(LIGERA, { cacheName: OPZ }).catch(() => null)));
/** `?nav=cache` / `?nav=network` of a page load sets the switch; navigation preload only serves the network-first mode. */
const impostaNav = async (/** @type {boolean} */ on) => {
  if (await navCache() === on) return;                               // an address that keeps the query: nothing to write at every load
  navP = Promise.resolve(on);
  console.info("[mzLab] sw: page loads", on ? "cache first (?nav=cache)" : "network first (?nav=network)");
  try { if (on) await (await caches.open(OPZ)).put(NAVK, new Response("1")); else await quitarOpz(NAVK); } catch (_) { /* storage full: this run only */ }
  await preload(!on);
};
const preload = async (/** @type {boolean} */ on) => {
  try { const np = sw.registration.navigationPreload; if (np) await (on ? np.enable() : np.disable()); } catch (_) { /* not supported */ }
};
// nav=cache: this worker answered (or, restarted, may have answered) its pages from its complete cache, so they are of ITS version: a newer manifest
// on the network does not make it stale (the pages would get files of two versions); it only starts the update. undefined: not known in this run.
/** @type {boolean | undefined} */
let fijo;
const fijoDe = async () => fijo ?? (fijo = await navCache() && !!(await (await abrirApp()).match(MARK)));
// Cross-origin isolation (SharedArrayBuffer) without server headers: every same-origin response gets COOP/COEP/CORP, also from the cache.
// Everything of the site is same-origin; cross-origin fetches of the page are CORS requests, which require-corp does not block.
// Not in WebKit (NOMI.ISOLATES): there null takes COEP off a copy stored by an older worker. COOP stays: it alone isolates nothing, and without it a load
// that a deploy interrupts left its failed files in the memory of the page's process, so the next reloads missed them too.
const ISOLA = typeof NOMI === "undefined" || NOMI.ISOLATES;
/** @type {[string, string | null][]} */
const ISO = [["Cross-Origin-Embedder-Policy", ISOLA ? "require-corp" : null], ["Cross-Origin-Opener-Policy", "same-origin"], ["Cross-Origin-Resource-Policy", "same-origin"],
  // the worker is the cache: without this the browser's memory cache (max-age=600 of the origin) would hand a file of the previous version to the next page without asking us
  ["Cache-Control", "no-cache"]];
// The copies are stored with these headers (`guardar`) and a copy that has them is answered as the cache gave it: a new Response per hit pipes each of
// the ~300 bodies of a load through this worker's thread (warm `qqReady` ~100 ms later, service-worker.md). Not for the code cache: Chromium keeps
// none for a built Response, stored or not. A copy stored by an older worker (no headers) is still wrapped until a deploy carries it over (`heredado`).
/** @param {Response} res */
const isolata = res => {
  if (res.status === 0 || res.type === "opaqueredirect" || ISO.every(([k, v]) => res.headers.get(k) === v)) return res;
  const h = new Headers(res.headers);
  for (const [k, v] of ISO) if (v === null) h.delete(k); else h.set(k, v);
  return new Response(res.body, { status: res.status, statusText: res.statusText, headers: h });
};
/** SHA-256 (hex) of the body of a response, which stays readable. */
const shaDe = async (/** @type {Response} */ r) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", await r.clone().arrayBuffer()))].map(b => b.toString(16).padStart(2, "0")).join("");
/** Path of a URL under the site root as the manifest writes it; the folders answer with their index.html. */
const rel = (/** @type {URL} */ u) => {
  let p = u.pathname.slice(BASE.pathname.length);
  try { p = decodeURIComponent(p); } catch (_) { /* keep as is */ }
  return p === "" || p.endsWith("/") ? p + "index.html" : p;
};
/** @type {Promise<Record<string, string> | null> | null} */
let manP = null;
let visto = false;   // this run of the worker has asked the manifest: the browser stops an idle worker and starts it again with `stale` forgotten
/** @type {Set<string>} */
let nofill = new Set();
let packs = false;     // the site has packs for an empty cache (static/packs/, tools/site_packs.py)
/** Path -> SHA-256 of the files of THIS version (null: manifest unreachable, or it describes another version, which sets `stale`). */
const manifestoSw = () => manP || (manP = (async () => {
  try {
    const r = await fetch(new URL("static/sw-manifest.json", BASE).href, NC);
    if (!r.ok) throw new Error("manifest");
    const j = await r.json();
    visto = true;
    if (j.app !== APPV && await fijoDe()) { sw.registration.update().catch(() => {}); return null; }
    if (j.app !== APPV) { stale = true; newApp = String(j.app); nuevo = j.files || {}; sw.registration.update().catch(() => {}); return null; }
    stale = false;
    /** @type {Record<string, string>} */
    const out = {};
    nofill = new Set(j.nofill || []);
    packs = !!j.packs;
    for (const [k, v] of Object.entries(j.files || {})) out[k] = String(v);
    keepManifest(String(j.commit || ""), out);
    return out;
  } catch (_) { manP = null; visto = true; return null; }      // offline: the cache answers
})());
/** Expected SHA-256 of the cacheable file `u`, or undefined (not part of this build, never cached, library, vendor, API). */
const expected = async (/** @type {URL} */ u) => {
  const p = rel(u);
  if (NEVER.has(p) || p.startsWith("static/librerie/") || p.startsWith("static/vendor/") || u.pathname.includes("/api/")) return undefined;
  return firstVisit && EARLY[p] || ((await manifestoSw()) || {})[p];
};
/** `fetch`, never a 304: on a reload WebKit asks the worker with its own If-None-Match, and the bare 304 has no body to give back. Asked again by address, without that header. */
const pedir = async (/** @type {Request} */ req, /** @type {RequestInit} */ o) => { const r = await fetch(req, o); return r.status === 304 ? fetch(req.url, { ...o, cache: "reload" }) : r; };
/** Fetches `req`; `ok` is true when the body is the one the manifest promises (HTTP cache first, then a revalidation). */
const traer = async (/** @type {Request} */ req, /** @type {string | undefined} */ want, fresh = false, /** @type {AbortSignal | undefined} */ signal = undefined) => {
  if (!want) return { res: await pedir(req, { ...NC, signal }), ok: false };
  let res = await pedir(req, fresh ? { ...NC, signal } : { signal });
  if (res.status === 200 && await shaDe(res) === want) return { res, ok: true };
  res = await pedir(req, { ...NC, signal });
  return { res, ok: res.status === 200 && await shaDe(res) === want };
};
/** The modules on their way from the network, by path: two workers of the page ask for the reader of the file at the same moment, and without this each took its own copy. */
/** @type {Map<string, Promise<{ res: Response, ok: boolean }>>} */
const enCamino = new Map();
/** `get()`, or a copy of what another request for the same .wasm is already taking (not stored again: `ok` false). When that one fails or is cancelled, this request asks for itself. */
const unaVez = async (/** @type {Request} */ req, /** @type {string | undefined} */ want, /** @type {() => Promise<{ res: Response, ok: boolean }>} */ get) => {
  const k = rel(new URL(req.url));
  if (!want || !k.endsWith(".wasm") && !(k in EARLY)) return get();
  const others = enCamino.get(k), first = others && await others.catch(() => null);      // no wait when nobody asks: the next request must find this one in the map
  if (first?.ok) return { res: first.res.clone(), ok: false };
  const p = get();
  enCamino.set(k, p);
  try { const o = await p; return { res: o.res.clone(), ok: o.ok }; } finally { if (enCamino.get(k) === p) enCamino.delete(k); }
};
/** The small files of a first visit, path -> text, from the pack of the start (`small`: on its way, or there) and from the one of the first file opened; empty again once they are in the cache (`stored`). */
const texts = /** @type {Map<string, string>} */ (new Map());
let small = Promise.resolve();
let stored = Promise.resolve();
let firstVisit = false;     // a first visit, and the manifest is still on its way: the hashes of EARLY answer for it
/** First visit in a browser that isolates: the page is about to reload once (`isolateOnce`, browser.js), and what it was downloading would stop and start again. This worker
 * outlives the reload, so it takes the files of the start from `install` on, and the reloaded page finds them here. */
const adelantar = () => {
  firstVisit = true;
  manifestoSw().finally(() => { firstVisit = false; });
  const take = async (/** @type {string} */ p, priority = /** @type {RequestPriority} */ ("high")) => { const res = await fetch(dirDe(p), { priority }); return { res, ok: res.status === 200 && await shaDe(res) === EARLY[p] }; };
  const open = (/** @type {string} */ p, /** @type {RequestPriority} */ priority) => take(p, priority).then(async o => { if (o.ok) for (const [k, t] of await o.res.json()) texts.set(k, t); }).catch(() => {});
  small = open(PACK1, "high");
  const big = Object.keys(EARLY).filter(p => p !== PACK1 && p !== PACK2 && p !== "index.html").map(p => {
    const got = take(p, p.endsWith(".wasm") ? "low" : "high");
    enCamino.set(p, got);
    return got.then(async o => { if (o.ok && !stale) await guardar(await abrirApp(), new Request(dirDe(p)), o.res); }).catch(() => {}).finally(() => { if (enCamino.get(p) === got) enCamino.delete(p); });
  });
  // the pack of the first file opened comes after everything the start needs. The small files are stored when the page is quiet: a hundred writes would slow its start; in Light mode too, which has no fill
  stored = Promise.all([small, ...big]).then(() => PACK2 ? open(PACK2, "low") : undefined).then(async () => {
    await quieto();
    const c = await abrirApp();
    for (const [p, t] of texts) if (PACKS && !stale) await guardarFill(c, p, PACKS.texto(p, t));
  }).catch(() => {}).finally(() => texts.clear());
};
/** The app cache, opened once: opening it for each of the ~400 requests of a load is a queue of its own. */
/** @type {Promise<Cache> | null} */
let appCache = null;
const abrirApp = () => appCache || (appCache = caches.open(APP).catch(err => { appCache = null; throw err; }));
/** The copy in `cache`; a URL with a query is looked up ignoring it (the query only busts browser caches), which scans the cache, so only then. A lookup the browser fails is a miss: the network answers. */
const buscar = (/** @type {Cache} */ cache, /** @type {Request} */ req) => cache.match(req, new URL(req.url).search ? { ignoreSearch: true } : undefined).catch(() => undefined);
/** The app caches of earlier versions, kept until this version's fill is done: a file whose bytes did not change is copied from them, not
 * downloaded again (after a deploy most files are the same; the HTTP cache of a visit days later no longer has them). */
/** @type {Promise<string[]> | null} */
let prevP = null;
const previas = () => prevP || (prevP = caches.keys().then(k => k.filter(n => n.startsWith(APPFX) && n !== APP)).catch(() => []));
/** The copy of `req` in an earlier version's cache when its SHA-256 is the one this version's manifest promises, else null. */
const heredado = async (/** @type {Request} */ req, /** @type {string | undefined} */ want, /** @type {string[] | undefined} */ names = undefined) => {
  if (!want) return null;
  for (const n of names || await previas()) {
    try {
      // Another worker may have deleted this cache since previas(). Opening it would recreate it.
      const hit = await caches.match(req, { cacheName: n, ignoreSearch: !!new URL(req.url).search });
      if (hit && hit.status === 200 && await shaDe(hit) === want) return hit;
    } catch (_) { /* that cache is gone: the network answers */ }
  }
  return null;
};
/** Deletes the earlier versions' caches once this version's cache is complete. Only the worker of the version on the network does it (manifest
 * asked again): an older worker still running would otherwise drop the cache of the newer one. */
const olvidar = async () => {
  if (sw.registration.installing || sw.registration.waiting || !(await previas()).length) return;     // a worker not active yet: the active one still serves those caches
  manP = null;
  if (!await manifestoSw() || stale) return;
  const open = new Set((await sw.clients.matchAll({ type: "all", includeUncontrolled: true })).map(c => c.id)), kept = [];
  for (const n of [APP, ...await previas()]) {
    const cache = await caches.open(n), pages = (await cache.keys()).filter(r => r.url.startsWith(PAGE)), gone = pages.filter(r => !open.has(r.url.slice(PAGE.length)));
    if (n === APP) { for (const r of gone) if (!pageOf.has(r.url.slice(PAGE.length))) await cache.delete(r); }      // one this run has seen may still be loading: not a client yet
    else if (gone.length < pages.length) kept.push(n);                 // a page of that version is still open: its files stay until it is closed (`tidy`)
    else await caches.delete(n);
  }
  prevP = Promise.resolve(kept);
};
// The version of each open page and of its workers, also kept as an entry of that version's cache (this worker is stopped when idle, replaced by a deploy), next to its manifest.
const PAGE = new URL(".page/", BASE).href, MANIFEST = new URL(".manifest", BASE).href;
const pageOf = /** @type {Map<string, string>} */ (new Map()), manifests = /** @type {Map<string, Promise<{ commit: string, files: Record<string, string> } | null>>} */ (new Map());
const keepManifest = async (/** @type {string} */ commit, /** @type {Record<string, string>} */ files) => {
  try { const c = await abrirApp(); if (!await c.match(MANIFEST)) await c.put(MANIFEST, new Response(JSON.stringify({ commit, files }))); } catch (_) { /* storage full: asked again at the next page load */ }
};
const manifestOf = (/** @type {string} */ v) => {
  const m = manifests.get(v) || caches.match(MANIFEST, { cacheName: APPFX + v }).then(r => r ? r.json() : null).catch(() => null);
  manifests.set(v, m.then(j => { if (!j) manifests.delete(v); return j; }));
  return m;
};
const bind = async (/** @type {string} */ id, /** @type {string} */ v) => {
  if (!id || !v) return;
  pageOf.set(id, v);
  try { await (await caches.open(APPFX + v)).put(PAGE + id, new Response(v)); } catch (_) { /* storage full: this run only */ }
};
/** The version of a page or of a worker, "" when not known (loaded before this worker had control, and its commit is of no version kept here). */
const versionOf = async (/** @type {string} */ id) => {
  const had = id ? pageOf.get(id) : "";
  if (had !== undefined) return had;
  let v = await caches.match(PAGE + id).then(r => r ? r.text() : "").catch(() => "");
  if (!v) {      // a worker started from a blob has no request here: it is of the version of the open pages, when they agree. Not clients.get(id): Firefox answers it only when that worker is ready, after the scripts it asks for here
    const w = await sw.clients.matchAll({ type: "window" }), all = w.some(c => c.id === id) ? [] : await Promise.all(w.map(c => versionOf(c.id)));
    if (all.length && all.every(x => x === all[0])) v = all[0];
  }
  if (!pageOf.get(id)) pageOf.set(id, v); return v;
};
/** A page loaded without this worker (first visit, Shift+reload) says its commit: it gets its version, and this worker. */
const pageSays = async (/** @type {Client} */ c, /** @type {string} */ commit) => {
  if (!commit || await versionOf(c.id) || !await manifestoSw() && !stale) return;
  for (const n of await caches.keys()) {
    const v = n.startsWith(APPFX) ? n.slice(APPFX.length) : "";
    if (v && (await manifestOf(v))?.commit === commit) { await bind(c.id, v); await sw.clients.claim(); return; }
  }
};
/** The file `req` for a page of version `v` (null: the rules of `app` decide). One that changed since and is in no cache is lost: the page gets the newer one and says so (`sw-old`, sw-avviso.js). */
const ofVersion = async (/** @type {string} */ v, /** @type {Request} */ req, /** @type {string} */ id, /** @type {(p: Promise<unknown>) => void} */ later) => {
  const cacheName = APPFX + v, hit = await (v === APPV ? abrirApp().then(c => buscar(c, req)) : caches.match(req, { cacheName, ignoreSearch: !!new URL(req.url).search })).catch(() => undefined);
  if (hit || v === newApp || v === APPV && (firstVisit || await manifestoSw() || !stale)) return hit || null;
  const want = (await manifestOf(v))?.files[rel(new URL(req.url))];
  if (!want) return null;
  const prev = await heredado(req, want, (await caches.keys()).filter(n => n.startsWith(APPFX) && n !== cacheName));
  const { res, ok } = prev ? { res: prev, ok: true } : await twice(req, want);
  if (ok) later(caches.open(cacheName).then(c => guardar(c, req, res)));
  else later(sw.clients.matchAll({ type: "window" }).then(async all => { for (const c of all) if (c.id === id || await versionOf(c.id) === v) c.postMessage({ op: "sw-old" }); }));
  return res;
};
/** The page's own network requests go first: while one is open the fill starts no fetch and the ones it has open are stopped (and fetched again
 * once the page is served). On a slow link a module read on first use otherwise shared the link with six files of the fill. */
let pageNet = 0, calmed = () => {};
/** @type {Promise<void>} */
let calm = Promise.resolve();
/** @type {Set<AbortController>} */
const fillNet = new Set();
const primero = async (/** @type {() => Promise<any>} */ fn) => {
  if (!pageNet++) calm = new Promise(r => { calmed = r; });
  fillNet.forEach(c => c.abort());
  try { return await fn(); } finally { if (!--pageNet) calmed(); }
};
/** `traer` for the page: one dropped connection must not take a script away from it. */
const twice = (/** @type {Request} */ req, /** @type {string | undefined} */ want, fresh = false) => primero(() => traer(req, want, fresh).catch(err => {
  if (req.signal?.aborted) throw err;                                // the page left: nobody waits for it
  console.warn("[mzLab] sw: asked again after", String(err), rel(new URL(req.url)));
  return traer(req, want, fresh);
}));
/** `traer` for the fill: waits while the page has requests open, and starts again when one of them stopped it. */
const traerFill = async (/** @type {Request} */ req, /** @type {string} */ want) => {
  for (;;) {
    while (pageNet) await calm;
    const c = new AbortController();
    fillNet.add(c);
    try { return await traer(req, want, false, c.signal); }
    catch (err) { if (!c.signal.aborted) throw err; }
    finally { fillNet.delete(c); }
  }
};
const guardar = async (/** @type {Cache} */ cache, /** @type {Request} */ req, /** @type {Response} */ res) => {
  try { await cache.put(req, isolata(res.clone())); } catch (_) { /* storage full: serve anyway */ }
};
/** The address of a path of the manifest. */
const dirDe = (/** @type {string} */ p) => new URL(p.split("/").map(encodeURIComponent).join("/"), BASE).href;
/** Stores a file of the fill; the page is also asked for as its folder. */
const guardarFill = async (/** @type {Cache} */ cache, /** @type {string} */ p, /** @type {Response} */ res) => {
  await guardar(cache, new Request(dirDe(p)), res);
  if (p.endsWith("index.html")) await guardar(cache, new Request(dirDe(p.slice(0, -"index.html".length))), res);
};
const QUIET_MS = 1000, QUIET_MAX_MS = 10000;
let lastAsk = 0;
/** Waits until the page has asked for nothing for QUIET_MS (at most QUIET_MAX_MS, then only until its open requests end): on a slow PC the fill starts while the page is still loading. */
const quieto = async () => {
  for (const end = Date.now() + QUIET_MAX_MS; (pageNet || Date.now() - lastAsk < QUIET_MS) && Date.now() < end;) await new Promise(r => setTimeout(r, 200));
  while (pageNet) await calm;
};
/** The packs of the site (sw-packs.js); null: every file is fetched on its own. @type {SwPacks | null} */
const PACKS = /** @type {any} */ (sw).SWPACKS ? /** @type {any} */ (sw).SWPACKS({ NC, dirDe, shaDe, traer, traerFill, guardar, guardarFill, manifestoSw, previas, heredado, quieto, packs: () => packs, stop: () => stale || !!ligera }) : null;
/** Fills the app cache with every file of the manifest the page has not loaded yet (a few at a time, not blocking anything); true once no
 * further attempt is needed (marked complete, or the worker is stale). */
const llenar = async () => {
  try {
    const cache = await abrirApp();
    if (await cache.match(MARK)) { await olvidar(); return true; }
    const man = await manifestoSw();
    if (!man) return false;
    const todo = Object.keys(man).filter(p => !nofill.has(p));
    await stored;
    const have = new Set((await cache.keys()).map(r => r.url));       // one listing: asking the cache once per file is slow
    if (PACKS) await PACKS.llenarPacks(cache, man, have, todo).catch(err => console.warn("[mzLab] sw: packs not used", String(err)));
    let failed = 0;
    const worker = async () => {
      for (let p = todo.pop(); p !== undefined; p = todo.pop()) {
        try {
          const req = new Request(dirDe(p));
          if (stale || ligera) { failed++; continue; }                 // Light mode turned on during the fill: what is stored stays, the rest waits
          if (have.has(req.url)) continue;
          const prev = await heredado(req, man[p]);
          const { res, ok } = prev ? { res: prev, ok: true } : await traerFill(req, man[p]);
          if (ok && !stale) {
            await guardarFill(cache, p, res);
          } else failed++;
        } catch (_) { failed++; }
      }
    };
    await Promise.all(Array.from({ length: FILL_PARALLEL }, worker));
    if (!failed && !stale) { await cache.put(MARK, new Response("ok")); await olvidar(); return true; }
    return stale;
  } catch (_) { return false; }
};
let filled = false, retry = FILL_RETRY_MS, notBefore = 0;
/** A reset (reset.js, or the browser's own) deleted the app cache, but the page it reloads can find this same worker still running: the open cache still answers with the files that were to go. Dropped, and filled again. */
const comprobar = async () => {
  if (!appCache || !await appCache.catch(() => null) || await caches.has(APP).catch(() => true)) return;
  appCache = prevP = fill = null; filled = false; notBefore = 0; retry = FILL_RETRY_MS;
};
/** Starts the fill FILL_AFTER_MS after the worker started, so the page's own requests go first. A fill with a failed file is started again by
 * the first request after a pause that doubles each time (it fetches only what is still missing): otherwise one dropped file left the cache
 * incomplete, and the site broken offline, for the whole life of the worker. */
const arrancar = () => {
  if (fill || Date.now() < notBefore) return fill || Promise.resolve();
  const mine = fill = new Promise(r => setTimeout(r, Math.max(0, FILL_AFTER_MS - (Date.now() - T0)))).then(ligeraDe).then(async l => /** @type {boolean | "light"} */ (l ? "light" : await llenar())).then(done => {
    if (fill !== mine) return;                                       // the cache it filled is gone (`comprobar`)
    if (done === "light") { fill = null; return; }                     // Light mode: nothing fetched ahead; the switch to off starts it (ponerLigera)
    if (done) { filled = true; return; }
    notBefore = Date.now() + retry; retry = Math.min(retry * 2, FILL_RETRY_MAX_MS); fill = null;
  });
  return mine;
};
sw.addEventListener("install", (/** @type {ExtendableEvent} */ e) => e.waitUntil((async () => {
  // nav=cache and an older version active: this one fills its whole cache now and waits; the pages of the older one keep their files, and the
  // next page load takes this one over (`navegar`). An incomplete fill fails the install: the next check starts it again (what is stored stays)
  if (sw.registration.active && await navCache()) {
    await new Promise(r => setTimeout(r, FILL_AFTER_MS));            // the boot of the page that found the update goes first
    if (!await llenar()) throw new Error("cache incomplete");
    filled = true;
    for (const c of await sw.clients.matchAll({ type: "window", includeUncontrolled: true })) c.postMessage({ op: "sw-nuova" });
    return;
  }
  if (sw.registration.active) setTimeout(() => sw.skipWaiting(), SKIP_MS); else sw.skipWaiting();      // while a page loads, asking makes Chromium restart the older worker, and a file of the page can be lost: `empujar` tells when it is quiet
  if (PACK1 && ISOLA && PACKS && !sw.registration.active) adelantar();
  arrancar();                                                          // not awaited: the first page must not wait for it
})()));
/** The page's Light mode: kept, and the fill resumes at once (no back-off) when it turns off. */
const ponerLigera = async (/** @type {boolean} */ on) => {
  const was = await ligeraDe(); ligera = on;
  if (was !== on) try { if (on) await (await caches.open(OPZ)).put(LIGERA, new Response("1")); else await quitarOpz(LIGERA); } catch (_) { /* storage full: this run only */ }
  if (!on && !filled && !stale) { notBefore = 0; retry = FILL_RETRY_MS; await arrancar(); }
};
sw.addEventListener("message", (/** @type {ExtendableMessageEvent} */ e) => {
  if (e.data && e.data.op === "sw-attiva") sw.skipWaiting();
  else if (e.data && e.data.op === "sw-page" && e.source && "id" in e.source) e.waitUntil(pageSays(/** @type {Client} */ (e.source), String(e.data.commit)));
  else if (e.data && e.data.op === "sw-light") e.waitUntil(ponerLigera(!!e.data.on));
});
sw.addEventListener("activate", (/** @type {ExtendableEvent} */ e) => e.waitUntil((async () => {
  const pfx = typeof NOMI !== "undefined" ? NOMI.CACHE_PREFIX : "mzlab-";
  for (const k of await caches.keys()) {
    if (k.startsWith("qqq-") || (k.startsWith(pfx) && !k.startsWith(APPFX) && k !== BIG && k !== OPZ)) {     // earlier app caches stay until the fill (previas)
      await caches.delete(k);
    }
  }
  await preload(!await navCache());
  await sw.clients.claim();
  if (filled) await olvidar();                                         // nav=cache: filled while waiting, the earlier caches go now
})()));
/** An app file: from the cache of this version; a miss goes to the network and is stored once it matches the manifest. The page gets the
 * checked body at once and the store runs after, kept alive by `later` (a cold load is ~70 misses before the first paint: awaiting each put first
 * queued the page behind the cache writes). `id`: the page or worker that asks. */
const app = async (/** @type {Request} */ req, /** @type {(p: Promise<unknown>) => void} */ later, id = "") => {
  /** @type {Cache} */
  let cache;
  // the browser refuses its cache storage (a full or busy disk): the file comes from the network, the page does not lose it
  try { cache = await abrirApp(); } catch (err) { console.warn("[mzLab] sw: no cache storage for", rel(new URL(req.url)), String(err)); return isolata(await fetch(req)); }
  const p = rel(new URL(req.url));
  const freshReq = (req.cache === "no-cache" || req.cache === "reload") && (p.startsWith("static/wasm-feat/") || p.startsWith("static/wasm-lettori/"));
  const v = freshReq ? "" : await versionOf(id), own = v && await ofVersion(v, req, id, later);
  if (own) return isolata(own);
  // a restarted worker of an older version must not serve its old files to a newer page before it knows (one request, shared); on a hung network
  // the cache answers after NAV_MS, as for a page, and the manifest still sets `stale` for the requests after it
  // (not in nav=cache with a complete cache: the page and its files are then of this version by construction)
  if (freshReq) { manP = null; await Promise.race([manifestoSw(), new Promise(r => setTimeout(r, NAV_MS))]); }
  else if (!visto && !firstVisit && !await fijoDe()) await Promise.race([manifestoSw(), new Promise(r => setTimeout(r, NAV_MS))]);
  if (!stale && !freshReq) { const hit = await buscar(cache, req); if (hit) return isolata(hit); }
  else if (stale) {
    // a deploy changes few files: the cached copy still answers when its bytes are the ones of the newer version (no mixed JS/wasm pair)
    const want = nuevo[p], hit = want ? await buscar(cache, req) : undefined;
    if (hit && hit.status === 200 && await shaDe(hit) === String(want)) return isolata(hit);
  }
  try {
    if (!(p in EARLY)) await small;
    const text = stale || freshReq ? undefined : texts.get(p);
    if (text !== undefined && PACKS) return isolata(PACKS.texto(p, text));
    const want = await expected(new URL(req.url));
    const prev = stale || freshReq ? null : await heredado(req, want);
    if (prev) { later(guardar(cache, req, prev)); return isolata(prev); }
    const get = () => twice(req, want, freshReq);
    const { res, ok } = await (freshReq ? get() : unaVez(req, want, get));      // a request for the file of a newer deploy never takes a download already on its way
    if (ok && !stale) later(guardar(cache, req, res));
    return isolata(res);
  } catch (err) {
    const hit = await buscar(cache, req);
    if (hit) return isolata(hit);
    throw err;
  }
};
/** A page load: the network first (a new deploy shows at once), the cached copy when it is slow or offline. The page comes from the navigation
 * preload, asked by the browser with the manifest instead of after it, and is checked against the manifest as `traer` checks (else `traer`).
 * nav=cache: from this version's complete cache at once, the manifest checked in the background (a newer version is installed, filled and announced;
 * the next page load is that version: this worker hands over and the page comes from the network). */
const navegar = async (/** @type {Request} */ req, /** @type {FetchEvent} */ e) => {
  await comprobar();
  const cache = await abrirApp(), u = new URL(req.url), q = u.searchParams.get("nav");
  if (q === "cache" || q === "network") await impostaNav(q === "cache");
  const pre = Promise.resolve(e.preloadResponse).catch(() => undefined);
  if (await navCache()) {
    const next = sw.registration.waiting, hit = !next && await cache.match(MARK) && await buscar(cache, req);
    if (hit) {
      fijo = true;
      manP = null;
      await bind(e.resultingClientId, APPV);
      e.waitUntil(Promise.all([pre, manifestoSw()]));                  // the preload, if the switch was just set, is not left dangling
      return isolata(hit);
    }
    if (next) next.postMessage({ op: "sw-attiva" });
  }
  fijo = false;
  if (!firstVisit) manP = null;        // the manifest too is asked again: it tells whether the site changed since this worker started
  const net = (async () => {
    let v = "";
    const { res, ok } = await primero(async () => {
      const [want, first] = await Promise.all([expected(u), pre]);
      const check = want || (stale ? nuevo[rel(u)] : undefined);       // a stale worker checks the page against the newer version (never stored)
      if (first && check && first.status === 200 && await shaDe(first) === String(check)) { v = want ? APPV : newApp; return { res: first, ok: !!want }; }
      const got = await traer(req, check, true);
      if (got.ok) v = want ? APPV : newApp;
      return { res: got.res, ok: got.ok && !!want };
    });
    if (ok && !stale) await guardar(cache, req, res);
    return { res, v };
  })();
  /** The answer, and the version its page has from now on. */
  const page = async (/** @type {{ res: Response, v: string }} */ o) => { await bind(e.resultingClientId, o.v); return isolata(o.res); };      // kept before the answer: the first files may be asked to the next worker
  const hit = await buscar(cache, req);
  if (!hit) return page(await net);
  net.catch(() => {});
  try {
    const got = await Promise.race([net, new Promise(r => setTimeout(r, NAV_MS, null))]);
    if (got) return page(got);
  } catch (_) { /* offline */ }
  return page({ res: hit, v: APPV });
};
/** A big file (Ketcher, mzFinder's Python): the cache wins, the network fills it. */
const grande = async (/** @type {Request} */ req) => {
  const cache = await caches.open(BIG);
  let hit = await cache.match(req);
  if (!hit && PACKS) hit = await PACKS.delDraw(cache, req);
  if (hit) return isolata(hit);
  try {
    const res = await fetch(req);
    if (res.status === 200) await guardar(cache, req, res);
    return isolata(res);
  } catch (err) {
    const old = await cache.match(req, { ignoreSearch: true });
    if (old) return isolata(old);
    throw err;
  }
};
let nudge = 0, tidied = 0;
/** Looks again for earlier caches whose last page was closed (after a wait: a page being replaced is still a client while the next one loads). */
const tidy = async () => {
  if (Date.now() - tidied < FILL_RETRY_MS || !(await previas()).length) return;
  tidied = Date.now(); await new Promise(r => setTimeout(r, FILL_AFTER_MS)).then(olvidar);
};
/** A newer worker waits although it asked to skip waiting: it asked while this one held an event open. It is told to ask again once the page is quiet, not in the middle of a load (with a debugger attached Chromium stops the older worker even with requests open, and the newer one then waited 30 s). Not in nav=cache, where the newer one waits on purpose. */
const empujar = () => { if (nudge || !sw.registration.waiting) return; nudge = setTimeout(() => { nudge = 0; if (pageNet || Date.now() - lastAsk < QUIET_MS) empujar(); else navCache().then(on => { if (!on) sw.registration.waiting?.postMessage({ op: "sw-attiva" }); }); }, 250); };
sw.addEventListener("fetch", (/** @type {FetchEvent} */ e) => {
  empujar();
  lastAsk = Date.now();
  const req = e.request, url = new URL(req.url);
  if (req.method !== "GET" || url.origin !== location.origin || req.headers.has("range")) return;
  if (req.cache === "only-if-cached" && req.mode !== "same-origin") return;
  if (url.pathname.includes("/static/librerie/")) return;           // the spectral-library packages go to the folder of the user, not to a second copy in the cache
  if (url.pathname.includes("/api/")) return;                       // answers of the engine and files of the user are never cached
  const big = /\/static\/vendor\//.test(url.pathname);
  if (!big && !filled && !stale) e.waitUntil(arrancar());           // keeps the worker alive while it fills; a stale one holds no event open (the newer worker activates only when the older has none)
  if (filled && !stale) e.waitUntil(tidy());
  const from = e.clientId, frame = req.destination === "iframe", next = e.resultingClientId;
  const file = () => app(req, p => e.waitUntil(p), from);
  if (next && (req.mode !== "navigate" || frame)) e.waitUntil(versionOf(from).then(v => bind(next, v)));      // a worker, or a page inside the page: of the same version
  e.respondWith(big ? grande(req) : req.mode !== "navigate" ? file() : frame ? versionOf(from).then(v => v ? file() : navegar(req, e)) : navegar(req, e));
});
