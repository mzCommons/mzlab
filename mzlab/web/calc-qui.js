// @ts-check
// @ts-strict
"use strict";
// «What can this number be?» (block under the m/z calculator, the Adducts panel and the Neutral losses panel): the choices (tolerance, polarity; the
// resolution is never chosen: it comes from the open files, or from the number itself when none is open) and the groups of candidates for ONE number or formula. Pure functions of (argument, options, dependencies), also
// run by node in tests/test_calc_qui.py; the page parts are calc-qui-html.js (markup) and calc-qui-ui.js (the three places that show it).
// Candidates only: at unit resolution a match is a coincidence to check, never an identification.

// What the reader (calcola.js, read/1) said about each text of a field; the page reads first (`read`), then the lines that draw take the answer (`arg`)
const CQREAD = (() => {
  const C = typeof calcRead === "function" ? { calcRead } : require("./calcola.js");
  const seen = /** @type {Map<string, CqArg>} */ (new Map());
  const none = (/** @type {string} */ t) => ({ kind: /** @type {"none"} */ ("none"), v: NaN, text: t });
  const slot = (/** @type {string} */ t, /** @type {number} */ ans) => ans + "\u0000" + t;
  /** Reads the text of a field (the answer is kept for `arg`). @param {string} text @param {number} ans @returns {Promise<CqArg>} */
  async function read(text, ans) {
    const t = String(text || "").trim();
    if (!t) return none("");
    const k = slot(t, ans), had = seen.get(k);
    if (had) return had;
    const query = (typeof MOLUI === "undefined" ? require("./molui.js") : MOLUI).formulaInput(t);
    const r = await C.calcRead(query, ans);
    const a = r.kind === "formula" ? { kind: /** @type {"formula"} */ ("formula"), v: NaN, text: query }
      : r.kind === "expr" && r.v != null && isFinite(r.v) ? { kind: /** @type {"num"} */ ("num"), v: r.v, text: t } : { ...none(t), err: r.err };
    if (r.kind === "none") return a;                                                       // the reader is not there: ask again next time
    if (seen.size > 200) seen.clear();
    seen.set(k, a);
    return a;
  }
  /** What the field holds: a number (typed, or the RESULT of an operation), a formula, or nothing. Needs `read` of the same text first; before it, nothing.
   * @param {string} text @param {number} ans  @returns {CqArg} */
  function arg(text, ans) {
    const t = String(text || "").trim();
    return (t && seen.get(slot(t, ans))) || none(t);
  }
  return { read, arg };
})();

const CALCQUI = (() => {
  const HR_FLOOR = 0.003;                                   // Da: the narrowest window for a mass DIFFERENCE in high resolution (as the Neutral losses table always had)
  const LIMIT = 6;                                          // rows shown per group before «show all»
  const num = (/** @type {unknown} */ s) => parseFloat(String(s == null ? "" : s).trim().replace(",", "."));

  // the choices; pol is 1 (ESI+), -1 (ESI−) or 0 (both), null while the student has not chosen (it follows the files shown)
  // unit: the tolerance unit chosen in each mode (null = the preset: ppm in high resolution, Da in low)
  const st = /** @type {CqState} */ ({ ppm: "5", da: "0.5", pol: null, unit: { hr: null, lr: null } });
  const KEY = () => (NOMI.KEY("calc.inline"));
  const subs = /** @type {(() => void)[]} */ ([]);
  // what the open files say: { hr, name } (name = the instrument / analyzer that decided), or null when no file is open
  let filesMode = () => /** @type {{ hr: boolean, name: string } | null} */ (null), filesPol = () => /** @type {1 | -1 | 0} */ (1);

  function load() {
    try {
      const s = JSON.parse(localStorage.getItem(KEY()) || "null");
      if (s) {
        if (s.pol === 1 || s.pol === -1 || s.pol === 0) st.pol = s.pol;
        if (typeof s.ppm === "string") st.ppm = s.ppm;
        if (typeof s.da === "string") st.da = s.da;
        if (s.unit && typeof s.unit === "object") for (const k of /** @type {("hr" | "lr")[]} */ (["hr", "lr"])) if (s.unit[k] === "da" || s.unit[k] === "ppm") st.unit[k] = s.unit[k];
        return;
      }
      // the calculator's older choices (polarity and ppm) carry over
      const o = JSON.parse(localStorage.getItem(NOMI.KEY("calc")) || "null");
      if (o && (o.pol === 1 || o.pol === -1)) st.pol = o.pol;
      if (o && typeof o.tol === "string") st.ppm = o.tol;
    } catch (_) { /* blocked or unreadable: the defaults */ }
  }
  function save() { try { localStorage.setItem(KEY(), JSON.stringify({ pol: st.pol, ppm: st.ppm, da: st.da, unit: st.unit })); } catch (_) { /* blocked */ } }
  /** @param {Partial<CqState>} p */
  function set(p) { Object.assign(st, p); save(); subs.slice().forEach(f => f()); }

  const pol = () => (st.pol == null ? filesPol() : st.pol);
  /** true when a row of polarity `p` (1 | -1, or "+" | "-" | "±" for a loss) belongs to the chosen polarity `o` (0 = both). @param {number} o @param {number | string} p */
  const polOk = (o, p) => p === "±" || o === 0 || (o > 0 ? p === 1 || p === "+" : p === -1 || p === "-");
  /** The polarity after a click on one of the two buttons: each one toggles, the last one on hands over to the other. @param {number} o @param {1 | -1} b */
  const polToggle = (o, b) => { const on = { 1: o !== -1, "-1": o !== 1 }; on[b] = !on[b]; if (!on[1] && !on[-1]) on[/** @type {1 | -1} */ (-b)] = true; return on[1] && on[-1] ? 0 : on[1] ? 1 : -1; };
  /** The resolution, from the open files; with none open, from what is typed: a formula or a number with three or more decimals is high resolution, anything else low.
   * @param {{ kind?: string, text?: string }} [a] the argument (see `arg`) @returns {{ hr: boolean, src: "files" | "formula" | "decimals" | "short" | "none", name: string }} */
  function mode(a) {
    const f = filesMode();
    if (f) return { hr: f.hr, src: "files", name: f.name };
    if (a && a.kind === "formula") return { hr: true, src: "formula", name: "" };
    const m = a && a.kind === "num" ? /[.,](\d+)\s*$/.exec(a.text || "") : null;
    if (m && m[1].length >= 3) return { hr: true, src: "decimals", name: "" };
    return { hr: false, src: a && a.kind === "num" ? "short" : "none", name: "" };
  }
  /** The options a computation needs, from the choices and the argument. @param {{ kind?: string, text?: string }} [a] */
  function opts(a) {
    const md = mode(a), hr = md.hr, unit = /** @type {"da" | "ppm"} */ (st.unit[hr ? "hr" : "lr"] || (hr ? "ppm" : "da")), t = num(unit === "ppm" ? st.ppm : st.da);
    return { hr, unit, mode: md, pol: pol(), tol: t > 0 ? t : unit === "ppm" ? 5 : 0.5, dec: hr ? 4 : 1 };
  }
  /** Window in Da around `v` for a mass DIFFERENCE (losses, adduct differences); in ppm it never gets narrower than HR_FLOOR. @param {{ unit: string, tol: number }} o @param {number} v */
  const diffDa = (o, v) => (o.unit === "ppm" ? Math.max(v * o.tol * 1e-6, HR_FLOOR) : o.tol);
  /** The tolerance in ppm the adduct engine takes, from the choices; ref = the m/z the window is taken at. @param {{ unit: string, tol: number }} o @param {number} ref @param {boolean} [diff] */
  const ppmFor = (o, ref, diff) => (o.unit === "ppm" ? (diff ? Math.max(o.tol, HR_FLOOR / ref * 1e6) : o.tol) : o.tol / ref * 1e6);

  return {
    st, load, save, set, opts, mode, isHr: (/** @type {{ kind?: string, text?: string }} */ a) => mode(a).hr, pol, polOk, polToggle, arg: CQREAD.arg, read: CQREAD.read, diffDa, ppmFor, num, LIMIT,
    onChange: (/** @type {() => void} */ f) => { subs.push(f); },
    /** Where the resolution and the polarity come from: the open files. */
    follow: (/** @type {() => { hr: boolean, name: string } | null} */ m, /** @type {() => 1 | -1 | 0} */ p) => { filesMode = m; filesPol = p; },
  };
})();

// The groups of candidates (second part of CALCQUI: the choices above, the groups here)
const CALCQUIG = (() => {
  const DIFF_REF = 400;                                     // m/z the adduct engine uses for the ppm window of a difference
  const { diffDa, ppmFor, polOk } = CALCQUI;
  /** Known ions of the lists (contaminants, Keller, suspects) at `v` as an ion m/z. */
  function lists(/** @type {number} */ v, /** @type {any} */ o, /** @type {any} */ dep) {
    if (!dep.idx) return null;
    const items = o.unit === "ppm" ? dep.find(dep.idx, o.pol, v, o.tol, false) : dep.findNominal(dep.idx, o.pol, v, o.tol);
    const near = items.length ? Math.min(...items.map((/** @type {any} */ x) => (o.unit === "ppm" ? Math.abs(x.err) : Math.abs(x.diffDa)) / o.tol)) : 1;
    return { id: "lists", n: items.length, near, items };
  }
  /** Single losses, pairs and repetitions that explain `v` as a mass difference. */
  function losses(/** @type {number} */ v, /** @type {any} */ o, /** @type {any} */ dep) {
    const w = diffDa(o, v), c = dep.lossCombos(v, dep.mass, w, dep.losses.filter((/** @type {any} */ l) => !l.pol || polOk(o.pol, l.pol)));
    const row = (/** @type {string} */ kind, /** @type {any[]} */ ls, /** @type {number} */ n) => {
      const m = ls.reduce((a, l) => a + dep.mass(l.f), 0) * n;
      return { kind, ls, n, mass: m, err: m - v };
    };
    const items = [...c.single.map((/** @type {any[]} */ x) => row("single", x, 1)), ...c.pairs.map((/** @type {any[]} */ p) => row("pair", p, 1)), ...c.reps.map((/** @type {any} */ r) => row("rep", [r.l], r.n))]
      .sort((a, b) => Math.abs(a.err) - Math.abs(b.err));
    return { id: "losses", n: items.length, near: items.length ? Math.abs(items[0].err) / w : 1, items };
  }
  /** The adducts: for a number its implied neutral masses (the number taken as an observed m/z), for a formula its table, for nothing (`a.catalogue`) the standard list with its mass shifts. */
  async function adducts(/** @type {{ kind: string, v: number, text: string, catalogue?: boolean }} */ a, /** @type {any} */ o, /** @type {any} */ dep) {
    const isNum = a.kind === "num", obs = isNum ? a.v : 0;
    const ref = obs || DIFF_REF, f = isNum || a.kind === "none" ? "" : a.text;
    if (!f && !obs && !a.catalogue) return null;
    const tab = await dep.table(f, obs ? String(obs) : "", String(ppmFor(o, ref)), "");
    const rows = tab.rows.filter((/** @type {any} */ r) => polOk(o.pol, r.pol));
    const hit = tab.best != null && polOk(o.pol, tab.rows[tab.best].pol) ? tab.rows[tab.best] : null;
    return { id: "adducts", n: rows.length, near: hit ? Math.abs(hit.ppm || 0) * (o.unit === "ppm" ? 1 : ref * 1e-6) / o.tol : 2, items: rows, tab, formula: !!f, obs: false, catalogue: !f && !obs };
  }
  /** The pairs of adducts whose difference is `v` (a number), or the characteristic differences (otherwise). */
  async function differenze(/** @type {{ kind: string, v: number }} */ a, /** @type {any} */ o, /** @type {any} */ dep) {
    const isNum = a.kind === "num" && a.v > 0;
    const ref = DIFF_REF, tab = await dep.table("", "", String(ppmFor(o, ref, true)), isNum ? String(a.v) : o.delta || "");
    if (!isNum) return { id: "diff", n: tab.diffs.length, near: 3, items: tab.diffs, tab, catalogue: true };
    const items = (tab.delta ? tab.delta.hits : []).slice().sort((x, y) => Math.abs(x.err_mda) - Math.abs(y.err_mda));
    return { id: "diff", n: items.length, near: items.length ? Math.abs(items[0].err_mda) / 1000 / (ref * ppmFor(o, ref, true) * 1e-6) : 1, items, tab };
  }

  /** The groups for the argument, tightest match first; empty groups are dropped (the catalogue of differences stays for a formula or an empty field).
   * dep: { idx, find, findNominal, table, mass, losses, lossCombos }  @returns {Promise<CqGroup[]>} */
  async function groups(/** @type {{ kind: "none" | "num" | "formula", v: number, text: string, catalogue?: boolean }} */ a, /** @type {any} */ o, /** @type {any} */ dep) {
    /** @type {any[]} */ const gs = [];
    const isNum = a.kind === "num" && a.v > 0;
    if (isNum) gs.push(lists(a.v, o, dep), losses(a.v, o, dep));
    const [ad, df] = await Promise.all([adducts(a, o, dep), differenze(a, o, dep)]);
    gs.push(ad, df);
    return gs.filter(g => g && (g.n > 0 || g.id === "diff" && g.catalogue)).sort((x, y) => x.near - y.near);
  }
  return Object.assign(CALCQUI, { groups, lists, losses });
})();
if (typeof module !== "undefined") module.exports = CALCQUI;
