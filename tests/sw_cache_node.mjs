// Loads mzlab/web/sw.js with a mocked service-worker scope: app files are cache-first by site version (hit, miss -> network -> checked against
// the manifest -> put; stored with the isolation headers, a hit answered as the cache gave it), navigations are network-first, a worker of an older version answers from its cache only the files the newer one did not change, the background fill (retried after a failed file), unchanged files carried over from the previous version, old caches go;
// navigation preload checked like any network answer; ?nav=cache: a page from the complete cache, the newer version filled while it waits, announced, taken at the next load.
import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

// Node cancels the body of a Response when that Response is collected, even if another one now owns the stream (`new Response(res.body)`, as in sw.js):
// "Body has already been read" at random. A browser never shows a collection, so every Response made here is kept alive.
const alive = [], { clone } = Response.prototype;
Response.prototype.clone = function () { const c = clone.call(this); alive.push(c); return c; };
globalThis.Response = class extends Response { constructor(...a) { super(...a); alive.push(this); } };

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const src = fs.readFileSync(path.join(root, "mzlab/web/sw.js"), "utf8").replace("__APP__", "abc").replace("__BIG__", "v-1");
const sha = s => crypto.createHash("sha256").update(s).digest("hex");
const O = "https://x.test/";
const FILES = { "index.html": "<html>", "static/app.js": "app()", "static/lazy.js": "lazy()", "static/big.wasm": "wasm", "static/esempi/a.mzML": "mz" };
const manifest = (over = {}) => JSON.stringify({ app: "abc", files: Object.fromEntries(Object.entries(FILES).map(([k, v]) => [k, sha(v)])), nofill: ["static/esempi/a.mzML"], ...over });

/** Runs sw.js; `net` maps a path to its body (undefined: 404, "throw": offline). */
function mondo(net = { ...FILES }, man = manifest(), isolates = true, app = "abc", early = null) {
  const listeners = {}, timers = [], stores = new Map(), st = { fetches: [], updates: 0, waits: 0, offline: false, net, skew: 0, preload: [], posted: [], skip: 0 };
  const key = (r, o) => { const u = new URL(typeof r === "string" ? r : r.url); if (o?.ignoreSearch) u.search = ""; return u.href; };
  const open = async name => {
    if (!stores.has(name)) stores.set(name, new Map());
    const m = stores.get(name);
    return {
      async match(r, o) { for (const [k, v] of m) if (key(k, o) === key(r, o)) { const c = v.clone(); c.dalCache = true; return c; } },   // the tag tells a cache answer from a wrapped copy
      async put(r, res) { m.set(key(r), res.clone()); },
      async keys() { return [...m.keys()].map(url => ({ url })); },
      async delete(r) { return m.delete(key(r)); },
    };
  };
  const navigationPreload = { enable: async () => { st.preload.push("on"); }, disable: async () => { st.preload.push("off"); } };
  const sw = { addEventListener: (n, f) => { listeners[n] = f; }, skipWaiting() { st.skip++; }, clients: { claim() { st.claims = (st.claims || 0) + 1; }, matchAll: async o => st.open ? st.open.filter(c => o?.type === "all" || c.type === "window") : [{ postMessage: m => st.posted.push(m) }], get: () => new Promise(() => {}) },      // Firefox: no answer until that client is ready, and a worker that loads its scripts is not
    registration: { update: async () => { st.updates++; }, navigationPreload, active: null, installing: null, waiting: null } };
  const ctx = {
    self: sw, location: { origin: "https://x.test", href: O + "sw.js" }, Date: class extends Date { static now() { return Date.now() + st.skew; } }, URL, Headers, Response, Request, AbortController, crypto: crypto.webcrypto, console: { info() {}, warn() {} }, importScripts() {}, NOMI: { CACHE_APP: "mzlab-app-", CACHE_BIG: "mzlab-big-", CACHE_PREFIX: "mzlab-", ISOLATES: isolates },
    setTimeout: (f, ms) => { f.ms = ms; timers.push(f); return timers.length; },
    caches: { open, keys: async () => [...stores.keys()], has: async n => stores.has(n), delete: async n => stores.delete(n), match: async (r, o) => { for (const n of o?.cacheName ? [o.cacheName].filter(x => stores.has(x)) : stores.keys()) { const hit = await (await open(n)).match(r, o); if (hit) return hit; } } },
    fetch: async (r, init) => {
      const u = new URL(typeof r === "string" ? r : r.url);
      st.fetches.push(u.pathname.slice(1));
      if (st.offline) throw new TypeError("offline");
      if (u.pathname === "/static/sw-manifest.json") return st.hang ? new Promise(() => {}) : new Response(man, { status: 200 });
      const body = st.net[u.pathname.slice(1) || "index.html"];
      return body === undefined ? new Response("", { status: 404 }) : new Response(body, { status: 200 });
    },
  };
  if (early) ctx.self.SWPACKS = () => ({ llenarPacks: async () => {}, delDraw: async () => undefined, texto: (p, t) => new Response(t, { headers: { "X-From": "pack" } }) });
  vm.runInNewContext(src.replace('APPV = "abc"', `APPV = "${app}"`).replace("const EARLY = {}", `const EARLY = ${JSON.stringify(early || {})}`), ctx);
  const get = async (p, extra = {}, preloadResponse = undefined, ids = {}) => {
    let out; const later = [];
    const e = { request: { method: "GET", url: O + p, headers: new Headers(), cache: "default", mode: "same-origin", ...extra }, preloadResponse, clientId: "", resultingClientId: "", ...ids, respondWith: x => { out = x; }, waitUntil(x) { later.push(x); st.waits++; } };
    listeners.fetch(e);
    if (!out) return null;
    const res = await out;
    // the store of a miss runs after the answer (waitUntil): settled here so the next request sees it (the fill waits for a timer the mock never fires)
    await Promise.all(later.map(x => Promise.race([x, new Promise(r => setTimeout(r, 20))])));
    if (globalThis.gc) { gc(); await new Promise(r => setTimeout(r, 0)); }      // the pytest run passes --expose-gc: a body lost to the collector shows every time
    assert.equal(res.headers.get("Cross-Origin-Embedder-Policy"), isolates ? "require-corp" : null);
    assert.equal(res.headers.get("Cache-Control"), "no-cache", "the browser must ask the worker every time");
    return res;
  };
  const netCount = p => st.fetches.filter(f => f === p).length;
  const ev = () => { const later = []; return { later, waitUntil: x => { later.push(x); } }; };
  return { get, st, stores, listeners, timers, netCount, ctx, sw, ev };
}

{ // miss -> network -> checked -> stored; then a hit with no network at all
  const w = mondo();
  assert.equal(await (await w.get("static/app.js")).text(), "app()");
  const n = w.st.fetches.length;
  assert.equal(await (await w.get("static/app.js")).text(), "app()");
  assert.equal(w.st.fetches.length, n, "second request: cache hit, no network " + w.st.fetches);
  assert.equal(await (await w.get("static/app.js?v=3")).text(), "app()", "a query string is the same file of the same version");
  assert.equal(w.st.fetches.length, n);
}
{ // a miss is answered without waiting for its store (a cold load is dozens of misses before the first paint)
  const w = mondo();
  const cache = await w.ctx.caches.open("mzlab-app-abc");
  let release; const held = new Promise(r => { release = r; });
  const put = cache.put; cache.put = async (r, res) => { await held; return put(r, res); };
  w.ctx.caches.open = async () => cache;
  const res = await Promise.race([w.get("static/app.js"), new Promise(r => setTimeout(r, 200, null))]);
  assert.ok(res, "answered while the store is still pending");
  assert.equal(await res.text(), "app()");
  release();
}
{ // two workers that ask for the same module at once take one download; when it fails, the other asks for itself
  const w = mondo();
  await w.get("static/lazy.js");                       // the manifest is read
  const two = await Promise.all([w.get("static/big.wasm"), w.get("static/big.wasm")]);
  assert.deepEqual(await Promise.all(two.map(r => r.text())), ["wasm", "wasm"]);
  assert.equal(w.netCount("static/big.wasm"), 1, "one download for both");
  assert.equal(await (await w.get("static/big.wasm")).text(), "wasm");
  assert.equal(w.netCount("static/big.wasm"), 1, "stored once, then a hit");
  const x = mondo(); await x.get("static/lazy.js");
  const net = x.ctx.fetch; let drop = 2; x.ctx.fetch = async (r, i) => { if (drop-- > 0) throw new TypeError("connection reset"); return net(r, i); };
  const out = await Promise.allSettled([x.get("static/big.wasm"), x.get("static/big.wasm")]);
  assert.deepEqual(out.map(o => o.status), ["rejected", "fulfilled"]);
  assert.equal(await out[1].value.text(), "wasm");
}
{ // cache-first: a cached file is never revalidated
  const w = mondo();
  await w.get("static/app.js"); w.st.net["static/app.js"] = "changed()";
  assert.equal(await (await w.get("static/app.js")).text(), "app()");
  assert.equal(w.netCount("static/app.js"), 1);
}
{ // a reset deleted the caches, and the page it reloads finds this same worker: a deleted cache that is still open answers in a browser, so the worker must drop it, and fill the new one
  const w = mondo();
  await w.get("static/app.js");
  const fill = async () => {      // until the cache is whole: a fixed wait was missed on a loaded macOS runner
    for (let i = 0; i < 200 && !w.stores.get("mzlab-app-abc")?.has(O + ".fill-done"); i++) { for (const f of w.timers.splice(0).filter(f => f.ms <= 2500)) f(); await new Promise(r => setTimeout(r, 10)); }
  };
  await fill();
  assert.ok(w.stores.get("mzlab-app-abc").has(O + ".fill-done"), "filled");
  await (await w.ctx.caches.open("mzlab-app-abc")).put(O + "static/app.js", new Response("broken()"));
  assert.equal(await (await w.get("static/app.js")).text(), "broken()", "the stored copy answers");
  await w.ctx.caches.delete("mzlab-app-abc");
  await w.get("", { mode: "navigate" });
  assert.equal(await (await w.get("static/app.js")).text(), "app()", "not from the deleted cache");
  await fill();
  assert.ok(w.stores.get("mzlab-app-abc")?.has(O + ".fill-done"), "filled again");
}
{ // a body that is not the one of the manifest is served but never stored
  const w = mondo({ ...FILES, "static/app.js": "other()" });
  assert.equal(await (await w.get("static/app.js")).text(), "other()");
  w.st.net["static/app.js"] = "app()";
  await w.get("static/app.js");
  assert.equal(w.netCount("static/app.js"), 3, "first try (HTTP cache) + revalidation, then a new miss");
}
{ // one dropped connection: the file is asked for again, the page does not lose it (net::ERR_FAILED); a second failure is the page's to see
  const w = mondo();
  await w.get("static/lazy.js");                       // the manifest is read: the next request is the file alone
  const net = w.ctx.fetch; let drop = 1; w.ctx.fetch = async (r, i) => { if (drop-- > 0) throw new TypeError("connection reset"); return net(r, i); };
  assert.equal(await (await w.get("static/app.js")).text(), "app()", "asked again");
  drop = 2;
  await assert.rejects(w.get("static/big.wasm"), /connection reset/);
  drop = 1;
  const left = { signal: { aborted: true } };
  await assert.rejects(w.get("static/big.wasm", left), /connection reset/, "a page that left is not served again");
}
{ // the browser refuses its cache storage, whole or for one lookup: the network answers
  const w = mondo();
  const open = w.ctx.caches.open;
  w.ctx.caches.open = async () => { throw new Error("UnknownError"); };
  assert.equal(await (await w.get("static/app.js")).text(), "app()", "no cache storage");
  w.ctx.caches.open = async n => ({ ...await open(n), match: async () => { throw new Error("UnknownError"); } });
  assert.equal(await (await w.get("static/lazy.js")).text(), "lazy()", "a failed lookup is a miss");
}
{ // not part of the build: network, no store
  const w = mondo({ ...FILES, "static/extra.js": "x" });
  await w.get("static/extra.js"); await w.get("static/extra.js");
  assert.equal(w.netCount("static/extra.js"), 2);
}
{ // the engine's answers, libraries and non-GET are not touched
  const w = mondo();
  assert.equal(await w.get("api/files"), null);
  assert.equal(await w.get("static/librerie/x.json"), null);
  assert.equal(await w.get("static/app.js", { method: "POST" }), null);
  assert.equal(w.st.fetches.length, 0);
}
{ // navigation: network first, so a deploy shows at once; offline: the cached page
  const w = mondo();
  assert.equal(await (await w.get("", { mode: "navigate" })).text(), "<html>");
  assert.equal(w.netCount(""), 1);
  await w.get("", { mode: "navigate" });
  assert.equal(w.netCount(""), 2, "every navigation asks the network");
  await w.get("static/app.js"); w.st.offline = true;
  assert.equal(await (await w.get("", { mode: "navigate" })).text(), "<html>", "offline: from the cache");
  assert.equal(await (await w.get("static/app.js")).text(), "app()", "offline: app file from the cache");
}
{ // the site on the network is another version: the worker asks for an update; a cached file answers only when its bytes are the newer version's
  const NEW = { ...FILES, "static/lazy.js": "lazy() v2" };
  const w = mondo({ ...NEW }, manifest({ app: "zzz", files: Object.fromEntries(Object.entries(NEW).map(([k, v]) => [k, sha(v)])) }));
  const mine = await w.ctx.caches.open("mzlab-app-abc");
  for (const p of ["static/app.js", "static/lazy.js"]) await mine.put(new Request(O + p), new Response(FILES[p], { status: 200 }));
  await w.get("static/extra.js");
  assert.equal(w.st.updates, 1);
  assert.equal(await (await w.get("static/app.js")).text(), "app()");
  assert.equal(w.netCount("static/app.js"), 0, "unchanged in the newer version: from the cache " + w.st.fetches);
  assert.equal(await (await w.get("static/lazy.js")).text(), "lazy() v2", "changed: the newer bytes, never the cached older ones");
  await w.get("static/lazy.js"); await w.get("static/big.wasm"); await w.get("static/big.wasm");
  assert.equal(w.netCount("static/lazy.js"), 2, "stale: nothing stored");
  assert.equal(w.netCount("static/big.wasm"), 2, "stale: a miss is not stored");
}
{ // a worker of an older version that the browser stopped and started again: its first request asks the manifest before the cache answers
  const NEW = { ...FILES, "static/lazy.js": "lazy() v2" };
  const w = mondo({ ...NEW }, manifest({ app: "zzz", files: Object.fromEntries(Object.entries(NEW).map(([k, v]) => [k, sha(v)])) }));
  await (await w.ctx.caches.open("mzlab-app-abc")).put(new Request(O + "static/lazy.js"), new Response("lazy()", { status: 200 }));
  assert.equal(await (await w.get("static/lazy.js")).text(), "lazy() v2", "never the older bytes to a page of the newer version");
  const n = w.st.waits;
  await w.get("static/app.js");
  assert.equal(w.st.waits, n, "stale: no event kept open (the newer worker activates only when the older one has none)");
}
{ // a hung network (not offline): a restarted worker waits for the manifest at most as long as a page (3 s), then its cache answers
  const w = mondo();
  await (await w.ctx.caches.open("mzlab-app-abc")).put(new Request(O + "static/lazy.js"), new Response("lazy()", { status: 200 }));
  w.st.hang = true;
  const p = w.get("static/lazy.js");
  await new Promise(r => setTimeout(r, 20));
  const t = w.timers.find(f => f.ms === 3000);
  assert.ok(t, "the wait for the manifest has a timeout");
  t();
  assert.equal(await (await p).text(), "lazy()", "the cache answers once the timeout passes");
  assert.equal(w.netCount("static/lazy.js"), 0);
}
{ // old caches go, the current ones stay; an earlier app cache stays until this version's fill is done
  const w = mondo();
  for (const n of ["mzlab-app-old", "mzlab-app-abc", "mzlab-big-v-1", "mzlab-big-v-0", "qqq-app-x", "other"]) await w.ctx.caches.open(n);
  await new Promise(r => { w.listeners.activate({ waitUntil: p => p.then(r) }); });
  assert.deepEqual((await w.ctx.caches.keys()).sort(), ["mzlab-app-abc", "mzlab-app-old", "mzlab-big-v-1", "other"]);
}
{ // after a deploy: a file with the same bytes comes from the earlier version's cache, a changed one from the network
  const w = mondo();
  const old = await w.ctx.caches.open("mzlab-app-old");
  await old.put(new Request(O + "static/app.js"), new Response("app()", { status: 200 }));
  await old.put(new Request(O + "static/lazy.js"), new Response("lazy() of v0", { status: 200 }));
  assert.equal(await (await w.get("static/app.js")).text(), "app()");
  assert.equal(w.netCount("static/app.js"), 0, "unchanged file: not downloaded again " + w.st.fetches);
  assert.ok(await (await w.ctx.caches.open("mzlab-app-abc")).match(O + "static/app.js"), "copied into this version's cache");
  assert.equal(await (await w.get("static/lazy.js")).text(), "lazy()", "changed file: the bytes of this version");
  assert.equal(w.netCount("static/lazy.js"), 1);
}
{ // another worker can finish its fill and drop a cache after we remembered its name
  const w = mondo();
  const old = await w.ctx.caches.open("mzlab-app-old");
  await old.put(new Request(O + "static/app.js"), new Response("app()"));
  assert.equal(await (await w.get("static/app.js?v=3")).text(), "app()");
  assert.equal(w.netCount("static/app.js"), 0);
  await w.ctx.caches.delete("mzlab-app-old");
  assert.equal(await (await w.get("static/lazy.js")).text(), "lazy()");
  assert.ok(!w.stores.has("mzlab-app-old"), "a delayed lookup must not recreate a deleted cache");
}
{ // the fill copies the unchanged files, downloads the others, then the earlier cache goes
  const w = mondo();
  const old = await w.ctx.caches.open("mzlab-app-old");
  for (const p of ["index.html", "static/app.js", "static/big.wasm"]) await old.put(new Request(O + p), new Response(FILES[p], { status: 200 }));
  w.listeners.install(w.ev()); w.timers[0]();
  const cache = await w.ctx.caches.open("mzlab-app-abc");
  for (let i = 0; i < 200 && !await cache.match(O + ".fill-done"); i++) await new Promise(r => setTimeout(r, 10));
  for (let i = 0; i < 200 && (await w.ctx.caches.keys()).includes("mzlab-app-old"); i++) await new Promise(r => setTimeout(r, 10));
  for (const p of ["index.html", "static/app.js", "static/big.wasm"]) assert.equal(w.netCount(p), 0, p + " copied, not downloaded");
  assert.equal(w.netCount("static/lazy.js"), 1);
  assert.ok(await cache.match(O + "static/big.wasm"));
  assert.deepEqual((await w.ctx.caches.keys()).filter(n => n.startsWith("mzlab-app-")), ["mzlab-app-abc"], "earlier cache deleted once full");
}
{ // a worker of an older version (the manifest on the network is newer) never deletes the other app caches
  const w = mondo(undefined, manifest({ app: "newer" }));
  const mine = await w.ctx.caches.open("mzlab-app-abc");
  await mine.put(new Request(O + ".fill-done"), new Response("ok"));
  await w.ctx.caches.open("mzlab-app-newer");
  w.listeners.install(w.ev()); w.timers[0]();
  await new Promise(r => setTimeout(r, 50));
  assert.ok((await w.ctx.caches.keys()).includes("mzlab-app-newer"), "the newer version's cache stays");
}
{ // install does not wait; the background fill stores every file of the manifest except the big ones, then leaves its mark
  const w = mondo();
  w.listeners.install(w.ev());
  assert.equal(w.st.fetches.length, 0, "nothing fetched at install time");
  w.timers[0]();
  const cache = await w.ctx.caches.open("mzlab-app-abc");
  for (let i = 0; i < 200 && !await cache.match(O + ".fill-done"); i++) await new Promise(r => setTimeout(r, 10));
  for (const p of ["index.html", "static/app.js", "static/lazy.js", "static/big.wasm"]) assert.ok(await cache.match(O + p), p);
  assert.ok(await cache.match(O), "the page as its folder");
  assert.equal(await cache.match(O + "static/esempi/a.mzML"), undefined, "nofill");
  assert.ok(await cache.match(O + ".fill-done"));
  const n = w.st.fetches.length;
  w.timers[0](); await new Promise(r => setTimeout(r, 50));
  assert.equal(w.st.fetches.length, n, "marked: no second fill");
}
{ // a fill with a failed file leaves no mark and is started again by a later request, after a pause, fetching only what is still missing
  const w = mondo({ ...FILES, "static/lazy.js": undefined });
  w.listeners.install(w.ev()); w.timers[0]();
  const cache = await w.ctx.caches.open("mzlab-app-abc");
  for (let i = 0; i < 200 && !await cache.match(O + "static/big.wasm"); i++) await new Promise(r => setTimeout(r, 10));
  await new Promise(r => setTimeout(r, 50));
  assert.equal(await cache.match(O + ".fill-done"), undefined, "incomplete: no mark");
  w.st.net["static/lazy.js"] = FILES["static/lazy.js"];
  const t = w.timers.length;
  await w.get("static/app.js");
  assert.equal(w.timers.length, t, "no retry before the pause");
  w.st.skew = 31000;
  const n = w.netCount("static/big.wasm");
  await w.get("static/app.js");
  assert.equal(w.timers.length, t + 1, "a request after the pause starts the fill again");
  w.timers[t]();
  for (let i = 0; i < 200 && !await cache.match(O + ".fill-done"); i++) await new Promise(r => setTimeout(r, 10));
  assert.ok(await cache.match(O + "static/lazy.js"), "the missing file is stored");
  assert.ok(await cache.match(O + ".fill-done"));
  assert.equal(w.netCount("static/big.wasm"), n, "files already stored are not fetched again");
}
{ // the copy is stored with the isolation headers and a hit is the cache's own answer, not a new Response; a copy of an older worker is still wrapped
  const w = mondo();
  const ISO = { "Cross-Origin-Embedder-Policy": "require-corp", "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Resource-Policy": "same-origin", "Cache-Control": "no-cache" };
  const headed = r => Object.entries(ISO).every(([k, v]) => r.headers.get(k) === v);
  const miss = await w.get("static/app.js");
  assert.ok(headed(miss) && !miss.dalCache, "a miss: the network body, wrapped");
  const stored = await (await w.ctx.caches.open("mzlab-app-abc")).match(O + "static/app.js");
  assert.ok(headed(stored), "stored with the four headers");
  const hit = await w.get("static/app.js");
  assert.ok(hit.dalCache, "a hit is the cache's answer as it is");
  assert.ok(headed(hit));
  assert.equal(await hit.text(), "app()");
  await (await w.ctx.caches.open("mzlab-app-abc")).put(new Request(O + "static/lazy.js"), new Response("lazy()", { status: 200, headers: { "Cache-Control": "max-age=600" } }));
  const old = await w.get("static/lazy.js");
  assert.ok(!old.dalCache && headed(old), "a copy without the headers (older worker) is wrapped");
  assert.equal(await old.text(), "lazy()");
  assert.equal(w.netCount("static/lazy.js"), 0);
}
{ // WebKit (NOMI.ISOLATES false): no COEP, also on a copy an older worker stored with them; a hit is still the cache's own answer
  const w = mondo(undefined, undefined, false);
  await w.get("static/app.js");
  assert.ok((await w.get("static/app.js")).dalCache);
  const old = { "Cross-Origin-Embedder-Policy": "require-corp", "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Resource-Policy": "same-origin", "Cache-Control": "no-cache" };
  await (await w.ctx.caches.open("mzlab-app-abc")).put(new Request(O + "static/lazy.js"), new Response("lazy()", { status: 200, headers: old }));
  assert.equal((await w.get("static/lazy.js")).headers.get("Cross-Origin-Embedder-Policy"), null);
  const names = { Chrome: ["(X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0 Safari/537.36", true], Firefox: ["(X11; rv:146.0) Gecko/20100101 Firefox/146.0", true],
    Safari: ["(Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15", false], ChromeOnIpad: ["(iPad; CPU OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/143.0 Safari/604.1", false] };
  const nomi = fs.readFileSync(path.join(root, "mzlab/web/nomi.js"), "utf8");
  for (const [n, [ua, want]] of Object.entries(names)) { const self = {}; vm.runInNewContext(nomi, { self, navigator: { userAgent: "Mozilla/5.0 " + ua } }); assert.equal(self.NOMI.ISOLATES, want, n); }
}
{ // a stale worker with headed copies still answers only the ones whose bytes are the newer version's
  const NEW = { ...FILES, "static/lazy.js": "lazy() v2" };
  const w = mondo({ ...NEW }, manifest({ app: "zzz", files: Object.fromEntries(Object.entries(NEW).map(([k, v]) => [k, sha(v)])) }));
  const mine = await w.ctx.caches.open("mzlab-app-abc");
  const h = { "Cross-Origin-Embedder-Policy": "require-corp", "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Resource-Policy": "same-origin", "Cache-Control": "no-cache" };
  for (const p of ["static/app.js", "static/lazy.js"]) await mine.put(new Request(O + p), new Response(FILES[p], { status: 200, headers: h }));
  const same = await w.get("static/app.js");
  assert.equal(await same.text(), "app()");
  assert.ok(same.dalCache, "unchanged in the newer version: the cached copy as it is");
  assert.equal(await (await w.get("static/lazy.js")).text(), "lazy() v2", "changed: never the cached older bytes");
}
{ // a copy carried over from an older worker's cache (no headers) is stored in this version's cache with them; vendor files likewise
  const w = mondo({ ...FILES, "static/vendor/k.js": "ketcher()" });
  await (await w.ctx.caches.open("mzlab-app-old")).put(new Request(O + "static/app.js"), new Response("app()", { status: 200 }));
  assert.equal(await (await w.get("static/app.js")).text(), "app()");
  assert.equal((await (await w.ctx.caches.open("mzlab-app-abc")).match(O + "static/app.js")).headers.get("Cache-Control"), "no-cache");
  assert.ok((await w.get("static/app.js")).dalCache);
  assert.ok(!(await w.get("static/vendor/k.js")).dalCache);
  const v = await w.get("static/vendor/k.js");
  assert.ok(v.dalCache, "vendor: a hit as the cache gave it");
  assert.equal(await v.text(), "ketcher()");
  assert.equal(w.netCount("static/vendor/k.js"), 1);
}
{ // navigation preload: the page comes from the preload when its bytes are the manifest's (one request), else from `traer`; enabled at activate
  const w = mondo();
  await new Promise(r => { w.listeners.activate({ waitUntil: p => p.then(r) }); });
  assert.deepEqual(w.st.preload, ["on"], "network first: preload enabled");
  const res = await w.get("", { mode: "navigate" }, Promise.resolve(new Response("<html>", { status: 200 })));
  assert.equal(await res.text(), "<html>");
  assert.equal(w.netCount(""), 0, "the preload answer is used, no second request " + w.st.fetches);
  assert.ok(await (await w.ctx.caches.open("mzlab-app-abc")).match(O), "a checked preload answer is stored");
  const old = await w.get("", { mode: "navigate" }, Promise.resolve(new Response("<html> of an older build", { status: 200 })));
  assert.equal(await old.text(), "<html>", "a preload with other bytes (HTTP cache of an older build): fetched again");
  assert.equal(w.netCount(""), 1);
  assert.equal(await (await w.get("", { mode: "navigate" }, Promise.reject(new TypeError("offline")))).text(), "<html>", "a failed preload: traer");
}
{ // preload to a stale worker: checked against the newer version, served, never stored
  const NEW = { ...FILES, "index.html": "<html> v2" };
  const w = mondo({ ...NEW }, manifest({ app: "zzz", files: Object.fromEntries(Object.entries(NEW).map(([k, v]) => [k, sha(v)])) }));
  assert.equal(await (await w.get("", { mode: "navigate" }, Promise.resolve(new Response("<html> v2", { status: 200 })))).text(), "<html> v2");
  assert.equal(w.netCount(""), 0);
  assert.equal(await (await w.ctx.caches.open("mzlab-app-abc")).match(O), undefined, "stale: not stored");
}
/** A worker of `mondo` whose cache of this version is complete (the background fill is done), copies stored with the four headers as `guardar` does. */
const pieno = async (w, files = FILES) => {
  const c = await w.ctx.caches.open("mzlab-app-abc"), headers = { "Cross-Origin-Embedder-Policy": "require-corp", "Cross-Origin-Opener-Policy": "same-origin", "Cross-Origin-Resource-Policy": "same-origin", "Cache-Control": "no-cache" };
  for (const [p, b] of Object.entries(files)) await c.put(new Request(O + p), new Response(b, { status: 200, headers }));
  await c.put(new Request(O), new Response(files["index.html"], { status: 200, headers }));
  await c.put(new Request(O + ".fill-done"), new Response("ok"));
};
const NAVON = async w => (await w.ctx.caches.open("mzlab-opz")).put(new Request(O + ".nav-cache"), new Response("1"));
{ // ?nav=cache: remembered, preload off; the page from the complete cache with no network wait, the manifest checked in the background; ?nav=network undoes it
  const w = mondo();
  await pieno(w);
  w.st.hang = true;                                    // a hung manifest: the cached page must not wait for it
  const res = await Promise.race([w.get("?nav=cache", { mode: "navigate" }), new Promise(r => setTimeout(r, 3000, null))]);   // the hung manifest never answers, so the limit costs nothing when green; 200 ms was missed on a loaded Windows runner
  assert.ok(res, "answered without the network");
  assert.ok(res.dalCache, "the cache's own answer (the four headers: checked by get)");
  assert.equal(await res.text(), "<html>");
  assert.equal(w.netCount(""), 0, "no page request");
  assert.equal(w.netCount("static/sw-manifest.json"), 1, "the manifest is asked in the background");
  assert.equal(w.timers.filter(f => f.ms === 3000).length, 0, "no NAV_MS race");
  assert.deepEqual(w.st.preload, ["off"]);
  assert.ok(await (await w.ctx.caches.open("mzlab-opz")).match(O + ".nav-cache"), "the switch is remembered");
  assert.ok((await Promise.race([w.get("", { mode: "navigate" }), new Promise(r => setTimeout(r, 200, null))])).dalCache, "without the query: still cache first");
  assert.equal(w.netCount(""), 0);
  w.st.hang = false;
  await w.get("?nav=network", { mode: "navigate" });
  assert.equal(w.netCount(""), 1, "?nav=network: network first again");
  assert.ok(!(await w.ctx.caches.keys()).includes("mzlab-opz"), "the switch is forgotten");
  assert.deepEqual(w.st.preload, ["off", "on"]);
}
{ // ?nav=cache with an incomplete cache (no .fill-done): network first as by default
  const w = mondo();
  await (await w.ctx.caches.open("mzlab-app-abc")).put(new Request(O), new Response("<html>", { status: 200 }));
  await w.get("?nav=cache", { mode: "navigate" });
  assert.equal(w.netCount(""), 1, "the page from the network");
}
{ // ?nav=cache, newer version on the network: the worker does not turn stale (its pages are of its version: no mixed files), it asks for the update
  const NEW = { ...FILES, "static/lazy.js": "lazy() v2" };
  const w = mondo({ ...NEW }, manifest({ app: "zzz", files: Object.fromEntries(Object.entries(NEW).map(([k, v]) => [k, sha(v)])) }));
  await pieno(w);
  assert.equal(await (await w.get("?nav=cache", { mode: "navigate" })).text(), "<html>", "the cached page of this version");
  for (let i = 0; i < 50 && !w.st.updates; i++) await new Promise(r => setTimeout(r, 5));
  assert.equal(w.st.updates, 1, "update asked");
  const lazy = await w.get("static/lazy.js");
  assert.equal(await lazy.text(), "lazy()", "a file of the page's own version, not of the newer one");
  assert.ok(lazy.dalCache);
  assert.equal(w.netCount("static/lazy.js"), 0);
}
{ // ?nav=cache, a worker the browser restarted: no wait for the manifest before its complete cache answers
  const w = mondo();
  await pieno(w); await NAVON(w);
  w.st.hang = true;
  const res = await Promise.race([w.get("static/lazy.js"), new Promise(r => setTimeout(r, 200, null))]);
  assert.ok(res && res.dalCache, "answered from the cache at once");
  assert.equal(w.timers.filter(f => f.ms === 3000).length, 0, "no NAV_MS wait");
}
{ // ?nav=cache, the newer worker: fills its whole cache in install, does not skip waiting, keeps the older caches, announces itself; activated by the older worker at the next load
  const w = mondo();
  await NAVON(w);
  await (await w.ctx.caches.open("mzlab-app-old")).put(new Request(O + "static/app.js"), new Response("app()", { status: 200 }));
  w.sw.registration.active = {}; w.sw.registration.installing = {};
  const e = w.ev();
  w.listeners.install(e);
  for (let i = 0; i < 200 && !w.timers.length; i++) await new Promise(r => setTimeout(r, 5));
  w.timers[0]();                                        // FILL_AFTER_MS
  await Promise.all(e.later);
  const cache = await w.ctx.caches.open("mzlab-app-abc");
  for (const p of ["index.html", "static/app.js", "static/lazy.js", "static/big.wasm", ".fill-done"]) assert.ok(await cache.match(O + p), p);
  assert.equal(w.netCount("static/app.js"), 0, "unchanged files still come from the older cache");
  assert.equal(w.st.skip, 0, "waits: the older version's pages keep their files");
  assert.ok((await w.ctx.caches.keys()).includes("mzlab-app-old"), "the older cache stays while it is in use");
  assert.equal(JSON.stringify(w.st.posted), JSON.stringify([{ op: "sw-nuova" }]), "the pages are told");
  w.listeners.message({ data: { op: "sw-attiva" } });
  assert.equal(w.st.skip, 1, "skipWaiting on the older worker's word");
  w.sw.registration.installing = null;
  await new Promise(r => { w.listeners.activate({ waitUntil: p => p.then(r) }); });
  assert.ok(!(await w.ctx.caches.keys()).includes("mzlab-app-old"), "once active, the older cache goes");
  assert.deepEqual(w.st.preload, ["off"], "preload stays off in nav=cache");
}
{ // ?nav=cache, an incomplete fill fails the install (never a waiting worker with missing files)
  const w = mondo({ ...FILES, "static/lazy.js": undefined });
  await NAVON(w);
  w.sw.registration.active = {}; w.sw.registration.installing = {};
  const e = w.ev();
  w.listeners.install(e);
  for (let i = 0; i < 200 && !w.timers.length; i++) await new Promise(r => setTimeout(r, 5));
  w.timers[0]();
  await assert.rejects(Promise.all(e.later));
  assert.deepEqual(w.st.posted, []);
}
{ // ?nav=cache, the older worker with a newer one waiting: the next page load hands over and comes from the network (the newer version)
  const NEW = { ...FILES, "index.html": "<html> v2" };
  const w = mondo({ ...NEW }, manifest({ app: "zzz", files: Object.fromEntries(Object.entries(NEW).map(([k, v]) => [k, sha(v)])) }));
  await pieno(w); await NAVON(w);
  const told = []; w.sw.registration.waiting = { postMessage: m => told.push(m) };
  assert.equal(await (await w.get("", { mode: "navigate" })).text(), "<html> v2");
  assert.equal(JSON.stringify(told), JSON.stringify([{ op: "sw-attiva" }]));
  assert.equal(await (await w.get("static/app.js")).text(), "app()", "unchanged in the newer version: from the cache (stale rules)");
  assert.equal(await (await w.get("static/lazy.js")).text(), "lazy()", "unchanged too");
  assert.equal(w.st.updates >= 1, true);
}
{ // a newer worker waits: it is told to take over once the page is quiet, not while the page still asks for its files
  const w = mondo(); await pieno(w);
  const told = []; w.sw.registration.waiting = { postMessage: m => told.push(m.op) };
  const ask = async () => { const t = w.timers.filter(f => f.ms === 250); assert.equal(t.length, 1, "one question under way"); w.timers.splice(w.timers.indexOf(t[0]), 1)[0](); await new Promise(r => setTimeout(r, 20)); };
  await w.get("static/app.js"); await w.get("static/lazy.js");
  await ask();
  assert.deepEqual(told, [], "the page asked a moment ago");
  w.st.skew += 1500; await ask();
  assert.deepEqual(told, ["sw-attiva"]);
}
{ // the first install in nav=cache (no active worker) does not wait: skipWaiting and the background fill as by default
  const w = mondo();
  await NAVON(w);
  w.listeners.install(w.ev());
  assert.equal(w.st.skip, 1);
}
{ // Light mode (leggera.js): the page's switch holds the background fill, is remembered by a restarted worker, and turning it off resumes the fill at once
  const w = mondo();
  const msg = async on => { const e = { data: { op: "sw-light", on }, ...w.ev() }; w.listeners.message(e); await Promise.all(e.later); };
  await msg(true);
  assert.ok(await w.ctx.caches.match(O + ".light", { cacheName: "mzlab-opz" }), "the switch is kept");
  w.listeners.install(w.ev()); w.timers[0](); await new Promise(r => setTimeout(r, 50));
  assert.deepEqual(w.st.fetches, [], "Light mode: nothing fetched in the background");
  const again = mondo(); again.stores.set("mzlab-opz", w.stores.get("mzlab-opz"));          // the browser restarted the worker: it reads the kept switch
  again.listeners.install(again.ev()); again.timers[0](); await new Promise(r => setTimeout(r, 50));
  assert.deepEqual(again.st.fetches, [], "a restarted worker remembers Light mode");
  const t = w.timers.length;
  const off = msg(false);
  for (let i = 0; i < 100 && w.timers.length === t; i++) await new Promise(r => setTimeout(r, 5));
  w.timers[t]();
  await off;
  assert.ok(await (await w.ctx.caches.open("mzlab-app-abc")).match(O + ".fill-done"), "off: the fill runs and completes");
  assert.ok(!(await w.ctx.caches.keys()).includes("mzlab-opz"), "off: the switch is forgotten");
}
{ // stale tab after a deploy: no-cache on wasm-feat/manifest.json revalidates sw-manifest.json and fetches the new manifest while normal requests stay cache-first
  const OLD_F = { ...FILES, "static/wasm-feat/manifest.json": '{"v":1}', "static/wasm-feat/a.wasm": "old" };
  const NEW_F = { ...FILES, "static/wasm-feat/manifest.json": '{"v":2}', "static/wasm-feat/a.wasm": "new" };
  const oldMan = manifest({ app: "abc", files: Object.fromEntries(Object.entries(OLD_F).map(([k, v]) => [k, sha(v)])) });
  const newMan = manifest({ app: "zzz", files: Object.fromEntries(Object.entries(NEW_F).map(([k, v]) => [k, sha(v)])) });
  const w = mondo({ ...OLD_F }, oldMan);
  assert.equal(await (await w.get("static/wasm-feat/manifest.json")).text(), '{"v":1}');
  assert.equal(await (await w.get("static/wasm-feat/a.wasm")).text(), "old");
  // Deploy happens: server swaps sw-manifest.json, wasm-feat/manifest.json, and a.wasm
  w.st.net["static/wasm-feat/manifest.json"] = '{"v":2}';
  w.st.net["static/wasm-feat/a.wasm"] = "new";
  const baseFetch = w.ctx.fetch;
  w.ctx.fetch = async (r, init) => {
    const u = new URL(typeof r === "string" ? r : r.url);
    if (u.pathname === "/static/sw-manifest.json") { w.st.fetches.push("static/sw-manifest.json"); return new Response(newMan, { status: 200 }); }
    return baseFetch(r, init);
  };
  // Normal request while worker does not yet know of the deploy: cache-first (preserves offline behavior)
  assert.equal(await (await w.get("static/wasm-feat/manifest.json")).text(), '{"v":1}');
  // Retry with cache: "no-cache" revalidates sw-manifest.json, marks worker stale, and returns the new manifest and wasm
  assert.equal(await (await w.get("static/wasm-feat/manifest.json", { cache: "no-cache" })).text(), '{"v":2}');
  assert.equal(await (await w.get("static/wasm-feat/a.wasm", { cache: "no-cache" })).text(), "new");
  assert.ok(w.netCount("static/sw-manifest.json") >= 2, "sw-manifest.json was revalidated");
}
// A page keeps the version it was loaded with. V1 is the version of this worker ("abc"), V2 the one a deploy puts on the server ("zzz").
const V2 = { ...FILES, "static/lazy.js": "lazy() v2", "static/late.js": "late() v2" }, V1 = { ...FILES, "static/late.js": "late()" };
const manOf = (app, files, commit) => manifest({ app, commit, files: Object.fromEntries(Object.entries(files).map(([k, v]) => [k, sha(v)])) });
/** A client of the mocked scope, with the messages it got. */
const client = (id, type = "window") => { const c = { id, type, told: [], postMessage: m => c.told.push(m.op) }; return c; };
/** The server and its manifest become the ones of V2. */
const deploy = w => { for (const [k, v] of Object.entries(V2)) w.st.net[k] = v; const net = w.ctx.fetch; w.ctx.fetch = async (r, i) => new URL(typeof r === "string" ? r : r.url).pathname === "/static/sw-manifest.json" ? new Response(manOf("zzz", V2, "c2")) : net(r, i); };
/** The worker the browser starts next, on the same caches: of the same version (stopped and started again) or, sealed as V2, the one a deploy brings. */
const next = (w, v2) => { const o = mondo({ ...V2 }, manOf("zzz", V2, "c2"), true, v2 ? "zzz" : "abc"); for (const [k, v] of w.stores) o.stores.set(k, v); o.st.open = w.st.open; return o; };
const NAV = { mode: "navigate", destination: "document" };
const from = clientId => [{}, undefined, { clientId }];
/** V1 with one page open («p1») that has read lazy.js, then a deploy. */
const opened = async () => {
  const w = mondo({ ...V1 }, manOf("abc", V1, "c1"));
  w.st.open = [client("p1")];
  await w.get("", NAV, undefined, { resultingClientId: "p1" });
  assert.equal(await (await w.get("static/lazy.js", ...from("p1"))).text(), "lazy()");
  deploy(w);
  return w;
};
{ // the open page gets its own files after the deploy: from the worker that knows of it, from the same one started again, and from the newer one
  const w = await opened();
  await w.get("", NAV, undefined, { resultingClientId: "p2" });        // a second tab: the newer page, and the worker is stale from here on
  w.st.open.push(client("p2"));
  for (const [name, x] of [["stale", w], ["started again", next(w, false)], ["newer", next(w, true)]]) {
    assert.equal(await (await x.get("static/lazy.js", ...from("p1"))).text(), "lazy()", name + ": the page of V1 keeps V1");
    assert.equal(await (await x.get("static/lazy.js", ...from("p2"))).text(), "lazy() v2", name + ": the page of V2 gets V2");
    assert.deepEqual(w.st.open.map(c => c.told.length), [0, 0], name + ": nothing to say");
  }
}
{ // a file the open page had not read yet: unchanged, it comes from the network and is checked; changed, the page gets the newer one and is told
  const w = await opened(), x = next(w, true);
  assert.equal(await (await x.get("static/app.js", ...from("p1"))).text(), "app()");
  assert.deepEqual(w.st.open[0].told, []);
  assert.ok(await (await x.ctx.caches.open("mzlab-app-abc")).match(O + "static/app.js"), "kept with the version of the page");
  assert.equal(await (await x.get("static/late.js", ...from("p1"))).text(), "late() v2");
  assert.deepEqual(w.st.open[0].told, ["sw-old"]);
  assert.equal(await (await x.ctx.caches.open("mzlab-app-abc")).match(O + "static/late.js"), undefined, "never stored as a file of V1");
}
{ // the workers of the page, and a page inside the page, are of its version; so is a worker made from a blob, which no request announces
  const w = await opened();
  await w.get("static/app.js", ...from("p1"));
  const x = next(w, true);
  await x.get("static/app.js", { destination: "worker" }, undefined, { clientId: "p1", resultingClientId: "w1" });
  await x.get("static/app.js", { mode: "navigate", destination: "iframe" }, undefined, { clientId: "p1", resultingClientId: "f1" });
  x.st.open.push(client("w1", "worker"), client("f1"), client("blob", "worker"));
  for (const id of ["w1", "f1", "blob", "still loading"]) assert.equal(await (await next(x, true).get("static/lazy.js", ...from(id))).text(), "lazy()", id);
}
{ // the earlier cache stays while a page of its version is open, and goes once it is closed
  const fill = async x => { x.listeners.install(x.ev()); x.timers[0](); for (let i = 0; i < 200 && !await x.ctx.caches.match(O + ".fill-done", { cacheName: "mzlab-app-zzz" }); i++) await new Promise(r => setTimeout(r, 10)); await new Promise(r => setTimeout(r, 50)); };
  const w = await opened(), x = next(w, true);
  await fill(x);
  assert.ok(x.stores.has("mzlab-app-abc"), "a page of V1 is open");
  w.st.open.length = 0;
  const y = next(x, true);
  await fill(y);
  assert.ok(!y.stores.has("mzlab-app-abc"), "closed: its cache goes");
}
{ // a page loaded without the worker (Shift+reload, first visit) says its commit: it gets its version and this worker
  const w = await opened(), say = async (x, c, commit) => { const e = { data: { op: "sw-page", commit }, source: c, ...x.ev() }; x.listeners.message(e); await Promise.all(e.later); };
  const p3 = client("p3"); w.st.open.push(p3);
  const x = next(w, true);
  await say(x, p3, "c1");
  assert.equal(x.st.claims, 1);
  assert.equal(await (await x.get("static/lazy.js", ...from("p3"))).text(), "lazy()");
  await say(x, w.st.open[0], "c2");
  assert.equal(await (await x.get("static/lazy.js", ...from("p1"))).text(), "lazy()", "a version already known does not change");
}
{ // on a reload WebKit asks with its own If-None-Match, so the answer is a bare 304: the file is asked again by address, and the page gets a 200 with its body
  for (const known of [true, false]) {
    const w = mondo({ ...FILES, "static/app.js": "older()" }, known ? manifest() : JSON.stringify({ app: "abc", files: {} })), base = w.ctx.fetch, asked = [];
    w.ctx.fetch = async (r, init) => {
      const byAddress = typeof r === "string";
      if (!/app\.js$/.test(byAddress ? r : r.url)) return base(r, init);
      asked.push(byAddress ? init.cache : 304);
      if (byAddress) return base(r, init);
      const raw = new Response("", { status: 200 });
      return new Proxy(raw, { get: (o, k) => k === "status" ? 304 : typeof o[k] === "function" ? o[k].bind(o) : o[k] });      // a 304 with a body, which only a browser can make
    };
    const res = await w.get("static/app.js");
    assert.equal(res.status, 200);
    assert.equal(await res.text(), "older()");
    assert.deepEqual(asked, known ? [304, "reload", 304, "reload"] : [304, "reload"]);
  }
}
{ // a first visit: the worker takes the files of the start while the page reloads; the small ones come out of one pack, and nothing waits for the manifest
  const PACK = "static/startup-pack-first-0123456789abcdef.json", OPEN = "static/startup-pack-open-0123456789abcdef.json";
  const net = { ...FILES, "static/open.js": "open()", [PACK]: JSON.stringify([["static/lazy.js", "lazy()"]]), [OPEN]: JSON.stringify([["static/open.js", "open()"]]) };
  const early = Object.fromEntries(["index.html", "static/app.js", "static/big.wasm", PACK, OPEN].map(p => [p, sha(net[p])]));
  const start = (over = null, isolates = true, active = null) => {
    const w = mondo({ ...net, ...over }, manifest(), isolates, "abc", early);
    w.sw.registration.active = active; w.st.hang = !over;               // the manifest is still on its way
    const e = w.ev(); w.listeners.install(e);
    return Promise.all(e.later).then(() => w);
  };
  const w = await start();
  assert.deepEqual([...w.st.fetches].sort(), ["static/app.js", "static/big.wasm", PACK, "static/sw-manifest.json"].sort(), "asked for at install, before any page; the pack of the first file opened comes after them");
  const lazy = await w.get("static/lazy.js");
  assert.deepEqual([await lazy.text(), lazy.headers.get("X-From")], ["lazy()", "pack"]);
  assert.equal(await (await w.get("static/big.wasm")).text(), "wasm");
  assert.equal(await (await w.get("static/app.js")).text(), "app()");
  assert.deepEqual(["static/lazy.js", "static/big.wasm", "static/app.js"].map(w.netCount), [0, 1, 1], "nothing is downloaded twice");
  await new Promise(r => setTimeout(r, 20));
  assert.deepEqual([await (await w.get("static/open.js")).text(), w.netCount(OPEN), w.netCount("static/open.js")], ["open()", 1, 0], "what a file opened asks for is there too");
  const bad = await start({ [PACK]: "[[\"static/lazy.js\", \"other()\"]]", "static/app.js": "other()" });
  assert.equal(await (await bad.get("static/lazy.js")).text(), "lazy()", "a pack that is not the one of the build is not used");
  assert.equal(await (await bad.get("static/app.js")).text(), "other()");
  const kept = [...bad.stores.get("mzlab-app-abc")?.keys() || []];
  assert.ok(!kept.includes(O + "static/app.js"), "a wrong file is never stored " + kept);
  for (const x of [await start(null, false), await start(null, true, {})]) assert.equal(x.netCount(PACK), 0, "no reload to come (WebKit), or a worker before this one: nothing ahead");
}
console.log("sw_cache_node ok");
