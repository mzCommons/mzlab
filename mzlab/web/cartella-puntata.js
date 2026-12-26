// @ts-strict
"use strict";
// The folder pointed at and remembered (docs/agenti/data-folder.md). The user points at a folder of the computer ONCE (showDirectoryPicker); the handle is kept in
// IndexedDB "qqq_lab" (store `kv`, key `cartella.puntata`) and found again at the next visit. The compatible files it holds appear GREY («not loaded») and a click
// loads one: nothing is copied before that, the file is read through the handle. Four kinds (kindOf): data (reader families), method (.dam, .exp, .lcm), library, table; data are listed
// under «Data», the others under «Others». The list follows the folder: FileSystemObserver where it exists, otherwise a light rescan when the tab is shown again and every 20 s.
// Pure parts (kindOf, collect, pairScans, visible) have no DOM and are tested in node (tests/test_cartella_puntata.py). Desktop app: cartella-puntata-desktop.js.

// the warm-up of the folder (riscalda.js), once it is loaded
const riscaldaDi = () => /** @type {any} */ (window).RISCALDA;

/** the names, in lower case, of the other files of a run: the .wiff.scan of a .wiff, the .ibd of an .imzML, the spectra of a .dx */
const scansOf = (/** @type {string} */ name) => { const n = name.toLowerCase(); return n.endsWith(".wiff") ? [n + ".scan"] : n.endsWith(".imzml") ? [n.replace(/imzml$/, "ibd")] : n.endsWith(".dx") ? ["scan", "peak", "profile"].map(e => n.replace(/dx$/, `ms${e}.bin`)) : []; };

const CartPP = (() => {
  const KEY = "cartella.puntata", MAXD = 3, CAP = 3000, POLL = 20000;
  const HIDDEN = n => n[0] === "." || n === "__MACOSX";
  // Same registry as folder_cmd.rs. The page inflates mzXML.gz before handing it to the reader.
  /** @type {Record<string, {ext: string[]}>} */
  const families = typeof window !== "undefined" && window.LETTORI_FAM || {};
  const runs = new Set([".mzml", ".wiff", ".raw", ".mzxml.gz"]);
  for (const { ext } of Object.values(families)) for (const e of ext) {
    if (![".d", ".meth", ".wiff.scan", ".ibd"].includes(e)) runs.add(e);
  }
  /** @type {[string, RegExp][]} */
  const TIPI = [["method", /\.(dam|exp|lcm)$/i], ["library", /\.(msp|msl|mgf|mzlib|jsonl|ndjson)$/i], ["table", /\.(csv|tsv)$/i]];
  const kindOf = name => {
    const lower = name.toLowerCase();
    for (const suffix of runs) if (lower.endsWith(suffix)) return "data";
    for (const [t, re] of TIPI) if (re.test(name)) return t;
    return null;
  };
  // folder datasets (the same the drop path reads, and `mzlab-cli file list`): any *.d folder (Agilent .D, Bruker .d: the loader says what is missing) unless it is a folder of runs (two inside and no main file of its own, `folder::holds_runs`), a folder that holds a _FUNCnnn.DAT (Waters),
  // a Bruker flex sample (a folder of spots such as `0_B1`, or one spot: `mzlab_lettori::folder::has_spots`)
  const subs = async h => { const out = []; for await (const [n, e] of h.entries()) out.push({ n, e, dir: e.kind === "directory" }); return out; };
  const hasFid = async (h, depth) => { const l = await subs(h); if (l.some(x => !x.dir && x.n === "fid")) return true; for (const x of l) if (x.dir && depth && await hasFid(x.e, depth - 1)) return true; return false; };
  const isSpot = async (name, h) => { if (/^\d+_[A-Z][A-Z\d]*\d$/.test(name)) for (const x of await subs(h)) if (x.dir && /^\d+$/.test(x.n) && await hasFid(x.e, 2)) return true; return false; };
  async function flexOf(name, h) {
    if (await isSpot(name, h)) return "bruker-flex";
    for (const x of await subs(h)) if (x.dir && await isSpot(x.n, x.e)) return "bruker-flex";
    return null;
  }
  async function bundleOf(name, h) {
    const l = await subs(h), has = (list, re) => list.some(x => !x.dir && re.test(x.n)), acq = l.find(x => x.dir && /^acqdata$/i.test(x.n));
    const own = has(l, /^((data|msd1)\.ms|analysis\.(tdf|tsf|baf|yep)|storage\.mcf_idx|integrated\.index|_func\d+\.dat)$/i) || (acq && has(await subs(acq.e), /^msscan\.bin$/i));
    if (/\.d$/i.test(name) && name.length > 2 && (own || l.filter(x => /^[^.].*\.(d|raw|cdf|mzx?ml|wiff|lcd)$/i.test(x.n)).length < 2)) return "d";
    if (has(l, /^_func\d+\.dat$/i)) return "waters-raw";
    if (/\.raw$/i.test(name)) return null;
    if (own) return "d";
    return flexOf(name, h);
  }
  // the name a loaded run has in the list (x.D -> x.mzML as AgilentD.mzmlName / WatersRaw.mzmlName)
  const listName = x => (x.bundle ? plainName(x.name.replace(/\.(d|raw)$/i, "")) + ".mzML" : plainName(x.name)).toLowerCase();
  // files, bytes and latest date inside a folder dataset (capped), like the `members`, `size` and `mtime` of `folder/1`
  async function bundleStat(h, acc = { size: 0, mtime: 0, n: 0 }) {
    for await (const [name, e] of h.entries()) {
      if (HIDDEN(name) || acc.n >= 500) continue;
      if (e.kind === "directory") await bundleStat(e, acc);
      else { const f = await e.getFile(); acc.size += f.size; acc.mtime = Math.max(acc.mtime, f.lastModified); acc.n++; }
    }
    return acc;
  }
  // list of a directory handle (also a fake one in the tests): [{path, name, dir, kind, bundle?, h}], hidden folders skipped, depth and number limited
  async function collect(h, base = "", depth = 0, out = []) {
    for await (const [name, e] of h.entries()) {
      if (out.length >= CAP) break;
      if (HIDDEN(name)) continue;
      if (e.kind === "directory") {
        const b = await bundleOf(name, e);                  // a folder dataset is one row and is not entered
        if (b) out.push({ path: base + name, name, dir: base, kind: "data", bundle: b, h: e });
        else if (depth < MAXD) await collect(e, base + name + "/", depth + 1, out);
        continue;
      }
      const t = kindOf(name);
      if (t && !(/\.(ms|dx|prm|asc|res|result)$/i.test(name) && await AgilentD.foreignMs(await e.getFile()))) out.push({ path: base + name, name, dir: base, kind: t, h: e });
      else if (/\.(wiff\.scan|ibd)$|[^/]\.ms(scan|peak|profile)\.bin$/i.test(name)) out.push({ path: base + name, name, dir: base, kind: "scan", h: e });
    }
    return out;
  }
  // the .wiff.scan of a .wiff, the .ibd of an .imzML and the spectra of a .dx (same folder, same name); one that has its first half is not a row of its own
  const pairScans = (items, w) => scansOf(w.name).map(n => items.find(x => x.kind === "scan" && x.dir === w.dir && x.name.toLowerCase() === n)).filter(Boolean);
  // one pass: the scans of the pairs are collected once (first scan per folder and name, as pairScans finds it), then dropped
  const visible = items => {
    const key = (dir, name) => dir + "\0" + name.toLowerCase(), scans = new Map(), paired = new Set();
    for (const x of items) if (x.kind === "scan" && !scans.has(key(x.dir, x.name))) scans.set(key(x.dir, x.name), x);
    for (const w of items) for (const n of scansOf(w.name)) { const sc = scans.get(key(w.dir, n)); if (sc) paired.add(sc); }
    return items.filter(x => !paired.has(x));
  };
  const sameList = (a, b) => a.length === b.length && a.every((x, i) => x.path === b[i].path);

  /** @type {{ handle: any, name: string, perm: string, items: any[], opened: Set<any>, stats: Map<any, any>, busy: boolean, gen: number, opening: boolean, obs: any, timer: any, native: any, deb?: any }} */
  // `gen` changes with the folder (choose, forget): a scan that started on the old one drops its result; `opening` is "Load all" running
  const S = { handle: null, name: "", perm: "none", items: [], opened: new Set(), stats: new Map(), busy: false, gen: 0, opening: false, obs: null, timer: 0, native: null };
  const supported = () => typeof window !== "undefined" && !!window.CAPACITA && CAPACITA.ha("cartellaLocale") && !!/** @type {any} */ (window).showDirectoryPicker;
  return { kindOf, collect, pairScans, visible, sameList, listName, bundleStat, S, supported };
})();

// the list in the page: rows, groups, messages (the buttons call CartPunt when they are pressed)
const CartPuntVista = (() => {
  const { visible, listName, S, supported } = CartPP;
  const loadedNames = () => new Set((typeof ST !== "undefined" && ST.files || []).map(f => f.name.toLowerCase()));
  // a file counts as loaded by its name only when no other file of the folder has that name (pos/qc.mzML and neg/qc.mzML are told apart by path)
  const sameNames = () => { const m = new Map(); for (const x of S.items) { const k = listName(x); m.set(k, (m.get(k) || 0) + 1); } return m; };
  const loadedTest = () => { const names = loadedNames(), same = sameNames(); return x => S.opened.has(x.path) || (names.has(listName(x)) && same.get(listName(x)) === 1); };
  // a click whose pointer-down and pointer-up straddle a redraw is lost: no redraw while the pointer is down on the list
  let down = false, late = false;
  // ---- page
  const esc = s => String(s).replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  function rowHtml(x, i, done) {
    const T = (k, p) => I18N.t(k, p), st = S.stats.get(x.path), size = st && typeof sz === "function" ? " · " + sz(st.size) : "";
    const state = T(done ? "cartp.loaded" : "cartp.notloaded");
    const one = done ? "" : `<button type="button" class="sec sm cpone" data-i="${i}" aria-label="${esc(T("cartp.one.aria", { name: x.name }))}">${T("cartp.one")}</button>`;
    return `<li class="cpli"><button type="button" class="cprow${done ? " done" : ""}" data-i="${i}" title="${esc(T("cartp.row.tip"))}"><span class="cpn">${esc(x.dir + x.name)}</span><span class="cpm">${esc(state + size)}</span></button>${one}</li>`;
  }
  function render() {
    const box = document.getElementById("cartbody"), pick = document.getElementById("cartpick");
    if (!box || !pick) return;
    if (down) { late = true; return; }
    late = false;
    const T = (k, p) => I18N.t(k, p), nat = !!S.native;
    pick.hidden = !!window.MZLAB_PHONE; box.hidden = !!window.MZLAB_PHONE;
    // no folder yet: the icon is the way to choose one
    if ((!nat && (!supported() || !S.handle)) || (nat && !S.name)) { box.innerHTML = ""; return; }
    const head = `<div class="sm"><b>${T("cartp.where", { name: esc(S.name) })}</b> <button type="button" class="sec" id="cartforget">${T("cartp.forget")}</button> <button type="button" class="sec" id="cartrefresh">${T("cartp.refresh")}</button></div>`;
    // the visible list, the index of each item and the loaded files are computed once per redraw
    const vis = visible(S.items), idx = new Map(S.items.map((x, i) => [x, i])), isLoaded = loadedTest();
    let body;
    if (!nat && S.perm !== "granted") body = `${S.perm === "denied" ? `<p class="sm">${T("cartp.denied", { name: esc(S.name) })}</p>` : ""}<button type="button" class="go" id="cartgrant">${T("cartp.grant.btn")}</button>`;
    else {
      const data = vis.filter(x => x.kind === "data" || x.kind === "scan");
      const list = a => `<ul class="cplist">${a.map(x => rowHtml(x, idx.get(x), isLoaded(x))).join("")}</ul>`;
      body = !data.length ? `<p class="sm muted">${T("cartp.empty")}</p>`
        : `<h4>${T("cartp.data")} <span class="muted">${T("cartp.count", { n: data.length })}</span></h4>${list(data)}`;
    }
    const todo = vis.filter(x => x.kind === "data" && !isLoaded(x)), go = (nat || S.perm === "granted") && todo.length ? `<button type="button" class="go" id="cartgo"${S.opening ? " disabled" : ""}>${T("cartp.all")}</button>` : "";
    box.innerHTML = head + go + `<div role="status" aria-live="polite">${body}</div>`;
    const cg = box.querySelector("#cartgo"); if (cg) cg.onclick = async () => {
      if (S.opening) return;
      S.opening = true; cg.disabled = true;
      try { await CartPunt.openMany(todo); } finally { S.opening = false; render(); }
    };
    box.querySelector("#cartforget").onclick = () => CartPunt.forget(); box.querySelector("#cartrefresh").onclick = () => CartPunt.rescan();
    const g = box.querySelector("#cartgrant"); if (g) g.onclick = () => CartPunt.grant();
    box.querySelectorAll(".cprow, .cpone").forEach(b => { b.onclick = () => CartPunt.open(S.items[+b.dataset.i]); });
  }
  if (typeof document !== "undefined") {
    const up = () => { if (!down) return; down = false; if (late) render(); };
    document.addEventListener("pointerdown", e => { const t = /** @type {any} */ (e.target); down = !!(t && t.closest && t.closest("#cartbody")); }, true);
    document.addEventListener("pointerup", up, true);
    document.addEventListener("pointercancel", up, true);
    addEventListener("blur", up);
  }
  return { render };
})();

// opening one file: the only moment its bytes are read (through the handle, or through the native side in the desktop app)
const CartPuntApri = (() => {
  const { pairScans, S } = CartPP;
  async function fileOf(x) { return S.native ? S.native.fileOf(x) : x.h.getFile(); }
  // one or more items of the folder in ONE loading: a folder of several multi-sample .wiff asks «Choose samples» once, not once per file
  async function openMany(items) {
    const T = (k, p) => I18N.t(k, p), batch = [], took = [];
    for (const x of items) {
      try {
        if (riscaldaDi()) await riscaldaDi().claim(x.path);       // a warm-up of this very file under way finishes first; one waiting for its turn is dropped
        if (x.bundle) { await (S.native ? CartCarica.give(await S.native.filesOf(x), "data") : CartCarica.fromHandle(x.h, x.dir)); S.opened.add(x.path); }      // folder dataset: the drop path (walk + load) reads it; the desktop app gives the stubs of its files
        else {
          batch.push(CartCarica.setDir(await fileOf(x), x.dir));
          for (const sc of pairScans(S.items, x)) batch.push(CartCarica.setDir(await fileOf(sc), x.dir));
          took.push(x);
        }
      } catch (e_) { const e = /** @type {Lanciato} */ (e_); CartCarica.note(T("cartp.error", { name: x.name, message: String(e.message || e) })); }
    }
    if (batch.length) {
      try { await upload(batch, "data"); took.forEach(x => S.opened.add(x.path)); }
      catch (e_) { const e = /** @type {Lanciato} */ (e_); CartCarica.note(T("cartp.error", { name: took.map(x => x.name).join(", "), message: String(e.message || e) })); }
    }
    CartPuntVista.render();
  }
  const open = x => openMany([x]);

  // the mzML of the folder are prepared in the background once the list is shown and the access is granted (riscalda.js, loaded here on first use)
  function warm() {
    if (window.MZLAB_PHONE || !(S.native || S.perm === "granted") || !S.items.length) return;
    const items = CartPP.visible(S.items).filter(x => x.kind === "data" && /\.mzml$/i.test(x.name)).map(x => ({ key: x.path, name: x.name, size: (S.stats.get(x.path) || {}).size, get: () => fileOf(x) }));
    if (items.length && typeof loadScript === "function") loadScript("m:riscalda.js").then(() => riscaldaDi().offer(items)).then(() => { const n = document.getElementById("cartinfo"); if (riscaldaDi().held() && n && !n.textContent) CartCarica.note(I18N.t("light.deferred")); }).catch(() => {});      // Light mode: one quiet line, never over another notice
  }
  return { open, openMany, warm };
})();

// permission and scan of the folder (the native side of the desktop app scans on its own)
const CartPuntScan = (() => {
  const { collect, sameList, S } = CartPP, render = () => CartPuntVista.render();
  async function perm(ask) {
    if (!S.handle) return "none";
    try {
      let p = await S.handle.queryPermission({ mode: "read" });
      if (p !== "granted" && ask) p = await S.handle.requestPermission({ mode: "read" });
      return p;
    } catch (e) { return "denied"; }
  }
  async function rescan() {
    if (S.native) { await S.native.rescan(); return CartPuntApri.warm(); }
    if (!S.handle || S.busy) return;
    S.busy = true;
    const gen = S.gen, h = S.handle, stale = () => gen !== S.gen;
    try {
      const p = await perm(false);
      if (stale()) return;
      S.perm = p;
      if (S.perm === "granted") {
        const items = (await collect(h)).sort((a, b) => a.path.localeCompare(b.path));
        if (stale()) return;
        const changed = !sameList(items, S.items); S.items = items;
        if (changed) render();
        await fillStats(items, gen);
      } else S.items = [];
    } catch (e) { if (!stale()) { S.items = []; S.perm = "denied"; } }
    finally {
      S.busy = false;
      // the folder changed while this scan ran: its result was dropped, scan the new one
      if (stale()) rescan(); else { render(); CartPuntApri.warm(); }
    }
  }
  // size and date of the files seen for the first time (getFile reads no content)
  // getFile in parallel batches (order kept), a redraw after every 25 files
  async function fillStats(items, gen) {
    const BATCH = 25, todo = items.filter(x => !S.stats.has(x.path));
    for (let i = 0; i < todo.length; i += BATCH) {
      const batch = todo.slice(i, i + BATCH);
      const got = await Promise.all(batch.map(x => (x.bundle ? CartPP.bundleStat(x.h).then(a => ({ size: a.size, lastModified: a.mtime })) : x.h.getFile().then(f => f)).then(f => ({ size: f.size, mtime: f.lastModified }), () => ({ size: 0, mtime: 0 }))));
      if (gen !== S.gen) return;
      batch.forEach((x, j) => S.stats.set(x.path, got[j]));
      if (batch.length === BATCH) render();
    }
  }
  return { perm, rescan };
})();

// state, permission, scan, follow and loading
const CartPunt = (() => {
  const { kindOf, collect, pairScans, visible, sameList, S, supported } = CartPP, { perm, rescan } = CartPuntScan, render = () => CartPuntVista.render();
  const KEY = "cartella.puntata", POLL = 20000;
  async function db() { const { lab } = await import("./qqq-db.js"); return lab(() => window.dispatchEvent(new Event("mzlab:db-blocked")))(); }
  const idb = (mode, f) => db().then(d => new Promise((ok, no) => { const r = f(d.transaction("kv", mode).objectStore("kv")); r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); }));
  const saved = () => idb("readonly", s => s.get(KEY)).catch(() => null);
  const keep = h => idb("readwrite", s => (h ? s.put(h, KEY) : s.delete(KEY))).catch(() => null);

  // ---- follow
  function follow() {
    stop();
    if (!S.handle || S.perm !== "granted") return;
    if (typeof FileSystemObserver === "function") {
      try { S.obs = new FileSystemObserver(() => { clearTimeout(S.deb); S.deb = setTimeout(rescan, 600); }); S.obs.observe(S.handle, { recursive: true }).catch(() => { S.obs = null; poll(); }); return; } catch (e) { S.obs = null; }
    }
    poll();
  }
  const poll = () => { S.timer = setInterval(() => { if (!document.hidden) rescan(); }, POLL); };
  function stop() { clearInterval(S.timer); clearTimeout(S.deb); if (S.obs) { try { S.obs.disconnect(); } catch (e) { /* gone */ } S.obs = null; } }

  async function start() {
    if (S.native === null && window.MZLAB_DESKTOP) await loadScript("cartella-puntata-desktop.js");   // the desktop side is not in the start-up list
    if (S.native === null) S.native = (typeof CartPuntDesk !== "undefined" && CartPuntDesk.available()) ? CartPuntDesk : false;
    if (S.native) { await S.native.start(S, render); render(); return CartPuntApri.warm(); }
    // the read can end after the user has chosen a folder (a slow start): the choice stays
    if (supported() && !S.gen) { const h = await saved(); if (h && !S.gen) { S.handle = h; S.name = h.name; await rescan(); follow(); } }
    render();
  }
  async function choose() {
    if (S.native) return S.native.choose();
    try {
      const h = await /** @type {any} */ (window).showDirectoryPicker({ id: "mzlab-dati", startIn: "desktop", mode: "read" });
      S.gen++; S.handle = h; S.name = h.name; S.items = []; S.stats.clear(); S.opened.clear(); await keep(h); await rescan(); follow();
    } catch (e) { /* cancelled */ }
  }
  async function forget() { stop(); S.gen++; if (riscaldaDi()) riscaldaDi().stop(); if (S.native) await S.native.forget(); S.handle = null; S.name = ""; S.items = []; S.perm = "none"; S.stats.clear(); S.opened.clear(); await keep(null); render(); }
  async function grant() { S.perm = await perm(true); if (S.perm === "granted") { await rescan(); follow(); } else render(); }

  if (typeof document !== "undefined") {
    if (document.readyState === "complete") setTimeout(() => CartPunt.start(), 0); else addEventListener("load", () => CartPunt.start(), { once: true });      // the load event can come before this script (carica.js, slices)
    document.addEventListener("visibilitychange", () => { if (!document.hidden && S.handle) rescan(); });
    addEventListener("focus", () => { if (S.handle && !S.obs) rescan(); });
  }
  return { kindOf, collect, pairScans, visible, sameList, state: S, start, choose, forget, rescan, grant, render, open: CartPuntApri.open, openMany: CartPuntApri.openMany };
})();
if (typeof module !== "undefined") module.exports = CartPunt;
