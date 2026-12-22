// @ts-check
// XICs asked while the first file of a loading is still being indexed (docs/agenti/xic-before-index.md): the «XIC m/z» field in the header of the provisional TIC panel
// (tic-provvisorio.js; m/z, formulas or names split by «;») or a click on a peak of the early spectrum opens an XIC panel under it, every ion read in one pass straight from
// the scans of the maker's file (worker op "natxic": xic-nativo.js on the site, nat_xic.rs in the app).
// The trace fills from the left as the scans are read; its numbers are the ones the index gives, so when the file opens the panel becomes a plain XIC panel of the file
// (same object, canvas and zoom, an explicit window in Da) and nothing moves. A file that is not a maker's sample has no field: its XIC comes with the index.
const W = /** @type {any} */ (window);
const T = (/** @type {string} */ k, /** @type {any} */ p) => I18N.t(k, p);
const rb = () => W.MZLAB_RUST;
/** ms between two questions to the worker while the trace is being read */
const EVERY = 120;

// the window of a typed m/z: the unit window of every XIC (xicWin) for a nominal mass, the ppm of «Display options» around a value typed with decimals
function windowOf(/** @type {string} */ text) {
  const v = CAMPI.num(text);
  if (v == null || !isFinite(v) || v <= 0) return null;
  if (!/[.,]\d{2,}/.test(text)) { const [a, b] = xicWin(v, false); return { mz: rh((a + b) / 2, 2), tol: rh((b - a) / 2, 2), name: "" }; }
  const ppm = Math.min(50, Math.max(1, +UIP.hrPpm || 5)), mz = +v.toFixed(5);
  return { mz, tol: +(mz * ppm * 1e-6).toPrecision(4), name: "" };
}
/** Ions of one question at most, as the rows of «Extract ions». */
const MAXIONS = 10;
const ADDUCT = /\s*(\[M[^\]]*\]\d*[+-])\s*$/;
// one entry of the field: an m/z, or a formula or name with an optional adduct (default [M+H]+) as in «Extract ions» (xic-nomi.js), taken at its exact m/z with the ppm window
async function entryOf(/** @type {string} */ text) {
  const t = text.trim();
  if (/^[\d.,]+$/.test(t)) return windowOf(t);
  const m = t.match(ADDUCT), ad = m ? m[1] : "[M+H]+", body = m ? t.slice(0, m.index).trim() : t;
  await loadScript("xic-nomi.js");
  const r = await XICNOMI.row(body, ad, true);
  if (r.range) return { mz: rh((r.win[0] + r.win[1]) / 2, 5), tol: rh((r.win[1] - r.win[0]) / 2, 5), name: "" };
  const w = r.ex != null ? windowOf((+r.ex).toFixed(5)) : null;
  return w && { ...w, name: r.label };
}
/** the windows of the text of the field: entries split by «;», each an m/z, a formula or a name; null when one cannot be read */
async function windowsOf(/** @type {string} */ text) {
  const parts = text.split(";").map(x => x.trim()).filter(Boolean).slice(0, MAXIONS);
  if (!parts.length) return null;
  const ws = await Promise.all(parts.map(x => entryOf(x).catch(() => null)));
  return ws.every(Boolean) ? /** @type {{ mz: number, tol: number, name: string }[]} */ (ws) : null;
}
const label = (/** @type {{ mz: number, tol: number, name: string }} */ w) => (w.name ? w.name + " · " : "") + `m/z ${+(w.mz - w.tol).toFixed(5)}–${+(w.mz + w.tol).toFixed(5)}`;

// the tools of the XIC panel wait for the index, as those of the provisional TIC do; zoom and pan work on the canvas
function lock(/** @type {any} */ p, /** @type {boolean} */ on) {
  p.el.querySelectorAll(".tbs, .ctl, .ttl").forEach((/** @type {HTMLElement} */ e) => { e.inert = on; });
  p.el.classList.toggle("pre", on); if (on) p.el.setAttribute("aria-busy", "true"); else p.el.removeAttribute("aria-busy");
}

/** where the panels of tab `t` end */
const bottom = (/** @type {string} */ t) => E.panels.filter((/** @type {Pannello} */ q) => q.tab === t).reduce((/** @type {number} */ m, /** @type {Pannello} */ q) => Math.max(m, q.y + q.h), 0);

/** @typedef {{ mz: number, tol: number, name: string }} Win one ion: centre and half width in Da, the name it was typed as */
// the XIC panel of `wins` under the provisional panels, where the first layout keeps it, its tools locked and a status line in its header until the file opens
function panelUnder(/** @type {any} */ pre, /** @type {{ mz: number, tol: number, name: string }[]} */ wins, /** @type {() => any} */ series) {
  const traces = wins.map(w => ({ id: E.seq++, mz: w.mz, w: w.tol, label: label(w) }));
  const p = addPanel("xic", { tab: "pre", traces, x: 0, y: bottom(pre.tab) + pnlGap(), w: pre.w, h: pre.h, full: true, _pre: series });
  lock(p, true); fitHost();
  return p;
}
// the «XIC m/z» field, hidden until the file is known as a maker's sample; Enter asks `ask` and marks the field when an entry cannot be read
function field(/** @type {(text: string) => Promise<boolean>} */ ask) {
  const lab = document.createElement("label"); lab.hidden = true;
  lab.className = "pre-xic sm muted"; lab.title = T("load.xprov.title", {});
  const inp = document.createElement("input"), sp = document.createElement("span");
  sp.textContent = T("load.xprov.field", {}) + " "; inp.className = "mzf"; inp.style.width = "16ch"; inp.autocomplete = "off"; inp.enterKeyHint = "go"; inp.spellcheck = false; inp.setAttribute("autocapitalize", "none"); inp.setAttribute("autocorrect", "off");
  lab.append(sp, inp);
  const bad = (/** @type {boolean} */ on) => { inp.classList.toggle("bad", on); if (on) inp.setAttribute("aria-invalid", "true"); else inp.removeAttribute("aria-invalid"); };
  inp.addEventListener("input", () => bad(false));
  inp.addEventListener("keydown", e => { e.stopPropagation(); if (e.key === "Enter") ask(inp.value).then(ok => bad(!ok)); });
  return lab;
}

// the XIC panel becomes a plain panel of tab `t`, under the panels of the first layout; its traces are asked of the index
function settle(/** @type {any} */ p, /** @type {string} */ t) {
  lock(p, false); delete p.el.dataset.traceComplete;
  delete p._pre; p.tab = t;
  FRAME.next(() => {
    if (!E.panels.includes(p)) return;
    const last = E.panels.filter((/** @type {Pannello} */ q) => q !== p && q.tab === t).reduce((/** @type {any} */ a, /** @type {Pannello} */ q) => (!a || q.y + q.h > a.y + a.h ? q : a), null);
    if (last) { p.y = last.y + last.h + pnlGap(); p.w = hostWidth(); }
    apply(p); ctl(p); relayout(); fitHost(); draw(p);
  });
}

/** @param {{ pre: () => any, name: () => string }} host the provisional TIC panel and the name of its file */
export function createXicProv(host) {
  /** @type {any} */ let xp = null;       // the XIC panel while it waits for the index
  /** @type {{ name: string, wins: Win[], traces: { rt: Float64Array | number[], y: Float64Array | number[] }[], done: boolean, read: number, total: number } | null} */ let cur = null;
  let timer = 0, waiting = 0, asking = 0;
  // one series per ion, in the colours an XIC panel gives its traces
  function series() {
    const c = /** @type {NonNullable<typeof cur>} */ (cur);
    if (typeof setPal === "function") setPal(UIP.pal);
    return c.wins.map((w, i) => ({ x: c.traces[i]?.rt || [], y: c.traces[i]?.y || [], color: PAL[i % PAL.length], dash: [], name: noExt(c.name), k: 0, key: `x|0|${w.mz}`, ion: label(w), provvisorio: true }));
  }
  function mark() {
    if (xp && cur) xp.el.dataset.traceComplete = String(cur.done);
  }
  async function poll() {
    timer = 0;
    const c = cur, b = rb();
    if (!c || !xp || !b || !b.nativeXic) return;
    let r = null;
    try { r = await b.nativeXic(c.name, c.wins.map(w => [w.mz, w.tol]), 1, 0); } catch (e) { if (cur === c && xp) xp.rd.textContent = String(/** @type {any} */ (e)?.message || e); return; }
    if (cur !== c || !xp) return;
    if (!r) return;                                           // the index answers from now on: the first layout of the file takes the panel
    Object.assign(c, r); mark(); draw(xp);
    if (!c.done) timer = W.setTimeout(poll, EVERY);
  }
  /** the XICs of `wins` for the file of the provisional TIC, all read in one pass: a panel under it, or a new panel in its place */
  function open(/** @type {Win[]} */ wins) {
    const pre = host.pre();
    if (!pre || !wins.length) return false;
    clearTimeout(timer);
    cur = { name: host.name(), wins, traces: [], done: false, read: 0, total: 0 };
    const old = xp; xp = null;
    if (old && E.panels.includes(old)) closePanel(old);      // other ions: a new panel in its place (the fields of a panel are changed only by their own commands)
    xp = panelUnder(pre, wins, series); xp.el.scrollIntoView({ block: "nearest" });
    mark(); draw(xp); poll();
    return true;
  }
  /** the XICs of `text` (m/z, formulas or names split by «;») for the file of the provisional TIC; false when an entry cannot be read */
  async function ask(/** @type {string} */ text) {
    const mine = ++asking, wins = await windowsOf(text);
    if (mine !== asking) return true;
    return !!wins && open(wins);
  }
  /** one more ion, `mz` as read on the early spectrum (a click on a peak): added to the XICs asked so far, or the first of them */
  function add(/** @type {number} */ mz) {
    const w = windowOf(mz.toFixed(5));
    if (!w) return false;
    const was = cur && xp && E.panels.includes(xp) ? cur.wins : [];
    if (was.some(x => Math.abs(x.mz - w.mz) <= x.tol)) return true;
    return open([...was, w].slice(-MAXIONS));
  }
  /** the «XIC m/z» field in the header of the provisional TIC panel `pre`, hidden until the file is known as a maker's sample (`sync`) */
  function wire(/** @type {any} */ pre) {
    const b = rb();
    if (!pre || !b || !b.nativeXic || !b.isNative) return;
    pre.el.querySelector(".ctl").after(field(ask)); sync();
  }
  /** the field shows once the file is known as a maker's sample (the page marks it when its members are copied): looked at on every step of the loading and, between steps, a few times a second */
  function sync() {
    const pre = host.pre(), lab = pre && pre.el.querySelector(".pre-xic"), b = rb();
    clearTimeout(waiting);
    if (!lab || !lab.hidden || !b) return;
    if (b.isNative(host.name())) lab.hidden = false; else waiting = W.setTimeout(sync, 200);
  }
  /** the file opened in the provisional TIC panel: the XIC panel becomes a panel of its tab `t`, under the panels of the first layout; its trace is asked of the index */
  function adopt(/** @type {string} */ t) {
    const p = xp; clearTimeout(timer); xp = null; cur = null;
    if (!p || !E.panels.includes(p)) return;
    settle(p, t);
  }
  function drop() {
    const p = xp; clearTimeout(timer); xp = null; cur = null;
    if (p && E.panels.includes(p)) closePanel(p);
  }
  function detail() {
    if (!xp || !cur) return "";
    if (cur.done) return T("load.xprov.done", {});
    return cur.total > 0 ? T("load.xprov.reading", { pc: I18N.fix(Math.min(99, 100 * cur.read / cur.total), 0) }) : "";
  }
  return { detail, wire, sync, ask, add, adopt, drop, panel: () => xp };
}
