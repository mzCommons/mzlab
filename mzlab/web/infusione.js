// @ts-strict
"use strict";
// MSn infusion (kind "infusion"): the precursor tree of the file (/api/msn_tree, built in Rust from the index), the nodes as scan filters of the cells
// of the bench (filt = "msn:<id>", with mtol/mce of the tree options added to every request by qs()), the Mean | Sum switch (mode=sum) and the
// right-click entries of a peak (infusione-menu.js). Classic script, loaded before banco.js; the tree panel is in infusione-albero.js.
const INF = (() => {
  /** Options of the tree: tolerance of the precursors ("nom" | "0.01" | "10ppm"), energies separate or merged, mean or sum, deepest level shown (0 = all). */
  const O = { tol: "nom", ce: true, sum: false, lv: 0 };
  /** an infusion with product ions: the one that has a tree (a file of MS1 scans only has none) */
  const isInf = (/** @type {any} */ f) => !!f && !f.gone && f.kind === "infusion" && !(f.max_level < 2);
  const any = () => E.files.some(isInf);
  const treeUrl = (/** @type {number} */ k, /** @type {string} */ tol, /** @type {boolean} */ ce) => `api/msn_tree?k=${k}&tol=${tol}&ce=${ce ? 1 : 0}`;
  const treeFor = (/** @type {number} */ k, /** @type {string} */ tol, /** @type {boolean} */ ce) => memo(`msn|${k}|${tol}|${ce}`, () => J(treeUrl(k, tol, ce)));
  /** The tree of a file for the options in force. @returns {Promise<any>} */
  const tree = (/** @type {number} */ k) => treeFor(k, O.tol, O.ce);
  /** The same where only text fits (the options of a list): superscript digits. */
  const msTxt = (/** @type {number | string} */ l) => "MS" + String(l).replace(/\d/g, d => "⁰¹²³⁴⁵⁶⁷⁸⁹"[+d]);
  const prec = (/** @type {any} */ n) => `${+n.precursor.toFixed(4)}`;
  /** Nodes of a tree in the order of the display (depth first), each with its depth and the path of precursors from the survey. */
  function rows(/** @type {any} */ j) {
    /** @type {Map<string | null, any[]>} */
    const kids = new Map();
    j.nodes.forEach((/** @type {any} */ n) => { const l = kids.get(n.parent) || []; l.push(n); kids.set(n.parent, l); });
    /** @type {any[]} */
    const out = [];
    const walk = (/** @type {string | null} */ id, /** @type {number} */ depth, /** @type {string[]} */ path) => (kids.get(id) || []).forEach(n => {
      const p = [...path, prec(n)];
      out.push({ n, depth, path: p.join(" → ") });
      walk(n.id, depth + 1, p);
    });
    walk(null, 1, []);
    return out;
  }
  /** The nodes as the entries of the scan-filter menu of a cell: [{key, level, n, label, msn}] (the survey is the empty choice of the menu). */
  async function groups(/** @type {number} */ k) {
    const j = await tree(k);
    return rows(j).map(r => ({ key: "msn:" + r.n.id, level: r.n.level, n: r.n.n, label: `${msTxt(r.n.level)} ${r.path}${r.n.ce != null ? ` · CE ${+(+r.n.ce).toFixed(2)}` : ""}`, msn: r.n }));
  }
  /** Adds the grouping (and the sum) of the tree to a request that names a node: the one place that knows the options. */
  const qs = (/** @type {string} */ url) => {
    if (!/msn(:|%3A)/i.test(url)) return url;
    let u = url + `&mtol=${O.tol}&mce=${O.ce ? 1 : 0}`;
    if (O.sum && /^(\.\/)?api\/(spectrum|spectra|scanavg)\b/.test(u)) u += "&mode=sum";
    return u;
  };
  const node = (/** @type {any} */ j, /** @type {string | null | undefined} */ filt) => (filt && filt.startsWith("msn:") ? j.nodes.find((/** @type {any} */ n) => "msn:" + n.id === filt) || null : null);
  const richest = (/** @type {any} */ j) => j.nodes.reduce((/** @type {any} */ b, /** @type {any} */ n) => (!b || n.n > b.n ? n : b), null);
  /** The chromatogram cell and the spectrum cells that go with a cell. */
  function cells(/** @type {any} */ p) {
    const c = p.type === "chrom" ? p : E.panels.find(q => q.id === (p.link ?? p.src)) || null;
    return { c, specs: c ? E.panels.filter(q => q.type === "spec" && q.link === c.id) : [p] };
  }
  /** Chooses a node for the cell and its companions: the filter, the time window of the whole node on the spectrum (a window dragged on the TIC wins afterwards). */
  async function pick(/** @type {any} */ p, /** @type {string} */ id) {
    const f = E.files[p.k ?? cells(p).specs[0]?.k ?? E.cur];
    if (!isInf(f)) return;
    const gs = await groups(f.k), g = gs.find(x => x.key === "msn:" + id), n = g && g.msn;
    if (!n) return;
    BANCO.setFilter(p, g.key, gs);
    const { c } = cells(p), pad = 1e-4;
    if (c && c.cur == null) c.cur = (n.rt0 + n.rt1) / 2;
    if (c) pushLinked(c, n.rt0 - pad, n.rt1 + pad, f.k, false);
    E.panels.filter(q => q.type === "spec" && q.filt === g.key && q.link == null).forEach(q => { q.r0 = n.rt0 - pad; q.r1 = n.rt1 + pad; q.k = f.k; draw(q); });
  }
  /** Starting layout of the infusion tab: the TIC of the richest node and its spectrum; without product ions, the mean spectrum of the whole file. */
  async function layout(/** @type {any} */ c, /** @type {any} */ sp, /** @type {any} */ f) {
    if (!isInf(f)) { c.cur = (f.rt_min + f.rt_max) / 2; pushLinked(c, f.rt_min - 1e-4, f.rt_max + 1e-4, f.k, false); return; }
    try { const j = await tree(f.k), n = richest(j); if (n) { await pick(c, n.id); if (window.BANCO) BANCO.renderInfo(); } } catch (e) { console.info("INF layout", e); }
  }
  function reset() {
    for (const k of [...CACHE.keys()]) if (!k.startsWith("msn|")) CACHE.delete(k);       // the trees are kept: they do not change with the cells if (typeof SC !== "undefined") { SC.m.clear(); SC.n.clear(); }
    E.panels.forEach(p => { if (p.filt && p.filt.startsWith("msn:")) { p.filt = null; p.flv = null; } });
  }
  const state = () => (any() ? { ...O } : undefined);
  const restore = (/** @type {any} */ s) => { if (s && typeof s === "object") Object.assign(O, { tol: String(s.tol || "nom"), ce: s.ce !== false, sum: !!s.sum, lv: +s.lv || 0 }); };
  return { O, isInf, any, tree, rows, groups, qs, node, richest, cells, pick, layout, reset, treeFor, state, restore, prec, msTxt };
})();
window.INF = INF;
