// The packs of the offline copy (mzlab/web/sw-packs.js, tools/site_packs.py) with a mocked service-worker scope: an empty cache is filled from them,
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
const part = fs.readFileSync(path.join(root, "mzlab/web/sw-packs.js"), "utf8");
const real = process.argv[2] ? fs.readFileSync(process.argv[2]) : null;
const sha = b => crypto.createHash("sha256").update(b).digest("hex");
const O = "https://x.test/", START = "static/startup-pack-0123456789abcdef.json", ZSTD = "static/wasm-lettori/zstd/mzlab_lettori_wasm_bg.wasm";
const FILES = { "index.html": "<html>", "static/a.js": "a()", "static/b.js": "b()", "static/c.wasm": "wasm c", "static/d.json": "{}", "static/e.png": "png", [ZSTD]: real || "decoder", "static/big.wasm": "engine ".repeat(40000), [START]: JSON.stringify([["a.js", "a()\n//# sourceURL=static/a.js\n"], ["b.js", "other\n//# sourceURL=static/b.js\n"]]), "static/lang/en/x.json": "{\"x\":1}" };

/** A zstd frame of one stored block (at most 255 bytes), or what a pack with a prefix holds: the header of a frame of any size, then the last block. */
const pack = (body, after = false) => { const b = Buffer.from(body), h = 1 | (b.length << 3); return Buffer.concat([Buffer.from([0x28, 0xb5, 0x2f, 0xfd, ...(after ? [0, 0x70] : [0x20, b.length]), h & 255, h >> 8, 0]), b]); };
function sito(groups = [["static/c.wasm", ZSTD].slice(0, real ? 1 : 2), ["index.html", "static/a.js", "static/b.js", "static/d.json"]], prefix = []) {
  const net = { ...FILES }, list = g => g.map(p => [p, Buffer.byteLength(FILES[p])]), index = groups.map((g, i) => {
    const z = pack(g.map(p => FILES[p]).join(""), !!prefix[i]), file = `static/packs/${sha(z).slice(0, 16)}.zst`;
    net[file] = z;
    return { file, sha256: sha(z), files: list(g), ...(prefix[i] ? { prefix: list(prefix[i]) } : {}) };
  });
  net["static/packs/index.json"] = JSON.stringify(index);
  return { net, index };
}

/** The exports of the module as sw.js calls them, on a memory that grows at every call (a view kept across a call would be empty). */
const finto = () => {
  const st = { memory: { buffer: new ArrayBuffer(1 << 20) }, freed: 0, calls: 0 };
  return { st, WebAssembly: { compile: async () => ({}), Module: { imports: () => [] }, instantiate: async () => ({ exports: {
    get memory() { return st.memory; }, __wbindgen_malloc: () => 16, __wbindgen_free: () => { st.freed++; },
    zstd_decode(at, n) {
      st.calls++;
      const old = new Uint8Array(st.memory.buffer), blocks = [];
      for (let i = at + 6; i < at + n;) { const h = old[i] | old[i + 1] << 8 | old[i + 2] << 16; blocks.push(old.slice(i + 3, i += 3 + (h >> 3))); }
      const body = Buffer.concat(blocks);
      st.memory = { buffer: new ArrayBuffer(1 << 20) };
      new Uint8Array(st.memory.buffer).set(body, 512);
      return [512, body.length, 0, 0];
    } } }) } };
};

async function riempi({ net }, { packs = true, seen = [], earlier = null, light = false, near = {}, wait = () => null, give = "" } = {}) {
  const listeners = {}, stores = new Map(), st = { fetches: [], clock: 0 }, dec = finto();
  const url = r => new URL(typeof r === "string" ? r : r.url).href;
  const open = async name => {
    if (!stores.has(name)) stores.set(name, new Map());
    const m = stores.get(name);
    return { match: async r => m.get(url(new URL(typeof r === "string" ? r : r.url, O).href))?.clone(), put: async (r, res) => { m.set(new URL(typeof r === "string" ? r : r.url, O).href, res.clone()); }, keys: async () => [...m.keys()].map(u => ({ url: u })) };
  };
  const man = JSON.stringify({ app: "abc", files: Object.fromEntries(Object.entries(FILES).map(([k, v]) => [k, sha(v)])), nofill: ["static/lang/en/x.json"], ...(packs ? { packs: true } : {}) });
  const sw = { addEventListener: (n, f) => { listeners[n] = f; }, skipWaiting() {}, clients: { claim() {}, matchAll: async () => [] }, registration: { update: async () => {}, active: null, installing: null, waiting: null } };
  const scope = vm.createContext({
    self: sw, location: { origin: "https://x.test", href: O + "sw.js" }, URL, Headers, Response, Request, AbortController, Uint8Array, crypto: crypto.webcrypto, console: { info() {}, warn() {} }, importScripts(u) { if (u === "static/sw-packs.js?v=abc") vm.runInContext(part, scope); },
    NOMI: { CACHE_APP: "mzlab-app-", CACHE_BIG: "mzlab-big-", CACHE_PREFIX: "mzlab-", ISOLATES: true }, WebAssembly: real ? WebAssembly : dec.WebAssembly,
    Date: class extends Date { static now() { return 1e12 + st.clock; } }, setTimeout: (f, ms = 0) => setTimeout(() => { st.clock += ms; f(); }, 0),
    caches: { open, keys: async () => [...stores.keys()], delete: async n => stores.delete(n), match: async (r, o) => (stores.has(o.cacheName) ? (await open(o.cacheName)).match(r) : undefined) },
    fetch: async (r, o) => {
      const p = new URL(typeof r === "string" ? r : r.url).pathname.slice(1);
      if (o?.cache === "only-if-cached") return near[p] === undefined ? new Response("", { status: 504 }) : new Response(near[p]);
      st.fetches.push(p);
      await wait(p);
      if (p === "static/sw-manifest.json") return new Response(man);
      return net[p] === undefined || net[p] === null ? new Response("", { status: 404 }) : new Response(net[p]);
    },
  });
  vm.runInContext(src, scope);
  const app = await open("mzlab-app-abc");
  for (const p of seen) await app.put(O + p, new Response(FILES[p]));
  for (const [p, body] of Object.entries(earlier || {})) await (await open("mzlab-app-old")).put(O + p, new Response(body));
  if (light) await (await open("mzlab-opz")).put(O + ".light", new Response("1"));
  listeners.install({ waitUntil() {} });
  const end = Date.now() + 5000;
  let full = false;
  while (!light && !(full = !!(await app.match(O + ".fill-done"))) && Date.now() < end && !((net[ZSTD] === undefined || give) && st.fetches.length > 12 && stores.get("mzlab-app-abc").size > 6)) await new Promise(r => setTimeout(r, 5));
  if (light) await new Promise(r => setTimeout(r, 100));
  const cached = {};
  for (const [k, v] of stores.get("mzlab-app-abc")) cached[k.slice(O.length)] = [sha(Buffer.from(await v.clone().arrayBuffer())), v.headers.get("Content-Type"), v.headers.get("Cross-Origin-Embedder-Policy")];
  const got = p => st.fetches.filter(f => f === p).length;
  /** What the page gets for a file; a page's `destination` cannot be set on a Request. */
  const ask = (p, destination) => new Promise((ok, no) => {
    const request = Object.defineProperty(new Request(O + p), "destination", { value: destination });
    listeners.fetch({ request, clientId: "", resultingClientId: "", waitUntil() {}, respondWith: r => { Promise.resolve(r).then(ok, no); } });
  });
  return { full, cached, fetches: st.fetches, got, dec: dec.st, ask };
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
{ // a pack that starts from files of the cache; a file it lacks there is fetched (once), and one that cannot be had leaves the pack out
  const s = () => sito([["static/c.wasm"], ["static/a.js", "static/b.js"]], [["static/big.wasm", "static/d.json"], ["static/c.wasm"]]);
  const w = await riempi(s(), { seen: ["static/big.wasm", "static/d.json"] });
  intera(w, "prefix");
  assert.deepEqual(["static/a.js", "static/b.js", "static/c.wasm", "static/big.wasm", "static/d.json"].map(w.got), [0, 0, 0, 0, 0]);
  const v = await riempi(s());
  intera(v, "prefix not in the cache");
  assert.deepEqual(["static/a.js", "static/c.wasm", "static/big.wasm", "static/d.json"].map(v.got), [0, 0, 1, 1]);
  const t = s();
  delete t.net["static/d.json"];
  const u = await riempi(t, { give: "static/d.json" });
  assert.ok(!u.full && u.cached["static/c.wasm"][0] === sha(FILES["static/c.wasm"]), "the file comes on its own");
  assert.equal(u.got("static/c.wasm"), 1);
  assert.equal(u.got("static/a.js"), 0, "the next pack starts from it");
}
{ // the scripts of a start-up pack in the cache are stored as files too, checked one by one
  const w = await riempi(sito([["static/c.wasm"]]), { seen: [START] });
  intera(w, "start-up packs");
  assert.deepEqual([w.got("static/a.js"), w.got("static/b.js")], [0, 1], "b.js is not the file of the manifest there");
  assert.equal(w.cached["static/a.js"][1], "application/javascript; charset=utf-8");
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
  const all = Object.fromEntries(Object.entries(FILES).filter(([p]) => p !== "static/e.png"));
  const v = await riempi(sito(), { earlier: all });
  intera(v, "after a deploy");
  assert.ok(!v.fetches.some(f => f.startsWith("static/packs/")), "one image changed: neither packs nor differences");
  assert.deepEqual([...uno, "static/e.png"].map(v.got), [0, 0, 0, 0, 0, 1]);
  assert.ok(!(await riempi(sito(), { light: true })).fetches.some(f => f.startsWith("static/packs/")));
}
{ // after a deploy: a module that changed comes as its difference from the earlier copy, and in every other case from the pack or on its own
  const OLD = "old wasm ".repeat(20000), C = "static/c.wasm", BIG = "static/big.wasm";
  /** The site with a difference of c.wasm and of the engine from OLD, and a browser that has OLD for both; `change` spoils one of the two. */
  const torna = async (change = () => {}, earlier = {}, near = {}) => {
    const s = sito([[C], ["index.html", "static/a.js", "static/b.js", "static/d.json"]]), delta = {};
    for (const p of [C, "static/d.json"]) {
      const z = pack(FILES[p], true), file = `static/packs/${sha(z).slice(0, 16)}.zst`;
      s.net[file] = z;
      delta[p] = { size: Buffer.byteLength(FILES[p]), from: { [sha(OLD)]: [file, sha(z)] } };
    }
    change(s.net, delta, delta[C].from[sha(OLD)]);
    if (s.net["static/packs/delta.json"] === undefined) s.net["static/packs/delta.json"] = JSON.stringify(delta);
    const w = await riempi(s, { near, earlier: { "static/a.js": FILES["static/a.js"], [ZSTD]: FILES[ZSTD], [C]: OLD, [BIG]: OLD, ...earlier } });
    return { w, file: delta[C]?.from[sha(OLD)]?.[0], pack: s.index[0].file };
  };
  const { w, file, pack: whole } = await torna();
  intera(w, "difference");
  assert.deepEqual([file, whole, C, BIG, "static/a.js", ZSTD].map(w.got), [1, 0, 0, 1, 0, 0], "only the difference travels; the module with none comes whole");
  assert.equal(w.cached[C][1], "application/wasm");
  const now = (await torna(undefined, {}, { [C]: FILES[C] })).w, stale = (await torna(undefined, {}, { [C]: OLD })).w;
  intera(now, "in the HTTP cache");
  assert.deepEqual([now.got(file), stale.got(file), stale.got(C)], [0, 1, 0], "what the page has just taken does not travel again; an older one there is not used");
  for (const [what, change, got, earlier] of [
    ["no delta.json", net => { net["static/packs/delta.json"] = null; }, 0],
    ["delta.json is not JSON", net => { net["static/packs/delta.json"] = "<html>"; }, 0],
    ["a difference changed on the way", (net, d, [f]) => { net[f] = Buffer.from("x"); }, 2],
    ["a difference that is not there", (net, d, [f]) => { net[f] = null; }, 2],
    ["a difference of another file", (net, d, way) => { const z = pack("wasm x", true); way[1] = sha(z); net[way[0]] = z; }, 1],
    ["a wrong size", (net, d) => { d[C].size++; }, 1],
    ["an earlier copy with other bytes", () => {}, 0, { [C]: "older still" }],
  ]) {
    const t = await torna(change, earlier);
    intera(t.w, what);
    assert.deepEqual([t.w.got(t.file), t.w.got(t.pack), t.w.got(C)], [got, 1, 0], `${what}: the pack gives the module`);
  }
}
// The drawing editor (static/packs/draw.json): the page's warm-up reads its index.html as data, Draw opens it in a frame.
const K = "static/vendor/ketcher/", KET = { [K + "index.html"]: "<ketcher>", [K + "assets/i.js"]: "k()", [K + "assets/w.wasm"]: "wasm w" };
/** A worker with an empty cache over a site with the editor; `ask` is a request of the page, and a pack named in `held` arrives when `free` is called. */
async function disegna({ change = () => {}, held = false } = {}) {
  const net = { ...FILES, ...KET }, draw = { sums: Object.fromEntries(Object.entries(KET).map(([p, b]) => [p, sha(b)])), packs: [] };
  for (const g of [[K + "assets/i.js", K + "index.html"], [K + "assets/w.wasm"]]) {
    const z = pack(g.map(p => KET[p]).join("")), file = `static/packs/${sha(z).slice(0, 16)}.zst`;
    net[file] = z;
    draw.packs.push({ file, sha256: sha(z), files: g.map(p => [p, Buffer.byteLength(KET[p])]) });
  }
  change(net, draw);
  if (net["static/packs/draw.json"] === undefined) net["static/packs/draw.json"] = JSON.stringify(draw);
  let free = () => {};
  const gate = new Promise(r => { free = r; }), last = draw.packs[1]?.file;
  const w = await riempi({ net }, { wait: p => (held && p === last ? gate : null), light: true });
  const ask = async (p, destination = "") => { const r = await w.ask(p, destination); return [r.status, await r.text(), r.headers.get("Content-Type"), r.headers.get("Cross-Origin-Embedder-Policy")]; };
  return { ...w, ask, free, draw };
}
{ // the warm-up takes the editor from the packs, and nothing of it file by file
  const w = await disegna(), page = await w.ask(K + "index.html");
  assert.deepEqual(page, [200, KET[K + "index.html"], "text/html; charset=utf-8", "require-corp"]);
  assert.equal((await w.ask(K + "assets/i.js", "script"))[1], "k()");
  assert.deepEqual((await w.ask(K + "assets/w.wasm")).slice(1, 3), ["wasm w", "application/wasm"]);
  assert.ok(!w.fetches.some(f => f.startsWith(K)), "no file of the editor on its own");
  assert.equal(w.got("static/packs/draw.json"), 1, "the packs are asked for once");
  if (!real) assert.equal(w.dec.freed, w.dec.calls);
}
{ // Draw opened with no warm-up: its files, one by one, as they are needed
  const w = await disegna();
  await w.ask(K + "index.html", "iframe");
  await w.ask(K + "assets/i.js", "script");
  assert.deepEqual([w.got(K + "index.html"), w.got(K + "assets/i.js"), w.got("static/packs/draw.json")], [1, 1, 0]);
}
{ // the text of the editor does not wait for the pack of its .wasm
  const w = await disegna({ held: true });
  assert.equal((await w.ask(K + "index.html"))[1], "<ketcher>");
  const late = w.ask(K + "assets/w.wasm");
  assert.equal(await Promise.race([late.then(() => "served"), new Promise(r => setTimeout(() => r("waits"), 60))]), "waits");
  w.free();
  assert.equal((await late)[1], "wasm w");
  assert.equal(w.got(K + "assets/w.wasm"), 0);
}
for (const [what, change, alone] of [
  ["no draw.json", net => { net["static/packs/draw.json"] = null; }, 3],
  ["draw.json is not JSON", net => { net["static/packs/draw.json"] = "<html>"; }, 3],
  ["a pack changed on the way", (net, d) => { net[d.packs[0].file] = Buffer.from("x"); }, 2],
  ["a file with another hash", (net, d) => { d.sums[K + "assets/i.js"] = "0"; }, 1],
  ["no decoder", net => { net[ZSTD] = null; }, 3],
]) { // whatever the packs do not give comes from the network
  const w = await disegna({ change });
  for (const [p, body] of Object.entries(KET)) assert.equal((await w.ask(p))[1], body, `${what}: ${p}`);
  assert.equal(w.fetches.filter(f => f.startsWith(K)).length, alone, what);
}
console.log("ok");
