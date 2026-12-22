// The packs of the offline copy (mzlab/web/sw.js `llenarPacks`, tools/site_packs.py) with a mocked service-worker scope: an empty cache is filled from them,
// and a wrong pack, a wrong file, a missing index or decoder ends in the same cache through single files. Timers run at once and move a virtual clock.
// With a path as argument the decoder is that real .wasm (crates/mzlab-lettori-wasm, feature `zstd`) and the packs are zstd frames of one stored block.
import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const src = fs.readFileSync(path.join(root, "mzlab/web/sw.js"), "utf8").replace("__APP__", "abc").replace("__BIG__", "v-1");
const real = process.argv[2] ? fs.readFileSync(process.argv[2]) : null;
const sha = b => crypto.createHash("sha256").update(b).digest("hex");
const O = "https://x.test/", ZSTD = "static/wasm-lettori/zstd/mzlab_lettori_wasm_bg.wasm";
const FILES = { "index.html": "<html>", "static/a.js": "a()", "static/b.js": "b()", "static/c.wasm": "wasm c", "static/d.json": "{}", "static/e.png": "png", [ZSTD]: real || "decoder", "static/lang/en/x.json": "{\"x\":1}" };

/** A zstd frame of one stored block (at most 255 bytes); the stand-in decoder strips the same 9 bytes. */
const pack = body => { const b = Buffer.from(body), h = 1 | (b.length << 3); return Buffer.concat([Buffer.from([0x28, 0xb5, 0x2f, 0xfd, 0x20, b.length, h & 255, h >> 8, 0]), b]); };
function sito(groups = [["static/c.wasm", ZSTD].slice(0, real ? 1 : 2), ["index.html", "static/a.js", "static/b.js", "static/d.json"]]) {
  const net = { ...FILES }, index = groups.map(g => {
    const z = pack(g.map(p => FILES[p]).join("")), file = `static/packs/${sha(z).slice(0, 16)}.zst`;
    net[file] = z;
    return { file, sha256: sha(z), files: g.map(p => [p, Buffer.byteLength(FILES[p])]) };
  });
  net["static/packs/index.json"] = JSON.stringify(index);
  return { net, index };
}

/** The exports of the module as sw.js calls them, on a memory that grows at every call (a view kept across a call would be empty). */
const finto = () => {
  const st = { memory: { buffer: new ArrayBuffer(1024) }, freed: 0, calls: 0 };
  return { st, WebAssembly: { compile: async () => ({}), Module: { imports: () => [] }, instantiate: async () => ({ exports: {
    get memory() { return st.memory; }, __wbindgen_malloc: () => 16, __wbindgen_free: () => { st.freed++; },
    zstd_decode(at, n) {
      st.calls++;
      const old = new Uint8Array(st.memory.buffer), body = old.slice(at + 9, at + n);
      st.memory = { buffer: new ArrayBuffer(4096) };
      new Uint8Array(st.memory.buffer).set(body, 512);
      return [512, body.length, 0, 0];
    } } }) } };
};

async function riempi({ net }, { packs = true, seen = [], earlier = false, light = false } = {}) {
  const listeners = {}, stores = new Map(), st = { fetches: [], clock: 0 }, dec = finto();
  const url = r => new URL(typeof r === "string" ? r : r.url).href;
  const open = async name => {
    if (!stores.has(name)) stores.set(name, new Map());
    const m = stores.get(name);
    return { match: async r => m.get(url(new URL(typeof r === "string" ? r : r.url, O).href))?.clone(), put: async (r, res) => { m.set(new URL(typeof r === "string" ? r : r.url, O).href, res.clone()); }, keys: async () => [...m.keys()].map(u => ({ url: u })) };
  };
  const man = JSON.stringify({ app: "abc", files: Object.fromEntries(Object.entries(FILES).map(([k, v]) => [k, sha(v)])), nofill: ["static/lang/en/x.json"], ...(packs ? { packs: true } : {}) });
  const sw = { addEventListener: (n, f) => { listeners[n] = f; }, skipWaiting() {}, clients: { claim() {}, matchAll: async () => [] }, registration: { update: async () => {}, active: null, installing: null, waiting: null } };
  vm.runInNewContext(src, {
    self: sw, location: { origin: "https://x.test", href: O + "sw.js" }, URL, Headers, Response, Request, AbortController, Uint8Array, crypto: crypto.webcrypto, console: { info() {}, warn() {} }, importScripts() {},
    NOMI: { CACHE_APP: "mzlab-app-", CACHE_BIG: "mzlab-big-", CACHE_PREFIX: "mzlab-", ISOLATES: true }, WebAssembly: real ? WebAssembly : dec.WebAssembly,
    Date: class extends Date { static now() { return 1e12 + st.clock; } }, setTimeout: (f, ms = 0) => setTimeout(() => { st.clock += ms; f(); }, 0),
    caches: { open, keys: async () => [...stores.keys()], delete: async n => stores.delete(n), match: async (r, o) => (stores.has(o.cacheName) ? (await open(o.cacheName)).match(r) : undefined) },
    fetch: async r => {
      const p = new URL(typeof r === "string" ? r : r.url).pathname.slice(1);
      st.fetches.push(p);
      if (p === "static/sw-manifest.json") return new Response(man);
      return net[p] === undefined ? new Response("", { status: 404 }) : new Response(net[p]);
    },
  });
  const app = await open("mzlab-app-abc");
  for (const p of seen) await app.put(O + p, new Response(FILES[p]));
  if (earlier) await (await open("mzlab-app-old")).put(O + "static/a.js", new Response(FILES["static/a.js"]));
  if (light) await (await open("mzlab-opz")).put(O + ".light", new Response("1"));
  listeners.install({ waitUntil() {} });
  const end = Date.now() + 5000;
  let full = false;
  while (!light && !(full = !!(await app.match(O + ".fill-done"))) && Date.now() < end && !(net[ZSTD] === undefined && st.fetches.length > 12)) await new Promise(r => setTimeout(r, 5));
  if (light) await new Promise(r => setTimeout(r, 100));
  const cached = {};
  for (const [k, v] of stores.get("mzlab-app-abc")) cached[k.slice(O.length)] = [sha(Buffer.from(await v.clone().arrayBuffer())), v.headers.get("Content-Type"), v.headers.get("Cross-Origin-Embedder-Policy")];
  const got = p => st.fetches.filter(f => f === p).length;
  return { full, cached, fetches: st.fetches, got, dec: dec.st };
}
const intera = (w, what) => {
  assert.ok(w.full, `${what}: the fill leaves its mark`);
  for (const [p, body] of Object.entries(FILES)) if (p !== "static/lang/en/x.json") assert.equal(w.cached[p]?.[0], sha(body), `${what}: ${p}`);
  assert.equal(w.cached[""]?.[0], sha(FILES["index.html"]), `${what}: the page is also stored as its folder`);
  assert.equal(w.cached["static/lang/en/x.json"], undefined, `${what}: nofill`);
  assert.ok(!Object.keys(w.cached).some(k => k.startsWith("static/packs/")), `${what}: the packs themselves are not kept`);
};
const uno = ["index.html", "static/a.js", "static/b.js", "static/c.wasm", "static/d.json"];     // the files of the packs

{ // an empty cache: every file of a pack comes from it, with its type and the isolation header
  const s = sito(), w = await riempi(s);
  intera(w, "packs");
  for (const p of uno) assert.equal(w.got(p), 0, `${p} is not fetched on its own`);
  assert.equal(w.got("static/e.png"), 1, "a file of no pack is");
  assert.deepEqual([w.cached["static/a.js"][1], w.cached["static/c.wasm"][1], w.cached["index.html"][1], w.cached["static/d.json"][1]],
    ["application/javascript; charset=utf-8", "application/wasm", "text/html; charset=utf-8", "application/json; charset=utf-8"]);
  assert.equal(w.cached["static/c.wasm"][2], "require-corp");
  if (!real) assert.equal(w.dec.freed, w.dec.calls, "the decoder's memory is given back");
}
{ // a pack cut or changed on the way, and a pack whose list is wrong: the same cache, file by file
  const s = sito();
  s.net[s.index[1].file] = Buffer.concat([s.net[s.index[1].file], Buffer.from("x")]);
  const w = await riempi(s);
  intera(w, "wrong pack");
  assert.equal(w.got("static/a.js"), 1);
  assert.equal(w.got("static/c.wasm"), 0, "the other pack still counts");
  const t = sito();
  [t.index[1].files[1], t.index[1].files[2]] = [t.index[1].files[2], t.index[1].files[1]];
  t.net["static/packs/index.json"] = JSON.stringify(t.index);
  const v = await riempi(t);
  intera(v, "wrong order");
  assert.equal(v.got("static/a.js"), 1, "a file with another hash is never stored from a pack");
  const u = sito();
  u.index[1].files[1][1]++;
  u.net["static/packs/index.json"] = JSON.stringify(u.index);
  intera(await riempi(u), "wrong size");
}
{ // no index (a site copied without the folder), no `packs` in the manifest
  const s = sito();
  delete s.net["static/packs/index.json"];
  intera(await riempi(s), "no index");
  const w = await riempi(sito(), { packs: false });
  intera(w, "no packs");
  assert.ok(!w.fetches.some(f => f.startsWith("static/packs/")));
}
{ // no decoder: everything else is stored, and the fill is not marked complete (as for any missing file)
  const s = sito();
  delete s.net[ZSTD];
  const w = await riempi(s);
  await new Promise(r => setTimeout(r, 50));
  assert.ok(!w.full);
  assert.ok(uno.every(p => w.got(p) >= 1));
}
{ // a pack mostly in the cache is left out; after a deploy the files come from the earlier cache; Light mode fetches nothing
  const s = sito(), w = await riempi(s, { seen: ["static/a.js", "static/b.js", "static/d.json"] });
  intera(w, "mostly there");
  assert.equal(w.got(s.index[1].file), 0);
  assert.equal(w.got("index.html"), 1);
  const v = await riempi(sito(), { earlier: true });
  intera(v, "after a deploy");
  assert.ok(!v.fetches.some(f => f.startsWith("static/packs/")));
  assert.equal(v.got("static/a.js"), 0);
  assert.ok(!(await riempi(sito(), { light: true })).fetches.some(f => f.startsWith("static/packs/")));
}
console.log("ok");
