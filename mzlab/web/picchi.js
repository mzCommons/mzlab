// @ts-strict
// @ts-noany
// base = [t0, y0, t1, y1]: the baseline of an HR automatic integration (autoAll), a straight line through those two points, still valid when an edge is dragged
// Bars and legend share the file colour, shaded per precursor for multi-precursor MS2 files.
const specColor = (/** @type {any} */ x) => precShade(x.f, x.prec) || x.f.color;
// Settings of the automatic integration (dialog «Rilevamento dei picchi»), saved in this browser; any other stored key is dropped. The defaults are
// those of the Rust engine (LrParams, AutoParams), where the other detector numbers stay fixed (mzlab-cli peak edges / peak auto --set only).
// hr* = the one-click integration of every peak of a high-resolution trace (autoAll).
/** @type {Record<string, number>} */
// bmode = the baseline of new integrations: 0 zero, 1 edges (the default, as mzlab_core::baseline::DEFAULT), 2 line. bver 1 marks the settings saved since edges is the
// default: before it zero was, and it was saved with every setting, so a 0 without the mark cannot tell a choice from the old default. The older key `base` keeps its line.
const PK_DEF = { edgeFrac: 3, win: 1.2, tail: 1.5, snMin: 0, multi: 50, hrSmooth: 5, hrSn: 5, minPts: 5, minSn: 3, bmode: 1, bver: 1, lrSmooth: 0, lrValley: 10, lrSn: 5, lrSplit: 0, lrMinHalf: 0, lrMaxFwhm: 0, lrMaxAsym: 0 };      // lr*: integra-tutti.js, = LrAutoParams::default and ShapeGates (0 off)
const PK = (() => { /** @type {Record<string, unknown>} */ const o = lsObj(NOMI.KEY("peaks")); const r = { ...PK_DEF }; if (o.bmode === undefined && o.base === 2) o.bmode = 2; if (!o.bver && !o.bmode) delete o.bmode; Object.keys(r).forEach(k => { const v = o[k]; if (typeof v === "number" && v >= 0) r[k] = v; }); return r; })();
const BMODES = ["zero", "edges", "line"];
// the line of the tooltip for the peak that holds the dot of the ion chosen for the XIC (xic-spettro.js); nothing for any other peak
function xicIon(/** @type {Bag} */ p, /** @type {number} */ m) {
  const c = /** @type {any} */ (window).XICBTN?.chosen?.(p);
  return typeof c === "number" && Math.abs(c - m) < 0.3 ? `<div class="sm">${I18N.t("tip.xicion")}</div>` : "";
}
/** the plotting style chosen for a spectrum panel: null = automatic, else "stick" | "line" | "fill" (p.sticks is the older form of "stick") @param {Bag} p */
function specStyle(p) { return p.sty || (p.sticks ? "stick" : null); }
/** the styles of the choice and their text keys (written out: the i18n check looks for whole keys) */
const STY_KEYS = /** @type {Record<string, string>} */ ({ auto: "spec.par.sty.auto", stick: "spec.par.sty.stick", line: "spec.par.sty.line", fill: "spec.par.sty.fill" });
const PSEUDO = new WeakMap();
/** centroid peaks as a line: zero, the peak, zero (half a peak width each side, never past the half gap to the neighbour). Cached per scan. @param {Bag} d @param {boolean} hr @returns {number[][]} */
function pseudoProfile(d, hr) {
  const key = hr ? 1 : 0, hit = PSEUDO.get(d); if (hit && hit.key === key && hit.n === d.mz.length) return hit.v;
  const w = hr ? 0.005 : 0.35, n = d.mz.length, mz = [], y = [];
  for (let j = 0; j < n; j++) {
    const m = d.mz[j], l = j ? (m - d.mz[j - 1]) / 2 : w, r = j < n - 1 ? (d.mz[j + 1] - m) / 2 : w;
    mz.push(m - Math.min(w, l), m, m + Math.min(w, r)); y.push(0, d.y[j], 0);
  }
  const v = [mz, y]; PSEUDO.set(d, { key, n, v }); return v;
}
/** the choices of what 100 % is and their text keys (written out: the i18n check looks for whole keys) */
const NRM_KEYS = /** @type {Record<string, string>} */ ({ auto: "spec.nrm.auto", scan: "spec.nrm.scan", view: "spec.nrm.view", all: "spec.nrm.all" });
function pkSave() { try { localStorage.setItem(NOMI.KEY("peaks"), JSON.stringify(PK)); } catch (e) { /* no storage */ } }
// Automatic peak edges. Savitzky-Golay smoothing (quadratic polynomial fitted in a sliding window: keeps height and width of the peak, unlike a
// moving average) and its first derivative (slope of the same polynomial). The window follows the peak: about 60% of its width at half height
// (found with a coarse smoothing first), so noisy MRM traces sampled every 0.05 s and sparse TIC traces both work. The apex is where the derivative
// goes from + to -. Each edge is where the signal falls below (local baseline + 3% of the peak height, and at least 3 times the noise), or where
// the derivative changes sign again (a valley before the next peak) for a sustained stretch. Baseline = straight line between the two edges (the engine).
// The detector is Rust (crates/mzlab-core/src/peakq_lr.rs through QUALITA.edges); this asks it with the parameters of the dialog.
/** Limits [t0, t1] (min) of the peak at time x on the trace s; null below the S/N threshold or without the engine. @param {Bag} s @param {number} x */
async function autoEdges(s, x) {
  const isMrm = (s.key && s.key.startsWith("m|")) || s.tr != null;
  const r = window.QUALITA ? await QUALITA.edges(s.x, s.y, x, isMrm, PK) : null;
  return r && r.length ? r : null;
}
// trace to integrate at time x: the clicked row when stacked, otherwise the most intense one
function intSeries(/** @type {Bag} */ p, /** @type {number} */ x, /** @type {number | null | undefined} */ py) {
  const a = p._a; if (!a || !a.sr || !a.sr.length) return null;
  if (a.stk && py != null) { const row = Math.max(0, Math.floor(a.yinv(py))); return a.sr.find((/** @type {Bag} */ s) => s.row === row) || a.sr[Math.min(a.sr.length - 1, row)]; }
  /** @type {any} */ let best = null;                                       // the trace closest to the click (or the most intense one when the click position is unknown)
  a.sr.forEach((/** @type {Bag} */ s) => { const v = a.U(s, s.ys[nearIdx(s.x, x)]), d = py != null && a.Y ? Math.abs(py - a.Y(v)) : -v; if (!best || d < best.d) best = { d, s }; });
  return best && best.s;
}
// traces to integrate: the one under the click, all the visible ones, or the file chosen in the panel
function intTargets(/** @type {Bag} */ p, /** @type {number} */ x, /** @type {number | null | undefined} */ py) {
  const a = p._a; if (!a || !a.sr || !a.sr.length) return [];
  if (p.intf === "all") return a.sr.filter((/** @type {Bag} */ s) => !isHid(p, s));
  if (p.intf) { const s = a.sr.find((/** @type {Bag} */ q) => q.key === p.intf); if (s) return [s]; }
  return [intSeries(p, x, py)].filter(Boolean);
}
/** the select «integrate: clicked / all / one trace» shows with a manual or automatic tool on a panel with several traces (action panel.intf) */
const intfOn = (/** @type {Bag} */ p) => (p.imode === "auto" || p.imode === "man") && p.type !== "chrom" && !p.intfFixed && !!p._a && !!p._a.sr && p._a.sr.length > 1;
const intfOpts = (/** @type {Bag} */ p) => intfOn(p) ? [["", I18N.t("int.target.clicked")], ["all", I18N.t("int.target.all")], ...p._a.sr.map((/** @type {Bag} */ s) => [s.key, s.name])].map(o => h`<option value="${o[0]}">${o[1]}</option>`).join("") : "";
// a total trace (TIC, TWC) sums every ion or λ: no compound's area
const canInt = (/** @type {Bag} */ p) => p.type !== "chrom" || ms2Chrom(p) || p.kind === "pda" && p.mz0 != null || CANALI.isSignal(p);
// integration needs the traces on one axis: a stacked or cascade panel goes back to overlaid first (existing integrations stay in p.ints and are drawn as before)
function toOverlaid(/** @type {Bag} */ p) {
  if (p.mode !== "stk" && p.mode !== "cas") return;
  p.mode = "ovl"; const m = p.el && p.el.querySelector('[data-o="mode"]'); if (m) m.value = "ovl";
  draw(p);
}
function guardInt(/** @type {Bag} */ p) {
  if (canInt(p)) { toOverlaid(p); return true; }
  const uv = p.kind === "pda"; if (isAnalog(p.kind)) info(I18N.t("int.guard.device")); else yesno(I18N.t(uv ? "int.guard.uv" : "int.guard")).then((/** @type {boolean} */ v) => { if (v) uv ? xwc().then((/** @type {any} */ m) => m.press(p, false)) : openXic(null); });
  return false;
}
// integrations never overlap (same trace and file): at most two peaks touch and share the border (drop line)
const INT_EPS = 1e-6;
const iLo = (/** @type {Bag} */ it) => Math.min(it.a, it.b), iHi = (/** @type {Bag} */ it) => Math.max(it.a, it.b);
/** @param {Bag} p @param {string} key @param {number} a @param {number} b @param {Bag} [skip] */
const intClash = (p, key, a, b, skip) => p.ints.find((/** @type {Bag} */ i) => i !== skip && i.key === key && iLo(i) < b - INT_EPS && iHi(i) > a + INT_EPS) || openEditHolds(p, key, a, b, skip);
/** The window an open compare edit still holds (it is saved and undone as it was): a new window may not take it before Apply. @returns {Bag | null} */
const openEditHolds = (/** @type {Bag} */ p, /** @type {string} */ key, /** @type {number} */ a, /** @type {number} */ b, /** @type {Bag | undefined} */ skip) => { const c = p._cmp; return c && c.ref !== skip && c.ref.key === key && Math.min(c.prior.a, c.prior.b) < b - INT_EPS && Math.max(c.prior.a, c.prior.b) > a + INT_EPS ? c.ref : null; };
function nearMsg(/** @type {string} */ t) {                                                     // short notice next to the mouse (role=status; Esc, pointer moving away or 2.5 s dismiss it)
  let d = Q("#qnote"); if (!d) { d = document.createElement("div"); d.id = "qnote"; d.setAttribute("role", "status"); d.setAttribute("aria-live", "polite"); d.style.cssText = "position:fixed;z-index:20000;max-width:300px;padding:6px 10px;border-radius:6px;background:#333;color:#fff;font:13px system-ui;box-shadow:0 2px 8px rgba(0,0,0,.35);pointer-events:none"; document.body.appendChild(d); }
  const m = window._mxy || { x: 200, y: 200 }; d.textContent = t; d.hidden = false; d._at = { x: m.x, y: m.y, t: performance.now() }; d.style.left = Math.max(6, Math.min(innerWidth - 310, m.x + 14)) + "px";
  // opposite the hover box: the readout opens above the pointer, a label's below
  const tip = document.querySelector(".pnl .tip:not([hidden])"), y = tip && tip.getBoundingClientRect().top < m.y ? m.y + 22 : m.y - d.offsetHeight - 16; d.style.top = Math.max(6, Math.min(innerHeight - 60, y)) + "px";
  clearTimeout(d._t); d._t = setTimeout(() => { d.hidden = true; }, 2500);
}
document.addEventListener("mousemove", e => { window._mxy = { x: e.clientX, y: e.clientY }; const d = Q("#qnote"); if (d && !d.hidden && d._at && Math.hypot(e.clientX - d._at.x, e.clientY - d._at.y) > 24) d.hidden = true; }, true);
document.addEventListener("keydown", e => { if (e.key !== "Escape") return; const d = Q("#qnote"); if (d) d.hidden = true; E.panels.forEach((/** @type {Bag} */ q) => { q._intCur = null; }); }, true);
// undo snapshot of a panel: the integrations and the noise zones (one per trace)
const intSnap = (/** @type {Bag} */ p) => JSON.stringify({ i: p._cmp && /** @type {Bag} */ (window).INTCMP ? /** @type {Bag} */ (window).INTCMP.committed(p) : p.ints, n: p.noise || {}, exclusions: savedExclusions(p.intExclusions) });   // an open edit (integra-confronto.js) is not part of a snapshot
// The edited and original bounds of an exclusion must identify the same peak.
function exclusionWindow(/** @type {Bag} */ w, /** @type {Bag} */ first) {
  return w && Number.isSafeInteger(w.id) && Number.isSafeInteger(w.k) && w.k >= 0 && typeof w.ion === "string" &&
    typeof w.key === "string" && /^[acmx]\|[0-9]+\|.+$/.test(w.key) && w.key.split("|")[1] === String(w.k) &&
    w.id === first.id && w.key === first.key && w.ion === first.ion && Number.isFinite(w.a) && Number.isFinite(w.b) && w.a < w.b;
}
// noise stretch [t0, t1] (min) of the trace of an integration: one per trace of the panel (the same for every file), else the one stored on the integration itself
const noiseZone = (/** @type {Bag} */ p, /** @type {Bag} */ it) => { const src = it.fol && (p.ints || []).find((/** @type {Bag} */ i) => i.id === it.srcId); return src && src.nz && src.nz.scope === "file" ? null : (p.noise && p.noise[it.ion]) || it.noise || null; };   // a follower of a file-scoped region measures none (the engine drops it): none is drawn
// the student marks the noise once: it goes to every file of that trace and to the other transition panels of an MRM tab; S/N is switched on
function setNoiseZone(/** @type {Bag} */ p, /** @type {Bag} */ it, /** @type {number[]} */ z) {
  const set = (/** @type {Bag} */ q, /** @type {string[]} */ ions) => { q.noise = { ...(q.noise || {}) }; ions.forEach(i => { q.noise[i] = z; }); };
  set(p, [it.ion]);
  if (ESP.mrm(p)) tabPanels().filter((/** @type {Bag} */ q) => q !== p && ESP.mrm(q)).forEach((/** @type {Bag} */ q) => set(q, [...new Set([...(q._a && q._a.sr ? q._a.sr.map((/** @type {Bag} */ s) => s.ion) : []), ...q.ints.map((/** @type {Bag} */ i) => i.ion)])]));
  INTOPT.sn = true;
}
function delInts(/** @type {Bag} */ p, /** @type {Bag[]} */ list) { pushIh(p); p.ints = p.ints.filter((/** @type {Bag} */ i) => !list.includes(i)); if (list.some((/** @type {Bag} */ i) => i.id === p.isel)) p.isel = null; draw(p); uiSave(); }
function addInt(/** @type {Bag} */ p, /** @type {Bag} */ s, /** @type {number} */ a, /** @type {number} */ b, mirror = true, zero = false) {
  const [lo, hi] = snapWindow(s.x, Math.min(a, b), Math.max(a, b));      // placed on samples, as the engine integrates
  if (p.ints.some((/** @type {Bag} */ i) => i.key === s.key && Math.abs(i.a - lo) < 1e-6 && Math.abs(i.b - hi) < 1e-6)) return false;     // same peak clicked twice
  if (intClash(p, s.key, lo, hi)) { nearMsg(I18N.t("int.clash")); return false; }      // several windows per trace (MRM/SIM too), never overlapping
  pushIh(p);
  const rec = intRec(p, s, lo, hi, null, zero); p.ints.push(rec); p._intCur = rec.id; p._intT = Date.now();
  draw(p);
  // MRM: the same window goes to the other transition of the same precursor in the other panels (quantifier and qualifier), if measured there, where it can still be moved on its own. A SIM ion names no precursor: no copy
  const q1 = String(s.ion).split(">", 1)[0] + ">"; if (p.type === "mrm" && mirror) tabPanels().filter((/** @type {Bag} */ q) => q !== p && q.type === "mrm" && q._a && q._a.sr).forEach((/** @type {Bag} */ q) => { const s2 = q._a.sr.find((/** @type {Bag} */ x) => x.k === s.k && x.ion !== s.ion && String(x.ion).startsWith(q1) && x.x[0] < hi && x.x[x.x.length - 1] > lo); if (s2) addInt(q, s2, a, b, false, zero); });
  return true;
}
function intRec(/** @type {Bag} */ p, /** @type {Bag} */ s, /** @type {number} */ lo, /** @type {number} */ hi, base = /** @type {number[] | null} */ (null), zero = false) {
  const f = E.files[s.k], an = ESP.mrm(p) ? snapNew(p, s) : null; if (an || PK.bmode) zero = false;      // a manual window ends at zero only for who chose «From zero»
  const rec = { id: E.seq++, k: s.k, key: s.key, a: lo, b: hi, name: s.name, ion: s.ion || s.name, file: f ? f.label : "", time: f ? f.time : null, panel: p.title, ...(base && !an ? { base } : {}), ...(zero ? { zero: true } : {}),
    ...(an ? snapBase(s, { a: lo, b: hi, ...an }) : zero ? {} : { bm: BMODES[PK.bmode === 2 ? 1 : PK.bmode] || "edges" }) };      // every new record names its baseline
  lineFromEdges(p, s, rec); return rec;
}
// a new integration of the "line from the edges" mode starts as `edges`, whose line is the engine's (an HR record's own base); it becomes that line when the engine answers
function lineFromEdges(/** @type {Bag} */ p, /** @type {Bag} */ s, /** @type {Bag} */ it) {
  if (PK.bmode !== 2 || it.zero || it.snap || it.bm !== "edges") return;
  loadScript("integra-base.js").then(() => (it.base ? INTBASE.edgeLine(s, it) : INTBASE.edgesOf(s, it.a, it.b).then((/** @type {any} */ m) => m && m.line))).then((/** @type {any} */ l) => { if (l && it.bm === "edges") { it.bm = "line"; it.bl = l; draw(p); } });
}
// SIM/MRM: an integration is two anchors, each end on the trace (curve), at zero or where the user put it (man, `my` = counts); two curve = edges, two zero = zero, else the line through them
function snapBase(/** @type {Bag} */ s, /** @type {Bag} */ it) {
  const q = it.snap, l = it.a <= it.b ? "a" : "b", h = l === "a" ? "b" : "a", y = (/** @type {string} */ e) => (q[e] === "zero" ? 0 : q[e] === "man" ? Math.max(0, +((it.my || {})[e] || 0)) : typeof INTBASE !== "undefined" ? INTBASE.endAt(s, it[e]) : null);   // a curve end: the engine's mean, null until it answers
  if (q.a === q.b && q.a !== "man") { it.bm = q.a === "zero" ? "zero" : "edges"; delete it.bl; } else { const y0 = y(l), y1 = y(h); if (y0 != null && y1 != null) { it.bm = "line"; it.bl = [it[l], y0, it[h], y1]; } else if (!(it.bm === "line" && it.bl)) { delete it.bm; delete it.bl; } }
  delete it.zero; delete it.lvl; delete it.base; return it;
}
// the anchors of a new integration on the trace s: those of the last one the user made or changed on the panel, else both on the curve. A level in counts serves only its own trace, and the engine's levels (autoEnd: `found`, integra-tutti.js) only their peak
const autoEnd = (/** @type {Bag} */ it, /** @type {string} */ e) => { const bl = it.found && it.snap?.[e] === "man" ? JSON.parse(it.found)[3] : null; return !!bl && it.my?.[e] === bl[it[e] === iLo(it) ? 1 : 3]; };
const snapNew = (/** @type {Bag} */ p, /** @type {Bag} */ s) => { const o = p.ints.filter((/** @type {Bag} */ i) => i.snap && !(autoEnd(i, "a") && autoEnd(i, "b"))).sort((/** @type {Bag} */ x, /** @type {Bag} */ y) => (y.st || y.id) - (x.st || x.id))[0], q = (/** @type {string} */ e) => (!o || (o.snap[e] === "man" && (o.key !== s.key || autoEnd(o, e))) ? "curve" : o.snap[e]); return { snap: { a: q("a"), b: q("b") }, ...(o?.my ? { my: { ...o.my } } : {}) }; };
// [t0, y0, t1, y1] of the line between the edges: a custom line starts there
const edgeLine = (/** @type {Bag} */ s, /** @type {number} */ a, /** @type {number} */ b, /** @type {number[] | null | undefined} */ base) => INTBASE.edgeLine(s, { a, b, base });
// a trace of a high-resolution file: the automatic tool integrates all its peaks at once (low resolution keeps one peak per click)
const hrTrace = (/** @type {Bag} */ s) => { const f = E.files[s.k]; return !!f && !!window.HR && HR.isHr(f, f.lv); };
// every peak of the stretch shown, found and given its baseline by the Rust engine (auto_integrate, peakq_auto.rs), in one undoable step;
// windows that would overlap an integration already there are left out
async function autoAll(/** @type {Bag} */ p, /** @type {Bag} */ s) {
  const a = p._a; if (!a) return;
  const lim = window.QUALITA ? await QUALITA.autoIntegrate(s.x, s.y, a.x0, a.x1, { smooth: PK.hrSmooth, snr: PK.hrSn }) : null;
  if (!lim) { nearMsg(I18N.t("int.autoOff")); return; }
  const add = lim.map((/** @type {Bag} */ w) => [s.x[w.lo], s.x[w.hi], w.b0, w.b1]).filter((/** @type {number[]} */ w) => w[1] - w[0] > INT_EPS && !intClash(p, s.key, w[0], w[1]));
  if (!add.length) { nearMsg(I18N.t(lim.length ? "int.clash" : "int.autoNone")); return; }
  pushIh(p);
  add.forEach((/** @type {number[]} */ w) => p.ints.push(intRec(p, s, w[0], w[1], [w[0], w[2], w[1], w[3]])));
  draw(p);
}
// the window of a click at x with the engine's edges [l, r]: refused on an integrated peak; next to one it stops at its border (the two peaks touch)
function clickWin(/** @type {Bag} */ p, /** @type {Bag} */ s, /** @type {number} */ x, /** @type {number} */ l, /** @type {number} */ r) {
  const c = p.ints.filter((/** @type {Bag} */ i) => i.key === s.key);
  const on = c.find((/** @type {Bag} */ i) => iLo(i) + INT_EPS < x && x < iHi(i) - INT_EPS); if (on) { if (on.id === p._intCur && Date.now() - p._intT < 4000) { p.isel = on.id; draw(p); } else nearMsg(I18N.t("int.clash")); return null; }     // the peak just made or edited is not "another one": a click on it only selects it
  p._intCur = null; c.forEach((/** @type {Bag} */ i) => { if (iHi(i) <= x + INT_EPS) l = Math.max(l, iHi(i)); if (iLo(i) >= x - INT_EPS) r = Math.min(r, iLo(i)); });
  return r - l < 1e-6 ? null : [l, r];
}
/** The module of the click (integra-clic.js), loaded on first use. */
const intClickMod = async () => { const W = /** @type {any} */ (window); if (!W.INTCLICK) await loadScript("m:integra-clic.js"); return W.INTCLICK; };
// one click at time x on the trace s (integra-clic.js): the peak whose apex is nearest, refused with its evidence when it is junk (force keeps it)
async function autoInt(/** @type {Bag} */ p, /** @type {Bag} */ s, /** @type {number} */ x, force = false) {
  if (!window.QUALITA) { nearMsg(I18N.t("int.autoOff")); return; }
  const IC = await intClickMod();
  const r = await IC.ask(s, x, force); if (!r) { nearMsg(I18N.t("int.autoOff")); return; }
  if (!r.ok || !r.edges) { IC.refuse(p, s, r); return; }
  const w = clickWin(p, s, x, r.edges[0], r.edges[1]);
  if (w && addInt(p, s, w[0], w[1])) IC.done(p, s, r);
}
// the click of the page (integra-clic.js): the trace nearest the pointer, or all the visible ones when the panel says so; shift = keep a refused window
const ICK = async (/** @type {string} */ f, /** @type {any[]} */ ...a) => (await intClickMod())[f](...a);
async function intClick(/** @type {Bag} */ p, /** @type {number} */ x, /** @type {number | null | undefined} */ py, force = false, mouse = false) {
  return (await intClickMod()).go(p, x, py, force, mouse);
}
// integration whose filled area contains the pixel (used to select it with a click)
function intAt(/** @type {Bag} */ p, /** @type {number} */ px, /** @type {number} */ py) {
  const a = p._a; if (!a || !a.sr || a.stk || a.cas || !a.Y || p.type === "spec" || p.type === "map") return null;
  const x = a.x0 + (px - M.l) / (a.W - M.l - M.r) * (a.x1 - a.x0);
  for (const it of [...p.ints].reverse()) {
    if (x < iLo(it) || x > iHi(it)) continue; const s = a.sr.find((/** @type {Bag} */ q) => q.key === it.key); if (!s) continue;
    if (py >= a.Y(a.U(s, s.ys[nearIdx(s.x, x)])) - 4 && py <= a.H - M.b + 3) return it;
  }
  return null;
}
// the dialog of the automatic-integration settings (integra-parametri.js), loaded on first use
function peakParams() { const W = /** @type {any} */ (window); (W.PKDLG ? Promise.resolve() : loadScript("m:integra-parametri.js")).then(() => W.PKDLG.open()); }
function intMenuItems(/** @type {Bag} */ p, /** @type {number} */ x, /** @type {unknown} */ near, /** @type {number | null | undefined} */ py) {
  const items = [], a = p._a;
  const nearInt = p.ints.find((/** @type {Bag} */ it) => x >= iLo(it) && x <= iHi(it));
  if (nearInt) items.push({ label: I18N.t("int.menu.del"), icon: IC_DEL_INT, fn: () => delInts(p, [nearInt]) });
  if (p.ints.length) items.push({ label: I18N.t("int.menu.delAll"), icon: IC_DEL_INT, fn: () => delInts(p, [...p.ints]) });
  if (nearInt || p.ints.length) items.push("-");
  items.push({ label: I18N.t("int.menu.params"), icon: AZIONI_ICONE.svg("sliders"), fn: peakParams });
  if (canInt(p)) items.push({ label: I18N.t("int.menu.auto"), icon: IC_AUTO, fn: () => { if (guardInt(p)) intClick(p, x, py); } }, { label: I18N.t("int.menu.force"), icon: IC_AUTO, fn: () => { if (guardInt(p)) intClick(p, x, py, true); } }, ...(a && a.sr && a.sr.length > 1 ? [{ label: I18N.t("int.menu.atrt"), icon: IC_AUTO, fn: () => { if (guardInt(p)) ICK("atRt", p, x); } }] : []), ...(p.ints.length && a && a.sr && a.sr.length > 1 ? [{ label: I18N.t("int.menu.sameAll"), icon: IC_AUTO, fn: () => ICK("sameAll", p, x) }] : []), { label: I18N.t("int.menu.all"), icon: IC_AUTO, fn: () => intAll(p) }, ...(ESP.mrm(p) ? [{ label: I18N.t("int.menu.files"), icon: IC_AUTO, fn: () => intRun("runFiles", p) }] : []));
  if (p.sel && p.sel[1] > p.sel[0]) items.push({ label: I18N.t("int.menu.zoomSel"), icon: IC_ZOOM, fn: () => { const [s0, s1] = p.sel; const w = (s1 - s0) * 0.1; zoomTo(p, s0 - w, s1 + w); } });
  return items;
}
// the integration entries of the menu of a trace (registry actions/1): the rows of intMenuItems, one action
if (typeof AZIONI !== "undefined") AZIONI.register({ id: "chrom.int", group: "tools", order: 1, views: ["chrom", "xic", "mrm"],
  rows: (/** @type {Bag} */ c) => intMenuItems(c.p, c.x, c.near, c.py).filter(/** @param {any} i */ i => i !== "-").map(/** @param {any} i */ i => ({ name: i.label, icon: i.icon, run: i.fn })) });
// optional columns of the integration table (off by default): S/N and the figures of the peak (width at half height, plates, tailing)
const INTOPT = { sn: false, par: false, q: false, au: false, ir: false };
// the peak-finding parameters and the columns of the integration table are one undoable action (commands.js)
COMMANDS.handler("peaks.settings", {
  read: () => JSON.stringify([PK, INTOPT]),
  apply: (/** @type {unknown} */ _p, /** @type {string} */ snap) => { const [pk, io] = JSON.parse(snap); Object.assign(PK, pk); Object.assign(INTOPT, io); pkSave(); /** @type {any} */ (window).MANINT?.sync(); },
});

// ------------------------------------------------------------------ spettri
// Triangles of the scans/precursors on a spectrum (dda.js), three states in p.mk: 1 = only the ▼ of this scan (default), 2 = also the ▽ of the scans within
// ±0.5 min, 0 = off. Off, the triangle of the peak under the mouse or the finger (p._mk) still shows. Old saved files hold true (= 1) or false (= 0).
const markLvl = (/** @type {Bag} */ p) => (p.mk === false ? 0 : typeof p.mk === "number" ? p.mk : 1);
const markOn = (/** @type {Bag} */ p) => markLvl(p) > 0;
const markNext = (/** @type {Bag} */ p) => [1, 2, 0][markLvl(p)];                  // the button: 1 -> 2 -> 0 -> 1
// the spectrum a palette command acts on: the active one if it is a spectrum, else the first of the tab; pred tests its drawing state
const specHere = (/** @type {(a: Bag) => unknown} */ pred) => { const l = [E.active, ...E.panels].filter(q => q && q.type === "spec" && q._a && pred(q._a)); return l[0] || null; };
// the chromatogram a palette command acts on: the active one, else the first of the tab, that satisfies pred
const lineHere = (/** @type {(p: Bag) => boolean} */ pred) => [E.active, ...E.panels].find(q => q && (q.type === "chrom" || q.type === "xic" || q.type === "mrm") && q._a && q.el && pred(q)) || null;
// MS2 scan of the peak last picked with the right button (palette: «open the MS2 scan»)
const lastMs2 = () => {
  const p = specHere((/** @type {Bag} */ a) => a.hrp && window.DDA), q = p && p._pm != null ? DDA.ms2For(p, p._pm)[0] : null;
  return q ? { p, j: q.j } : null;
};
function hoverMark(/** @type {Pannello} */ p, /** @type {number} */ _px) {     // state 1 and off: the pointer listener of dda-marcatori.js (`hover`) shows the triangle
  if (p._a && p._a.markN != null && markLvl(p) > 1 && p._mk != null) { p._mk = null; drawSoon(p); }
}
// The window of a spectrum holds no scan of the kind shown (DDA, MS1/MS2 filters): the window moves to the nearest scan of that kind (on a tie the earlier one)
// and the cursor of the chromatogram it follows snaps to it. False only when the file has no such scan at all, or when a newer drawing (`tok`) moved the window meanwhile.
async function snapNearest(/** @type {Pannello} */ p, /** @type {Bag} */ f, /** @type {number} */ tok) {
  // Only a point pick may snap across a gap. A selected average must stay
  // inside its original interval, even if a previous cursor request finishes late.
  const { r0, r1 } = p;
  const selected = () => p.averageWindow?.[0] === r0 && p.averageWindow?.[1] === r1;
  if (selected() || !stillOpen(f)) return false;
  try {
    const pr = p.prec != null && p.prec !== "" ? `&precursor=${p.prec}` : "", ft = p.filt ? `&filter=${encodeURIComponent(p.filt)}` : "";
    const n = await J(`api/nearest_scan?k=${f.k}&rt=${(p.r0 + p.r1) / 2}&level=${p.level || 1}${pr}${ft}`);
    if (!n || n.rt == null || tok !== p._tok || p.r0 !== r0 || p.r1 !== r1 || selected()) return false;
    p.r0 = n.rt - NEAR; p.r1 = n.rt + NEAR;
    const c = E.panels.find((/** @type {Bag} */ q) => q.id === p.link); if (c) { c.cur = n.rt; cursorLine(c); }
    return true;
  } catch (e) { return false; }
}
// Builds p._a.snap of drawSpec: the peak nearest to a pixel, by binary search around it (the loops keep their exact tests).
function makeSnap(/** @type {Bag[]} */ data, /** @type {(m: number) => number} */ X, /** @type {number} */ x0, /** @type {number} */ x1, /** @type {number} */ W, /** @type {boolean} */ isDiff, /** @type {any} */ hrp, /** @type {(v: number) => number} */ Y) {
  // near: indices of x.d.mz within 14 px of a pixel, inside [x0, x1] (binary search, the callers keep their own tests). hid: a line lower than one pixel is not seen, so nobody points at it: it answers only when nothing visible is near
  const y0px = Y(0), hid = (/** @type {number} */ v) => Math.abs(Y(v) - y0px) < 1 ? 1e6 : 0; let tol = 14; const near = (/** @type {Bag} */ x, /** @type {number} */ px) => { const k = (x1 - x0) / (W - M.l - M.r); return spanOf(x.d.mz, Math.max(x0, x0 + (px - tol - 2 - M.l) * k), Math.min(x1, x0 + (px + tol + 2 - M.l) * k)); };
  return (/** @type {number} */ px, /** @type {number} */ t = 14) => { tol = t;      // the peak nearest to a pixel (within t px): the top bin around it and the centroid (intensity weighted) of that peak
    if (isDiff) {                                          // a difference: the nearest line, up or down, as it is
      /** @type {any} */ let b = null;
      for (const x of data) { const mz = x.d.mz, [a0, a1] = near(x, px); for (let j = a0; j < a1; j++) { const m = mz[j]; if (m < x0 || m > x1 || x.d.y[j] === 0) continue; const dd = Math.abs(X(m) - px); if (dd < tol && (!b || dd < b.dd)) b = { dd, m, source: x.d, j, y: x.d.y[j], f: x.f, multi: x.multi, prec: x.prec }; } }
      return b && { source: b.source, j: b.j, m: b.m, y: b.y, y0: b.y, f: b.f, multi: b.multi, prec: b.prec };
    }
    if (hrp) {                                             // high resolution: the nearest centroid itself (never an average of neighbours); on a tie the taller one
      /** @type {any} */ let b = null;
      for (const x of data) { const mz = x.d.mz, [a0, a1] = near(x, px); for (let j = a0; j < a1; j++) { const m = mz[j]; if (m < x0 || m > x1 || x.d.y[j] <= 0) continue; const at = Math.abs(X(m) - px), dd = at + hid(x.d.y[j]); if (at < tol && (!b || dd < b.dd - 0.5 || (Math.abs(dd - b.dd) <= 0.5 && x.d.y[j] > b.y))) b = { dd, m, source: x.d, j, y: x.d.y[j], y0: (x.d.y0 || x.d.y)[j], f: x.f, multi: x.multi, prec: x.prec }; } }
      return b && { source: b.source, j: b.j, m: b.m, y: b.y, y0: b.y0, f: b.f, multi: b.multi, prec: b.prec };
    }
    /** @type {any} */ let best = null;
    for (const x of data) { const mz = x.d.mz, [a0, a1] = near(x, px); for (let j = a0; j < a1; j++) { const m = mz[j]; if (m < x0 || m > x1 || x.d.y[j] <= 0) continue; const dd = Math.abs(X(m) - px); if (dd < tol && (!best || dd < best.dd)) best = { dd, m, j, x }; } }
    if (!best) return null;
    const { mz, y } = best.x.d; let jb = best.j;
    const [c0, c1] = spanOf(mz, best.m - 0.5 - 1e-6, best.m + 0.5 + 1e-6);          // the tests below are exact; the span only skips what cannot pass
    for (let j = c0; j < c1; j++) if (Math.abs(mz[j] - best.m) <= 0.35 && y[j] > y[jb]) jb = j;
    const [e0, e1] = spanOf(mz, mz[jb] - 0.5 - 1e-6, mz[jb] + 0.5 + 1e-6);
    let sw = 0, sm = 0; for (let j = e0; j < e1; j++) if (Math.abs(mz[j] - mz[jb]) <= 0.5 && y[j] > 0) { sw += y[j]; sm += mz[j] * y[j]; }
    return { source: best.x.d, j: jb, m: sw > 0 ? sm / sw : mz[jb], y: y[jb], y0: (best.x.d.y0 || y)[jb], f: best.x.f, multi: best.x.multi, prec: best.x.prec };
  };
}
// Hover selects a row. Painting the labels only reads their tooltip text.
/** @param {Pannello} p @param {number} px */
function spectrumPeakTip(p, px, followPointer = false) {
  const b = p._a.snap(px, window.PEAKINFO ? PEAKINFO.tol(false) : 14);
  if (followPointer) p._spectrumList?.select(b?.source, b?.j);
  return b ? p._a.tipOf(b) : null;
}
function spectrumRequests(/** @type {Bag[]} */ files, /** @type {Bag} */ p) {
  /** @type {Bag[]} */ const reqs = [];
  files.forEach((/** @type {Bag} */ f) => {
    const isHr = !!window.HR && HR.isHr(f);
    const split = p.dda == null && p.level > 1 && !isHr && f.precursors && f.precursors.length > 1 && (p.prec == null || p.prec === "");
    if (split) {
      const pset = [...new Set(f.precursors)].sort((a, b) => a - b);
      pset.forEach((pr, i) => reqs.push({ f, prec: pr, multi: true, idx: i }));
    } else {
      reqs.push({ f, prec: p.prec, multi: false });
    }
  });
  return reqs;
}

// Centroid sticks for both the index and the first scan. Keep only the tallest stick per pixel on dense traces.
drawSpec.sticks = (/** @type {CanvasRenderingContext2D} */ g, /** @type {Bag} */ d, /** @type {Bag} */ view) => {
  const { X, Y, W, x0, x1, color, hid, vis0, vis1 } = view;
  let /** @type {number[] | null} */ tall = null, /** @type {number[]} */ dim = [];
  g.beginPath();
  if (vis1 - vis0 > 4 * (W - M.l - M.r)) { const tc = tallCols(d, vis0, vis1, X, x0, x1, `${x0},${x1},${W},${M.l},${M.r}`, hid); tall = tc.idx; dim = tc.dim; g.fillStyle = color; const lw = g.lineWidth, y0 = Y(0); for (const j of tc.idx) { const y1 = Y(d.y[j]); g.fillRect(X(d.mz[j]) - lw / 2, Math.min(y0, y1), lw, Math.abs(y0 - y1)); } }
  else for (let j = vis0; j < vis1; j++) { const m = d.mz[j]; if (m < x0 || m > x1) continue; if (hid && hid(j)) { dim.push(j); continue; } g.moveTo(X(m), Y(0)); g.lineTo(X(m), Y(d.y[j])); } g.stroke();
  if (dim.length) { g.save(); g.strokeStyle = ecss("--line"); g.globalAlpha = 1; g.beginPath(); dim.forEach(j => { g.moveTo(X(d.mz[j]), Y(0)); g.lineTo(X(d.mz[j]), Y(d.y[j])); }); g.stroke(); g.restore(); }
  return tall;
};
/** @param {Pannello} p @param {boolean} [snapped] */
async function drawSpec(p, snapped) {
  if (p._keep || p._pre && !E.files[/** @type {number} */ (p.k)]?._pre) return false;      // the scan read before the index stays on screen until the index gives it (tic-provvisorio.js)
  ms2Annotations?.reset(p); const tok = p._tok = (p._tok || 0) + 1;                // "last one wins": a slower, older request never paints over a newer one
  const say = async (/** @type {string} */ t, /** @type {boolean} */ pick = false) => { const { g, W, H: HF } = setup(p.cv); g.clearRect(0, 0, W, HF); p.leg.innerHTML = ""; if (p.leg2) p.leg2.innerHTML = ""; p._a = null; window.TABPICCHI?.sync(p); p._say = t; const w = /** @type {any} */ (window); const EH = (w.EMPTYHINT ||= await import("./empty-hint.js")); if (tok === p._tok) EH.note(p, t, pick); };      // _say: the same words for the screen reader (tdati-pannelli.js)
  const isDda = p.dda != null && !!window.DDA;                // MS2 panel of a DDA trio: shows one MS2 scan of the file (dda.js), whatever file is selected in the toolbar
  if (!isDda && !p.all && p.level === 1 && E.files[/** @type {number} */ (p.k)] && !E.files[/** @type {number} */ (p.k)].vis) { const v = shownFor(p).find((/** @type {Bag} */ x) => scanFiles([x]).length); if (v) { p.k = v.k; p.kSet = false; ctl(p); } }      // the file of the spectrum was unticked: the first ticked one
  const figureSelection = { r0: p.r0, r1: p.r1, si: p.si, level: p.level, prec: p.prec, k: p.k, filt: p.filt, sid: p.sid, avg: p.avg, dda: p.dda };
  const targetK = p.link ? /** @type {number} */ (p.k) : (E.browse && (!p.tab || p.tab === E.tab) ? E.cur : /** @type {number} */ (p.k));
  const base = isDda ? [E.files[/** @type {number} */ (p.k)]] : p.all ? shownFor(p) : [E.files[targetK]];
  let files = scanFiles(base.filter(Boolean));
  if (!files.length) return say(I18N.t("spec.isMrm"));
  if (!isDda && p.level === 1) {          // an MS2-only file has no MS1 scans to give: while browsing, the current file can be one; the panel keeps its own file then
    const ms1 = (/** @type {Bag[]} */ l) => l.filter((/** @type {Bag} */ f) => f && f.kind !== ESP.ms2);
    files = ms1(files).length ? ms1(files) : ms1(scanFiles([E.files[/** @type {number} */ (p.k)]].filter(Boolean)));
    if (!files.length) return say(I18N.t("spec.noScan"));
  }
  if (!isDda && p.level > 1 && p.prec != null && p.prec !== "") {          // an MSn experiment (MS2, MS3) is a precursor: only the files that have it (as the chromatograms)
    const owns = (/** @type {Bag} */ f) => (f.precursors || []).some((/** @type {number} */ v) => Math.abs(v - p.prec) < 0.6);
    // a file without a precursor list counts only if it has MS2 scans: a Full Scan sample has none to give, also when it is the target
    const hasPr = (/** @type {Bag} */ f) => (f.precursors || []).length ? owns(f) : (f.ms2 || 0) > 0;
    // none of them: the first loaded file whose precursors include it
    const has = files.filter(hasPr), other = has.length ? has : scanFiles(E.files.filter(Boolean)).filter(owns).slice(0, 1);
    if (!other.length) return say(I18N.t("spec.noPrec", { v: p.prec }));
    files = other;
  }
  if (isDda) { const m = DDA.waiting(p); if (m) return say(m); }
  else if (p._waits) return say(p._waits); else if (p.r0 == null) return say(I18N.t("spec.pickRange"), true);
  const sref = window.SUBREF ? SUBREF.eff(p) : null;          // the reference of the session (or the file chosen in «fondo»): same window of time, factor of the session
  const bgOf = await FONDOSP.bgOf(p, files, sref);          // the stretch typed, the automatic one (from the TIC), or the file chosen as reference
  // scan-by-scan walk (arrows): one file, no background subtraction -> the scan comes from the cache of neighbouring scans, not from a window request
  const one = !isDda && files.length === 1 && p.si != null && !bgOf(files[0]) && !p._exp;
  if (one && p.lock && p.lock.fresh) await scFetch(files[0].k, p.level, prk(p.prec, p.filt), p.si - SC_AHEAD, p.si + SC_AHEAD).catch(() => {});   // the axes of the walk look at +-20 scans
  // Background and cache lookups yield to linked cursor changes. Never request B under A's caption.
  if (tok !== p._tok || p._pre && !E.files[/** @type {number} */ (p.k)]?._pre || Object.entries(figureSelection).some(([key, value]) => p[key] !== value)) return false;
  const rel = specRel(p);   // y axis in % of the highest peak of each scan (default for MSn, level >= 2) or in cps (MS1)
  const hrp = !!window.HR && HR.anyHr(files, p.level), DECP = p.dec ?? (window.HR ? HR.dec(files, p.level) : 1);       // high resolution: the m/z are the centroids of the file, written with the decimals of the profile
  // what 100 % is (p.nrm): null/"scan" the largest peak of each whole scan, "view" the largest peak inside the zoom window of each scan, "all" the largest peak of all the scans drawn
  const topOf = (/** @type {Bag} */ d, /** @type {boolean} */ win) => { let mx = 1e-9; const z = win && p.zoom ? p.zoom : null; for (let j = 0; j < d.y.length; j++) if (d.y[j] > mx && (!z || d.mz[j] >= z[0] && d.mz[j] <= z[1])) mx = d.y[j]; return mx; };
  const relScale = (/** @type {Bag} */ d, /** @type {number} */ mx) => { const k = 100 / mx; return { ...d, y0: d.y, y: d.y.map((/** @type {number} */ v) => v === mx ? 100 : v * k), py: d.py ? d.py.map((/** @type {number} */ v) => v === mx ? 100 : v * k) : d.py }; };
  const reqs = spectrumRequests(files, figureSelection);
  const data = await Promise.all(reqs.map(q => (isDda ? DDA.scanData(p) : one ? scData({ ...figureSelection, _dir: p._dir }, q.f.k) : specOfFile(p, q, files.length > 1, bgOf(q.f))).then((/** @type {Bag} */ d) => ({ f: q.f, prec: q.prec, multi: q.multi, idx: q.idx, d }))));
  if ((p.pv || p.nz) && hrp) await loadScript("profile-view.js").then(() => PROFVIEW.attach(p, data)); if (tok !== p._tok) return false;   // the profile kept beside the centroids (before the scaling); a newer request is on its way: this one is dropped
  if (rel) { const all = p.nrm === "all" ? data.reduce((/** @type {number} */ m, /** @type {Bag} */ x) => Math.max(m, x.d.diff ? 0 : topOf(x.d, false)), 1e-9) : 0; for (const x of data) if (!x.d.diff) x.d = relScale(x.d, p.nrm === "all" ? all : topOf(x.d, p.nrm === "view")); }
  if (p.iso && p.iso.only && hrp && window.QQQRef) for (const x of data) { try { x.d = await HR.isoAsSpectrum(p, x.f, x.d); } catch (e) { /* the observed spectrum stays */ } }      // «Sostituisci»: the simulation takes the place of the spectrum
  // the pattern over the spectrum: the engine's comparison (iso-overlay.js), asked before the (synchronous) painting; a charge distribution is still the simulation of hr.js
  /** @type {any} */ let isoFit = null, isoErr = null;
  if (p.iso && !p.iso.only && window.QQQRef) { try { await loadScript("iso-overlay.js"); isoFit = await ISOOVER.fits(p, data[0], hrp); } catch (e) { isoErr = e; } if (tok !== p._tok) return false; }
  p._nCont = 0;
  if (p.noCont && hrp && window.LISTE) {                  // «remove contaminants»: centroids compatible with the Keller list leave the peaks shown (tolerance = ppm of the Banco)
    const km = LISTE.keller(files[0].polarity, UIP.hrPpm);
    if (!km) LISTE.ready().then(() => drawSoon(p));
    else data.forEach(x => {
      const d = x.d, keep = d.mz.map((/** @type {number} */ m) => !km(m)), n = keep.filter(Boolean).length; if (n === d.mz.length) return;
      p._nCont += d.mz.length - n;
      const nd = { ...d }; Object.keys(d).forEach(k => { if (k !== "pmz" && k !== "py" && Array.isArray(d[k]) && d[k].length === d.mz.length) nd[k] = d[k].filter((_, i) => keep[i]); });
      x.d = nd;
    });
  }
  const nMz = data.reduce((/** @type {number} */ n, /** @type {Bag} */ x) => n + x.d.mz.length, 0);
  if (!nMz) {
    if (!snapped && !isDda && files.length === 1 && p.r0 != null && await snapNearest(p, files[0], tok)) return drawSpec(p, true);      // the cursor fell between two scans of this kind: the nearest one is shown
    if (tok !== p._tok) return false;                    // a newer drawing (the apex of a double click) moved the window while the nearest scan was asked: it paints
    return say(I18N.t("spec.noScan"));
  }
  // everything is known: only now the canvas is cleared and drawn again, in one go (until then the previous spectrum stays on the screen)
  const { g, W, H: HF } = setup(p.cv); /** @type {any} */ (window).EMPTYHINT?.clear(p);
  const H = HF;
  const isDiff = data.some(x => x.d.diff), relY = rel && !isDiff;            // a difference from the reference: bars up (higher in the sample) and down (higher in the reference)
  // plotting style: p.sty null = automatic (profile file → line with a light fill, centroids → bars); "stick" bars, "line", "fill" (shaded) also for centroid data (a triangle at every peak)
  const sty = specStyle(p);
  const profOf = (/** @type {Bag} */ x) => sty === "stick" ? null : x.d.pmz ? [x.d.pmz, x.d.py] : sty ? pseudoProfile(x.d, !!hrp) : null;
  const lineOf = (/** @type {Bag} */ x) => !!profOf(x);
  const inRange = (/** @type {number} */ lo, /** @type {number} */ hi) => {
    let top = 1e-9;
    for (const x of data) { const [mz, y] = profOf(x) || [x.d.mz, x.d.y]; top = Math.max(top, winTop(mz, y, lo, hi)); }
    return top;
  };
  // the m/z axis is always the widest range of all the scans of the file(s) (level / precursor of the panel): it only changes with a zoom, another file or another precursor
  const wide = files.reduce((/** @type {number[]} */ r, /** @type {Bag} */ f) => { const a = p.level > 1 ? f.mz2_min : f.mz_min, b = p.level > 1 ? f.mz2_max : f.mz_max; return a != null && b != null ? [Math.min(r[0], a), Math.max(r[1], b)] : r; }, [Infinity, -Infinity]);
  const full = wide[0] < wide[1] ? [Math.max(0, wide[0] - 1), wide[1] + 1] : [minOf(data.map((/** @type {Bag} */ x) => minOf(x.d.mz))) - 2, maxOf(data.map((/** @type {Bag} */ x) => maxOf(x.d.mz))) + 2];
  // an MSn spectrum fits its own peaks (the range of the file also holds the fragments of other precursors): +5%, at least the precursor + 5; MS1 keeps the range of the file (`_full`: the axis drawn before the index, nothing moves)
  if (p._full?.k === files[0].k && files.length === 1 && p.level === 1) { full[0] = Math.min(full[0], p._full.mz[0]); full[1] = Math.max(full[1], p._full.mz[1]); } const own = p.level > 1 ? data.flatMap((/** @type {Bag} */ x) => { const m = profOf(x)?.[0] || x.d.mz; return m && m.length ? [m[0], m[m.length - 1], ...(x.prec > 0 && !window.TITOLI?.fixedScan(x.f) ? [+x.prec + 5] : [])] : []; }) : [];
  const lo = own.reduce((a, v) => Math.min(a, v), Infinity), hi = own.reduce((a, v) => Math.max(a, v), -Infinity);   if (own.length > 1 && lo < hi) { const w = (hi - lo) * 0.05; full[0] = Math.max(0, lo - w - 1); full[1] = hi + w + 1; }
  const x0 = p.zoom ? p.zoom[0] : full[0], x1 = p.zoom ? p.zoom[1] : full[1];
  let ymax = inRange(x0, x1) * 1.12 / (1 - (p._legPad || 0));   // the same top in % and in cps (the data are already in %): switching the unit changes only the numbers on the axis, never the height of a peak
  const yfull = ymax; if (p._relShown != null && p._relShown !== rel && p._a) { const r = ymax / p._a.yfull[1]; if (p.zoomY) p.zoomY = p.zoomY.map((/** @type {number} */ v) => v * r); if (p.ymaxFix) p.ymaxFix *= r; if (p.lock && p.lock.ymax) p.lock.ymax *= r; } p._relShown = rel;   // yfull: automatic top of the intensity axis (y zoom is relative to it); when the unit (% <-> cps) was switched a y zoom and a typed top follow the change of that top, so every peak keeps its pixel height
  const lk = p.zoomY || relY || p.ymaxFix > 0 ? null : lockSync(p, files[0].k, x0, x1, ymax, inRange, one);   // the lock freezes ONLY the intensity axis while walking over the scans
  if (lk) ymax = lk.ymax;
  else if (p.ymaxFix > 0) ymax = p.ymaxFix;                                // typed top of the axis (Parameters), in the unit shown: it survives zoom of m/z and reload
  let ymin = 0, negMax = 0;
  if (isDiff) { data.forEach(x => x.d.y.forEach((/** @type {number} */ v, /** @type {number} */ i) => { if (v < negMax && x.d.mz[i] >= x0 && x.d.mz[i] <= x1) negMax = v; })); if (negMax < 0) { ymin = negMax * 1.12; ymax = Math.max(ymax, -negMax * 0.3); } }
  if (isoFit && !isDiff && p.iso.view === "mirror") ymin = -ymax;      // mirror view: the theoretical sticks point down under the axis
  const yfull0 = ymin;
  if (p.zoomY) { ymin = p.zoomY[0]; ymax = p.zoomY[1]; }   // zoom of the intensity axis (drag on the numbers at the left of the axis, or box)
  const { X, Y, yt } = axes(g, W, H, x0, x1, ymax, fmt, { xt: "m/z", yt: relY ? I18N.t("axis.relPct") : YT_I, tickMax: relY ? 100 : null, xn: Math.max(10, Math.round((W - M.l - M.r) / (48 * fz()))), ymin });
  const ph = H - M.t - M.b;
  p._a = { x0, x1, X, Y, W, H, data, ymax, ymin, yfull: [yfull0, yfull], yinv: (/** @type {number} */ py) => ymin + (H - M.b - py) / ph * (ymax - ymin), full };
  p._a.hrp = hrp; p._a.dec = DECP; p._a.yticks = yt;
  if (isDiff) {                                            // the words of the sign on the plot (never only the colour)
    g.save(); g.font = fpx(12, "bold "); g.textAlign = "left";
    g.fillStyle = ecss("--diff-pos"); g.fillText("▲ " + I18N.t("spec.diff.upAxis"), M.l + 8, M.t + 14);
    if (ymin < 0) { g.fillStyle = ecss("--diff-neg"); g.fillText("▼ " + I18N.t("spec.diff.downAxis"), M.l + 8, H - M.b - 8); }
    g.restore();
  }
  p._a.snap = makeSnap(data, X, x0, x1, W, isDiff, hrp, Y);
  const cont = hrp && window.LISTE ? LISTE.forSpec(data[0].d.mz, data[0].d.y, files[0] && files[0].polarity, UIP.hrPpm) : null;       // known contaminants: only in the box that opens on a peak (high resolution only)
  p._a.cont = cont;
  const cst = (/** @type {Bag} */ x) => { if (!cont) return () => null; const c = x.cs = x.cs || new Map(); return (/** @type {number} */ j) => { let r = c.get(j); if (r === undefined) { r = cont.state(x.d.mz[j]); c.set(j, r); } return r; }; };     // contaminant state of a peak (HR only): compatible entries, hidden or not
  const hidOf = (/** @type {Bag} */ x) => { const f = cst(x), t1 = 0.01 * maxOf(x.d.y, 1e-9); return (/** @type {number} */ j) => !p.showHid && x.d.y[j] >= t1 && !!(f(j) && f(j).hid); };
  p._a.tipOf = (/** @type {Bag} */ b) => {                                       // the box of a peak: the mouse (hov) and the arrow keys (peak-info.js) show the same
    const rf = p.meas && p.meas.ref != null ? `<div>Δ<i>m/z</i> <b>${Math.abs(b.m - p.meas.ref).toFixed(hrp ? DECP : 1)}</b> <span class="sm">from ${p.meas.ref.toFixed(hrp ? DECP : 1)}</span>${hrp ? ` <span class="sm">(${((b.m - p.meas.ref) * 1000).toFixed(1)} mDa)</span>` : ""}</div>` : "";
    return { px: X(b.m), stick: { y0: Y(0), y1: Y(Math.min(b.y * AK(b.m), ymax)) }, html: I18N.t("tip.peak", { mz: b.m.toFixed(hrp ? DECP : 2), y: relY ? b.y.toFixed(1) + " %" : isDiff ? (b.y < 0 ? "−" : "+") + fmtA(Math.abs(b.y)) + " " + I18N.t(b.y < 0 ? "spec.diff.down" : "spec.diff.up") : fmtA(b.y), abs: rel ? ` <span class="sm">(${fmtA(b.y0)} cps)</span>` : isDiff || !window.PEAKINFO ? "" : PEAKINFO.relOf(p, b) }) + `${data.length > 1 ? `<div class="sm">${EH(b.f.label)}${b.multi ? ` (${I18N.t("ctl.prec.one", { v: b.prec })})` : ""}</div>` : ""}${rf}${window.PEAKINFO ? PEAKINFO.extra(p, b) : ""}${cont ? cont.tip(b.m) : ""}${xicIon(p, b.m)}` };
  };
  p._a.hov = (/** @type {number} */ px) => spectrumPeakTip(p, px, true);
  g.save(); g.beginPath(); g.rect(M.l, M.t - 1, W - M.l - M.r, H - M.t - M.b + 1); g.clip();     // bars taller than the (magnified) graph end at the top edge
  // «Amplify region…» (amplifica.js): only the drawn height changes; a panel restored with amplified stretches is drawn again once the module is in
  if (p.amp && !window.AMPLI) loadScript("m:amplifica.js").then(() => drawSoon(p)); const AK = (/** @type {number} */ m) => (window.AMPLI ? AMPLI.k(p, m) : 1);
  const figureColors = /** @type {string[]} */ ([]);
  data.forEach(x0d => {
    const x = window.AMPLI ? AMPLI.view(p, x0d) : x0d, color = specColor(x);
    if (!isDiff) figureColors.push(color);
    g.strokeStyle = color; g.lineWidth = 1.4;
    if (x.multi) g.globalAlpha = 0.55; else g.globalAlpha = 1.0;
    g.beginPath();
    const [vis0, vis1] = spanOf(x.d.mz, x0, x1); let /** @type {number[] | null} */ tall = null;          // the bars, the cut-bar triangles and the labels visit only the peaks inside the window (`tall`: the bars drawn, when there are too many)
    if (p.dots && !x.d.diff) {                                           // «only points»: every point is a dot, nothing joins them (isolated peaks stay isolated)
      const [mz, y] = x.d.pmz ? [x.d.pmz, x.d.py] : [x.d.mz, x.d.y], r = 2.5; g.fillStyle = color;
      const [a0, a1] = spanOf(mz, x0, x1);
      for (let j = a0; j < a1; j++) { const m = mz[j]; if (m < x0 || m > x1 || y[j] <= 0) continue; g.beginPath(); g.arc(X(m), Y(y[j]), r, 0, 6.2832); g.fill(); }
    } else if (lineOf(x)) {                                                     // profile: continuous line with a light fill under it
      const [pm, py] = /** @type {number[][]} */ (profOf(x)); let on = false;
      let curX = -999, minY = 0, maxY = 0, firstY = 0, lastY = 0, minFirst = true;
      const flush = (/** @type {number} */ cx) => { if (curX === -999) return; if (!on) { g.moveTo(cx, firstY); on = true; } else g.lineTo(cx, firstY); if (minFirst) { g.lineTo(cx, minY); g.lineTo(cx, maxY); } else { g.lineTo(cx, maxY); g.lineTo(cx, minY); } g.lineTo(cx, lastY); };
      const [a0, a1] = spanOf(pm, x0 - 0.5, x1 + 0.5);
      for (let j = a0; j < a1; j++) { const m = pm[j]; if (m < x0 - 0.5 || m > x1 + 0.5) continue; const px = Math.round(X(m)), pvy = Y(py[j]);
        if (px !== curX) { flush(curX); curX = px; minY = maxY = firstY = lastY = pvy; minFirst = true; }
        else { if (pvy < minY) { minY = pvy; if (maxY === firstY) minFirst = true; } if (pvy > maxY) { maxY = pvy; if (minY === firstY) minFirst = false; } lastY = pvy; }
      }
      flush(curX);
      g.stroke(); if (on) { g.save(); g.lineTo(X(Math.min(x1 + 0.5, pm[pm.length - 1])), Y(0)); g.lineTo(X(Math.max(x0 - 0.5, pm[0])), Y(0)); g.closePath(); g.globalAlpha = sty === "line" ? 0 : sty === "fill" ? 0.3 : 0.12; g.fillStyle = color; g.fill(); g.restore(); }
      g.beginPath(); if (p.pv === "both" && window.PROFVIEW) PROFVIEW.sticks(g, x, X, Y, x0, x1, color);
    } else if (x.d.diff) {                                             // difference: orange up (higher in the sample), blue down (higher in the reference)
      [[1, ecss("--diff-pos")], [-1, ecss("--diff-neg")]].forEach(([sg, col]) => { g.strokeStyle = col; g.beginPath(); for (let j = vis0; j < vis1; j++) { const m = x.d.mz[j]; if (m < x0 || m > x1 || x.d.y[j] * sg <= 0) continue; g.moveTo(X(m), Y(0)); g.lineTo(X(m), Y(x.d.y[j])); } g.stroke(); });
      g.strokeStyle = ecss("--muted"); g.lineWidth = 1; g.beginPath(); g.moveTo(M.l, Math.round(Y(0)) + 0.5); g.lineTo(W - M.r, Math.round(Y(0)) + 0.5); g.stroke();      // the zero line
    } else { tall = x0d.tall = drawSpec.sticks(g, x.d, { X, Y, W, x0, x1, color, vis0, vis1, hid: cont ? hidOf(x) : null }); }
    g.fillStyle = color;                                          // a small triangle on every cut bar
    const cut = (/** @type {number} */ j) => { const m = x.d.mz[j]; if (m < x0 || m > x1 || x.d.y[j] <= ymax) return; g.beginPath(); g.moveTo(X(m) - 4, M.t + 7); g.lineTo(X(m) + 4, M.t + 7); g.lineTo(X(m), M.t); g.closePath(); g.fill(); }; if (tall) tall.forEach(cut); else for (let j = vis0; j < vis1; j++) cut(j);
  });
  if (p.nz && window.PROFVIEW) data.forEach(x => PROFVIEW.noise(g, x, X, Y, x0, x1)); g.restore();
  if (window.AMPLI) AMPLI.marks(p, g, X, x0, x1);
  if (window.RICMARCHE && p.fragMz) RICMARCHE.drawSpec(p, g, X, x0, x1, M.t, Y(0));   // the ions the fragment search matched (ricerca-frammento.js)
  const d0 = data[0].d, chem = ms2Prepare(p);
  const figurePaint = spectrumPeakLabels(p, g, AK, !!lk, cont ? hidOf(data[0]) : null, chem);
  contMarks(p, g, X, Y, W, data, cst, hidOf, x0, x1, ymax);
  if (window.XICBTN) XICBTN.mark(p, g, X, Y, W, d0);   // the peak chosen for the XIC button
  drawMeas(p, g, X, Y, W);                                 // ruler: reference and measured differences (before the annotations: a label hides the dashed line under it)
  for (const a of p.anns) {                                        // the point is the top of the nearest observed peak
    let ay = 0, bd = 0.7; d0.mz.forEach((/** @type {number} */ m, /** @type {number} */ j) => { const dd = Math.abs(m - a.x); if (dd < bd) { bd = dd; ay = d0.y[j]; } });
    drawAnn(p, g, a, X(a.x), Math.max(M.t + 1, Math.min(H - M.b, Y(Math.min(ay, ymax)))), W, 28);
  }
  drawWindow(p, g, X, d0, files[0], H);                    // the isolation window of one MS2 scan (spettro.js)
  if (window.DDA) DDA.decorate(p, g, X, Y, W, { x0, x1, ymax, d0, data, files });       // DDA: flags of the precursors, isolation band, line of the precursor
  // theoretical isotope pattern of a formula chosen by the user, over the measured one
  let isoNote = "";
  if (p.iso && !p.iso.only && window.QQQRef) {
    try { if (!isoFit) throw isoErr; isoNote = ISOOVER.draw(p, g, isoFit); }
    catch (e_) { const e = /** @type {Lanciato} */ (e_); isoNote = `<span class="sm">${I18N.t("spec.isoFail", { message: EH(e.message) })}</span>`; }
  }
  p.leg.innerHTML = `<span style="font-variant-numeric:tabular-nums">${scanLine(p, data, d0)}${FONDOSP.note(p, bgOf(files[0]), d0)}${p._nCont ? I18N.t("spec.contRemoved", { n: p._nCont }) : ""}</span>`;       // on the row of the x axis title, to the right
  if (isDda) DDA.caption(p);                                // scan, parent, activation, NCE, isolation
  if (chem) ms2Annotations?.caption(p);
  p.leg.title = p.leg.textContent;
  if (p.corrbar) p.corrbar.innerHTML = "";
  if (window.SUBREF && p.bg !== "w") SUBREF.chip(p);
  const showLabel = data.length > 1 || scanFiles(tabFiles(p.tab)).length > 1;
  if (p.leg2) p.leg2.innerHTML = (showLabel ? data.map(x => {
    const lab = x.f.label.length > 25 ? x.f.label.slice(0, 24) + "…" : x.f.label;
    const color = specColor(x);
    return `<span><i style="background:${color}"></i>${EH(lab)}${legPol(x.f)}${x.multi ? ` (prec. ${x.prec})` : ""}${x.d.scans === 0 ? " " + I18N.t("spec.noScan.leg") : ""}</span>`;
  }).join("") : "") + isoNote;
  contLegend(p);
  if (/** @type {any} */ (window).ISOTAB) /** @type {any} */ (window).ISOTAB.sync(p);   // the open comparison table follows the pattern
  if (window.TABPICCHI) TABPICCHI.sync(p); /** @type {any} */ (window).IMSMAP?.sync(p);                    // the open peak table and mobility map follow the scan
  if (window.XICBTN) XICBTN.sync(p);                         // the XIC under this spectrum follows its scan
  Object.assign(p._a, { figureToken: tok, figureSelection, figureColors, figurePaint });  // Only a completed draw may be exported.
}
// Known contaminants on a high-resolution spectrum: a small diamond over the peaks whose m/z is COMPATIBLE with an entry of the lists (a sign, not a verdict).
// A peak whose entries are all excluded is dimmed (drawn in draw()) and counted; "Show" draws it again with an empty diamond. Click on the diamond: exclude / include.
function contMarks(/** @type {Bag} */ p, /** @type {CanvasRenderingContext2D} */ g, /** @type {(v: number) => number} */ X, /** @type {(v: number) => number} */ Y, /** @type {number} */ W, /** @type {Bag[]} */ data, /** @type {(x: Bag) => (j: number) => Bag | null} */ cst, /** @type {(x: Bag) => (j: number) => boolean} */ hidOf, /** @type {number} */ x0, /** @type {number} */ x1, /** @type {number} */ ymax) {
  const a = p._a; a.cmarks = []; a.chid = 0; a.cvis = 0;
  if (!a.cont) return;
  const d = data[0].d, f = cst(data[0]), top = maxOf(d.y, 1e-9), /** @type {Bag[]} */ list = [];
  d.mz.forEach((/** @type {number} */ m, /** @type {number} */ j) => { if (d.y[j] < 0.01 * top) return; const s = f(j); if (!s || !s.all.length) return; if (s.hid) a.chid++; else a.cvis++; if (m >= x0 && m <= x1 && d.y[j] <= ymax && (!s.hid || p.showHid)) list.push({ m, j, y: d.y[j], s }); });
  list.sort((u, v) => v.y - u.y);
  g.save(); g.lineWidth = 1.4;
  for (const r of list.slice(0, 80)) {
    const cx = X(r.m), cy = Math.max(M.t + 6, Y(r.y) - 24), off = r.s.hid, sz = 5;
    g.beginPath(); g.moveTo(cx, cy - sz); g.lineTo(cx + sz, cy); g.lineTo(cx, cy + sz); g.lineTo(cx - sz, cy); g.closePath();
    g.strokeStyle = ecss("--ink"); g.fillStyle = off ? ecss("--panel") : ecss("--warn"); g.fill(); g.stroke();
    a.cmarks.push({ x: cx, y: cy, m: r.m, s: r.s });
  }
  g.restore();
}
function contMenu(/** @type {Bag} */ p, /** @type {CtxEv} */ e, /** @type {Bag} */ mk) {
  const L = window.LISTE, all = mk.s.all, seen = new Set(), /** @type {(Bag | string)[]} */ items = [];
  const ms = all.filter((/** @type {Bag} */ x) => { const k = x.list + ":" + x.id + ":" + (x.series ? x.series.n : ""); if (seen.has(k)) return false; seen.add(k); return true; }).slice(0, 4);
  ms.forEach((/** @type {Bag} */ x, /** @type {number} */ i) => {
    if (i) items.push("-");
    items.push({ label: x.name + (x.adduct ? " " + x.adduct : ""), dim: true });
    if (L.isExcluded(x)) {
      const ex = L.exclItems().filter((/** @type {Bag} */ q) => q.key === L.keyFor(q.kind, x));
      ex.forEach((/** @type {Bag} */ q) => items.push({ label: I18N.t(q.kind === "entry" ? "cont.in.one" : q.kind === "cls" ? "cont.in.cls" : "cont.in.list", { n: q.kind === "entry" ? x.name : q.kind === "cls" ? (x.cls || "") : x.listName }), fn: () => L.exclSet(q.kind, q.key, false) }));
    } else {
      items.push({ label: I18N.t("cont.ex.one"), fn: () => L.exclSet("entry", L.keyFor("entry", x), true) });
      if (x.clsKey) items.push({ label: I18N.t("cont.ex.cls", { n: x.cls || x.clsKey }), fn: () => L.exclSet("cls", L.keyFor("cls", x), true) });
      if (!x.listBuiltin) items.push({ label: I18N.t("cont.ex.list", { n: x.listName }), fn: () => L.exclSet("list", x.list, true) });
    }
  });
  menu(e, items);
}
// legend: button (keyboard) listing the marked peaks, and the counter of the hidden ones with "Show"
function contLegend(/** @type {Bag} */ p) {
  const a = p._a; if (!a || !a.cont || !p.leg2) return;
  const n = a.chid || 0, c = a.cmarks.length;
  let h = "";
  if (a.cvis || c) h += `<button type="button" class="cont-lb" aria-label="${EH(I18N.t("cont.lb.aria", { n: a.cvis }))}">◆ ${I18N.t("cont.lb", { n: a.cvis })}</button>`;
  if (n) h += `<span class="cont-cnt" role="status">${I18N.t(p.showHid ? "cont.cnt.shown" : "cont.cnt", { n })} · <button type="button" class="cont-show">${I18N.t(p.showHid ? "cont.hide" : "cont.show")}</button></span>`;
  if (!h) return;
  p.leg2.insertAdjacentHTML("beforeend", h);
  const b = p.leg2.querySelector(".cont-show"); if (b) b.onclick = () => { COMMANDS.run("series.visibility", p, () => { p.showHid = !p.showHid; }); draw(p); };
  const l = p.leg2.querySelector(".cont-lb");
  if (l) l.onclick = (/** @type {MouseEvent} */ e) => {
    e.stopPropagation();
    const L = window.LISTE, f = a.cont, d = a.data[0].d, top = maxOf(d.y, 1e-9), /** @type {Bag[]} */ rows = [];
    d.mz.forEach((/** @type {number} */ m, /** @type {number} */ j) => { if (d.y[j] < 0.01 * top) return; const s = f.state(m); if (s.all.length && !s.hid) rows.push({ m, y: d.y[j], s }); });
    rows.sort((u, v) => v.y - u.y);
    const b = l.getBoundingClientRect(), ev = { preventDefault() {}, clientX: b.left, clientY: b.bottom, kbd: e.detail === 0 };
    menu(ev, rows.length ? rows.slice(0, 15).map(r => ({ label: `m/z ${r.m.toFixed(a.dec ?? 4)} · ${r.s.vis[0].name}`, fn: () => setTimeout(() => contMenu(p, ev, { s: r.s }), 0) })) : [{ label: I18N.t("cont.none"), dim: true }]);
  };
}

