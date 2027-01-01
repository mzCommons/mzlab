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

const folderFileKind = (() => {
  // Same registry as folder_cmd.rs: spectra saved as text (docs/agenti/peak-text.md) lie beside their run and are no runs. The page inflates mzXML.gz before handing it to the reader.
  /** @type {Record<string, {ext: string[]}>} */
  const families = typeof window !== "undefined" && window.LETTORI_FAM || {};
  const runs = new Set([".mzml", ".wiff", ".raw", ".mzxml.gz"]);
  for (const { ext } of Object.values(families)) for (const e of ext) {
    if (![".d", ".meth", ".wiff.scan", ".ibd", ".mgf", ".ms1", ".ms2", ".dta", ".pkl", ".xy", ".txt"].includes(e)) runs.add(e);
  }
  /** @type {[string, RegExp][]} */
  const TIPI = [["method", /\.(dam|exp|lcm)$/i], ["library", /\.(msp|msl|mgf|mzlib|jsonl|ndjson)$/i], ["table", /\.(csv|tsv)$/i]];
  return name => {
    const lower = name.toLowerCase();
    for (const suffix of runs) if (lower.endsWith(suffix)) return "data";
    for (const [t, re] of TIPI) if (re.test(name)) return t;
    return null;
  };
})();

const CartPP = (() => {
  const KEY = "cartella.puntata", MAXD = 3, CAP = 3000, POLL = 20000;
  const HIDDEN = n => n[0] === "." || n === "__MACOSX";
  const kindOf = folderFileKind;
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
    const own = has(l, /^((data|msd1)\.ms|analysis\.(tdf|tsf|baf|yep)|storage\.mcf_idx|integrated\.index|_func(\d+\.dat|tns\.inf))$/i) || (acq && has(await subs(acq.e), /^msscan\.bin$/i));
    if (/\.d$/i.test(name) && name.length > 2 && (own || l.filter(x => /^[^.].*\.(d|raw|cdf|mzx?ml|wiff|lcd)$/i.test(x.n)).length < 2)) return "d";
    if (has(l, /^_func(\d+\.dat|tns\.inf)$/i)) return "waters-raw";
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
    if (!depth && /\.(d|raw)$/i.test(h.name)) {
      const bundle = await bundleOf(h.name, h);
      if (bundle) return [{ path: ".", name: h.name, dir: "", kind: "data", bundle, h }];
    }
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

  /** @type {{ handle: any, name: string, perm: string, items: any[], opened: Set<any>, hidden: Set<string>, stats: Map<any, any>, busy: boolean, gen: number, opening: boolean, obs: any, timer: any, native: any, deb?: any }} */
  // `gen` changes with the folder (choose, forget): a scan that started on the old one drops its result; `opening` is "Load all" running
  const S = { handle: null, name: "", perm: "none", items: [], opened: new Set(), hidden: new Set(), stats: new Map(), busy: false, gen: 0, opening: false, obs: null, timer: 0, native: null };
  const supported = () => typeof window !== "undefined" && !!window.CAPACITA && CAPACITA.ha("cartellaLocale") && !!/** @type {any} */ (window).showDirectoryPicker;
  return { kindOf, collect, pairScans, visible, sameList, listName, bundleStat, S, supported };
})();

// the markup of the list: rows and one group per subfolder
const CartPuntRighe = (() => {
  const { visible, listName, S } = CartPP;
  const loadedNames = () => new Set((typeof ST !== "undefined" && ST.files || []).map(f => f.name.toLowerCase()));
  // a file counts as loaded by its name only when no other file of the folder has that name (pos/qc.mzML and neg/qc.mzML are told apart by path)
  const sameNames = () => { const m = new Map(); for (const x of S.items) { const k = listName(x); m.set(k, (m.get(k) || 0) + 1); } return m; };
  const loadedTest = () => { const names = loadedNames(), same = sameNames(); return x => S.opened.has(x.path) || (names.has(listName(x)) && same.get(listName(x)) === 1); };
  const esc = s => String(s).replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  const icon = d => `<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${d}"/></svg>`;
  const CROSS = "M6 6l12 12M18 6L6 18", AGAIN = "M20 11a8 8 0 1 0-2.3 6.7M20 4v7h-7";
  const iconBtn = (cls, d, tip, label, extra = "") => `<button type="button" class="cpicon ${cls}"${extra} title="${esc(tip)}" aria-label="${esc(label)}">${icon(d)}</button>`;
  // C2 before C10
  const order = new Intl.Collator("en", { numeric: true });
  const sizeOf = x => (S.stats.get(x.path) || {}).size || 0;
  const bytes = n => (n && typeof sz === "function" ? sz(n) : "");
  // the rows of the list: what the folder holds, without what the user removed from it
  const shown = () => visible(S.items).filter(x => !S.hidden.has(x.path));
  function rowHtml(x, i, done) {
    const T = (k, p) => I18N.t(k, p), tip = T(done ? "cartp.loaded" : "cartp.row.tip");
    const mark = done ? `<span class="cpok" role="img" aria-label="${esc(T("cartp.loaded"))}">${icon("M5 12l5 5L19 7")}</span>` : "";
    return `<li class="cpli"><button type="button" class="cprow${done ? " done" : ""}" data-i="${i}" title="${esc(tip)}">${mark}<span class="cpn">${esc(x.name)}</span><span class="cpm">${esc(bytes(sizeOf(x)))}</span></button>${iconBtn("cpx", CROSS, T("cartp.remove.tip"), T("cartp.remove.aria", { name: x.name }), ` data-i="${i}"`)}</li>`;
  }
  // one block per subfolder: its path is written once, with the buttons that act on all its files
  function groupHtml(g, k, idx, isLoaded) {
    const T = (k_, p) => I18N.t(k_, p), name = g.dir.replace(/\/$/, ""), todo = g.items.some(x => x.kind === "data" && !isLoaded(x));
    const head = !g.dir ? "" : `<div class="cpgroup"><h4>${esc(name)}</h4>${todo ? `<button type="button" class="sec sm cpload" data-g="${k}" aria-label="${esc(T("cartp.group.load.aria", { name }))}">${T("cartp.group.load")}</button>` : ""}${iconBtn("cpgx", CROSS, T("cartp.group.remove.aria", { name }), T("cartp.group.remove.aria", { name }), ` data-g="${k}"`)}</div>`;
    return `${head}<ul class="cplist">${g.items.map(x => rowHtml(x, idx.get(x), isLoaded(x))).join("")}</ul>`;
  }
  function groupsOf(data) {
    const out = /** @type {{ dir: string, items: any[] }[]} */ ([]);
    for (const x of [...data].sort((a, b) => order.compare(a.dir, b.dir) || order.compare(a.name, b.name))) {
      if (!out.length || out[out.length - 1].dir !== x.dir) out.push({ dir: x.dir, items: [] });
      out[out.length - 1].items.push(x);
    }
    return out;
  }
  return { esc, iconBtn, CROSS, AGAIN, loadedTest, sizeOf, bytes, shown, groupHtml, groupsOf };
})();

// the list in the page: header, messages and buttons (they call CartPunt when they are pressed)
const CartPuntVista = (() => {
  const { visible, S, supported } = CartPP, { esc, iconBtn, CROSS, AGAIN, loadedTest, sizeOf, bytes, shown, groupHtml, groupsOf } = CartPuntRighe;
  // a click whose pointer-down and pointer-up straddle a redraw is lost: no redraw while the pointer is down on the list
  let down = false, late = false, wait = 0;
  // the rescan redraws every 20 s: the page is touched only when the list says something else, and then the focus goes back where it was
  let drawn = "", had = /** @type {any[]} */ ([]);
  function put(/** @type {HTMLElement} */ box, /** @type {string} */ html) {
    const items = had, a = /** @type {any} */ (box.contains(document.activeElement) ? document.activeElement : null);
    had = S.items;
    if (html === drawn && box.firstChild) return;
    drawn = box.innerHTML = html;
    if (!a) return;
    const { i, g } = a.dataset, at = i === undefined ? -1 : S.items.findIndex(x => x.path === items[+i]?.path), kind = a.matches(".cprow") ? ".cprow" : `.${a.classList[a.classList.length - 1]}`;
    const next = /** @type {any} */ (a.id ? box.querySelector(`#${a.id}`) : i !== undefined ? box.querySelector(`${kind}[data-i="${at}"]`) : box.querySelector(`${kind}[data-g="${g}"]`));
    if (next) next.focus({ preventScroll: true });
  }
  // after a removal the keyboard stays where it was: on the row that took the place of the removed one
  function remove(box, items, at) {
    CartPunt.hide(items);
    const left = box.querySelectorAll(".cprow");
    const next = /** @type {any} */ (left[Math.min(at, left.length - 1)] || box.querySelector("#cartrestore"));
    if (next) next.focus();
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
    // the visible list, the index of each item and the loaded files are computed once per redraw
    const ready = nat || S.perm === "granted", vis = shown(), idx = new Map(S.items.map((x, i) => [x, i])), isLoaded = loadedTest();
    const data = vis.filter(x => x.kind === "data" || x.kind === "scan"), groups = groupsOf(data);
    const todo = groups.flatMap(g => g.items).filter(x => x.kind === "data" && !isLoaded(x));
    const gone = ready ? visible(S.items).filter(x => S.hidden.has(x.path) && (x.kind === "data" || x.kind === "scan")).length : 0;
    const total = bytes(todo.reduce((n, x) => n + sizeOf(x), 0)), off = S.opening ? " disabled" : "";
    const head = `<div class="cphead"><b>${esc(S.name)}</b>${ready && data.length ? `<span class="muted">${T("cartp.count", { n: data.length })}</span>` : ""}`
      + (ready && todo.length ? `<button type="button" class="go sm" id="cartgo"${off}>${total ? T("cartp.all.size", { size: total }) : T("cartp.all")}</button>` : "")
      + iconBtn("", AGAIN, T("cartp.refresh"), T("cartp.refresh"), ` id="cartrefresh"`) + iconBtn("", CROSS, T("cartp.forget"), T("cartp.forget"), ` id="cartforget"`) + "</div>";
    let body;
    if (!ready) body = `${S.perm === "denied" ? `<p class="sm">${T("cartp.denied", { name: esc(S.name) })}</p>` : ""}<button type="button" class="go" id="cartgrant">${T("cartp.grant.btn")}</button>`;
    else {
      body = data.length ? groups.map((g, k) => groupHtml(g, k, idx, isLoaded)).join("") : gone ? "" : `<p class="sm muted">${T("cartp.empty")}</p>`;
      if (gone) body += `<p class="sm muted">${T("cartp.removed", { n: gone })} <button type="button" class="sec sm" id="cartrestore">${T("cartp.restore")}</button></p>`;
    }
    put(box, head + `<div role="status" aria-live="polite">${body}</div>`);
    const openAll = async (/** @type {any[]} */ items, /** @type {any} */ b) => {
      if (S.opening) return;
      S.opening = true; b.disabled = true;
      try { await CartPunt.openMany(items); } finally { S.opening = false; b.disabled = false; render(); }
    };
    const on = (sel, f) => box.querySelectorAll(sel).forEach(b => { b.onclick = () => f(b); });
    const one = (sel, f) => { const b = box.querySelector(sel); if (b) b.onclick = () => f(b); };
    one("#cartgo", b => openAll(todo, b));
    on(".cpload", b => openAll(groups[+b.dataset.g].items.filter(x => x.kind === "data" && !isLoaded(x)), b));
    one("#cartforget", () => CartPunt.forget()); one("#cartrefresh", () => CartPunt.rescan()); one("#cartgrant", () => CartPunt.grant());
    one("#cartrestore", () => CartPunt.restore());
    on(".cprow", b => CartPunt.open(S.items[+b.dataset.i]));
    const rows = [...box.querySelectorAll(".cprow")];
    on(".cpx", b => remove(box, [S.items[+b.dataset.i]], rows.findIndex(r => r.dataset.i === b.dataset.i)));
    on(".cpgx", b => { const g = groups[+b.dataset.g]; remove(box, g.items, rows.findIndex(r => r.dataset.i === String(idx.get(g.items[0])))); });
    rows.forEach((b, at) => { b.onkeydown = e => { if (e.key === "Delete" || e.key === "Backspace") { e.preventDefault(); remove(box, [S.items[+b.dataset.i]], at); } }; });
  }
  if (typeof document !== "undefined") {
    const up = () => { clearTimeout(wait); down = false; if (late) render(); };
    document.addEventListener("pointerdown", e => { clearTimeout(wait); const t = /** @type {any} */ (e.target); down = !!(t && t.closest && t.closest("#cartbody")); if (!down && late) render(); }, true);
    // the click comes after the pointerup (for a touch in a later task) and a redraw before it would lose it: the click itself frees the list, the timer is for a press that ends with no click
    document.addEventListener("pointerup", () => { if (down) wait = setTimeout(up, 100); }, true);
    document.addEventListener("click", () => { clearTimeout(wait); down = false; if (late) setTimeout(() => { if (late) render(); }, 0); }, true);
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
    const items = CartPP.visible(S.items).filter(x => x.kind === "data" && !S.hidden.has(x.path) && /\.mzml$/i.test(x.name)).map(x => ({ key: x.path, name: x.name, size: (S.stats.get(x.path) || {}).size, get: () => fileOf(x) }));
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
  /** @type {Promise<() => Promise<IDBDatabase>> | null} */ let opener = null;
  // one connection for the page; a write is committed at once: a reload right after a click must not lose it
  const db = async () => (await (opener ||= import("./qqq-db.js").then(m => m.lab(() => window.dispatchEvent(new Event("mzlab:db-blocked"))), e => { opener = null; throw e; })))();
  const idb = (mode, f) => db().then(d => new Promise((ok, no) => { const t = d.transaction("kv", mode), r = f(t.objectStore("kv")); r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); if (mode === "readwrite") t.commit(); }));
  const saved = () => idb("readonly", s => s.get(KEY)).catch(() => null);
  const keep = h => idb("readwrite", s => (h ? s.put(h, KEY) : s.delete(KEY))).catch(() => null);

  // ---- files removed from the list (never from the disk), kept for this folder until it is closed or another one is chosen
  const GONE = "cartella.puntata.removed";
  const keepGone = () => idb("readwrite", s => (S.hidden.size ? s.put({ name: S.name, paths: [...S.hidden] }, GONE) : s.delete(GONE))).catch(() => null);
  async function readGone() {
    const g = await idb("readonly", s => s.get(GONE)).catch(() => null);
    if (g && g.name === S.name) for (const p of g.paths) S.hidden.add(p);
  }
  function hide(items) {
    for (const x of items) S.hidden.add(x.path);
    if (riscaldaDi()) riscaldaDi().stop();
    keepGone(); render();
  }
  function restore() { S.hidden.clear(); keepGone(); render(); }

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
    if (S.native) { await S.native.start(S, render); await readGone(); render(); return CartPuntApri.warm(); }
    // the read can end after the user has chosen a folder (a slow start): the choice stays
    if (supported() && !S.gen) { const h = await saved(); if (h && !S.gen) { S.handle = h; S.name = h.name; await readGone(); await rescan(); follow(); } }
    render();
  }
  async function choose() {
    if (S.native) { if (await S.native.choose()) { S.hidden.clear(); await keepGone(); render(); } return; }
    try {
      const h = await /** @type {any} */ (window).showDirectoryPicker({ id: "mzlab-dati", startIn: "desktop", mode: "read" });
      S.gen++; S.handle = h; S.name = h.name; S.items = []; S.stats.clear(); S.opened.clear(); S.hidden.clear(); await keepGone(); await keep(h); await rescan(); follow();
    } catch (e) { /* cancelled */ }
  }
  async function forget() { stop(); S.gen++; if (riscaldaDi()) riscaldaDi().stop(); if (S.native) await S.native.forget(); S.handle = null; S.name = ""; S.items = []; S.perm = "none"; S.stats.clear(); S.opened.clear(); S.hidden.clear(); await keepGone(); await keep(null); render(); }
  async function grant() { S.perm = await perm(true); if (S.perm === "granted") { await rescan(); follow(); } else render(); }

  if (typeof document !== "undefined") {
    if (document.readyState === "complete") setTimeout(() => CartPunt.start(), 0); else addEventListener("load", () => CartPunt.start(), { once: true });      // the load event can come before this script (carica.js, slices)
    document.addEventListener("visibilitychange", () => { if (!document.hidden && S.handle) rescan(); });
    addEventListener("focus", () => { if (S.handle && !S.obs) rescan(); });
  }
  return { kindOf, collect, pairScans, visible, sameList, state: S, start, choose, forget, rescan, grant, render, hide, restore, open: CartPuntApri.open, openMany: CartPuntApri.openMany };
})();
if (typeof module !== "undefined") module.exports = CartPunt;
