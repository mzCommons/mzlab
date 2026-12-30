// @ts-check
// «Identify in library» in the header of every MS² and deeper spectrum panel (MS³, MSⁿ). The button always shows: grey with its reason when no library is installed
// or the spectrum has no precursor (a click then opens the libraries to download one). With libraries installed the first answer of the library search is next to it
// as soon as the engine has it: the best candidate and its entropy score, one click for the window of all candidates («What is it?», or the results of a low-resolution
// file). The search is the one of that window (`search` of the library worker, the engine of `spectrum match`), off the page's thread, never a verdict.
// ES module, loaded by the button row (azioni-barra.js) with the first MS² panel; spettro.js calls `SPIDENT.sync(p)` after each drawing; window.SPIDENT.
const T = (/** @type {string} */ k, /** @type {any} */ a = {}) => I18N.t(k, a), WAIT = 250, W = /** @type {any} */ (window);
/** @typedef {{ key: string, state: string, hit: any, t: any }} St */
/** @type {WeakMap<object, St>} */ const S = new WeakMap();
/** @param {any} p @returns {St} */
const st = p => { let s = S.get(p); if (!s) S.set(p, s = { key: "", state: "idle", hit: null, t: 0 }); return s; };
/** a spectrum panel of MS² or deeper, one scan or one average (not an overlay of files) @param {any} p */
const on = p => !!p && p.type === "spec" && !p.uv && p.level > 1;
/** the answer for the scan on show: null while it is asked or when nothing applies @param {any} p */
const hit = p => { const s = S.get(p); return s && s.state === "hit" ? s.hit : null; };
/** grey (aria-disabled) with a reason: no library installed, or no precursor @param {any} p */
const reason = p => { const s = S.get(p); return s && s.state === "nolib" ? T("libid.nolib") : s && s.state === "noprec" ? T("libid.noprec") : ""; };
const IC = '<svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true" focusable="false"><circle cx="7" cy="7" r="5.2"/><path d="M4.6 8.5v-2M7 8.5V4.4M9.4 8.5v-1M11 11l3.2 3.2" stroke-linecap="round"/></svg>';
/** the text of the chip after the button: the best candidate and its entropy score, or «No match» @param {any} p */
const chip = p => {
  const s = S.get(p); if (!s || (s.state !== "hit" && s.state !== "none")) return "";
  return s.state === "none" ? `<span class="libid-n">${T("libid.none")}</span>` : `<span class="libid-name">${EH(s.hit.name || "?")}</span> <span class="libid-sc">${I18N.num(s.hit.ent, 2)}</span>`;
};
/** the tooltip of the chip: scores and library, so the first answer is read as a candidate with evidence @param {any} p */
const chipTip = p => {
  const s = S.get(p); if (!s) return "";
  return s.state === "none" ? T("libid.none.tip") : s.hit ? T("libid.hit.tip", { name: s.hit.name || "?", ent: I18N.num(s.hit.ent, 3), cos: I18N.num(s.hit.cos, 3), lib: s.hit.lib || "" }) : "";
};

/** the face of the button: the magnifier with bars, the word (the header hides it first when narrow) and, once the engine answered, the chip @param {any} p */
const btn = p => { const c = chip(p); return IC + `<span class="libid-l">${T("libid.label")}</span>` + (c ? " " + c : ""); };
/** the tooltip, also the accessible name (the word may be hidden): the action, then the scores of the answer, else the reason when grey, else what the button does @param {any} p */
const tip = p => T("libid.label") + ": " + (chipTip(p) || reason(p) || T("libid.title"));

/** the button of the header, made here and not in the button registry (nothing of it weighs on start-up): it goes before «⋯», one per panel @param {any} p */
function paint(p) {
  const tbs = p.el?.querySelector(".hd .tbs"); if (!tbs || !on(p)) return;
  /** @type {any} */ let b = tbs.querySelector('[data-a="libid"]');
  if (!b) {
    b = document.createElement("button"); b.type = "button"; b.className = "bt libid"; b.dataset.a = "libid";
    b.addEventListener("click", () => press(p));
    tbs.insertBefore(b, tbs.querySelector('[data-a="more"]'));
  }
  const html = btn(p), t = tip(p);
  if (b._h !== html) { b._h = html; b.innerHTML = html; if (typeof fitHdSoon === "function") fitHdSoon(p); }      // the name of the answer is wider than the icon: without a new fit it pushed the X out of the panel
  b.setAttribute("aria-disabled", String(!!reason(p)));
  if (b.title !== t) { b.title = t; b.setAttribute("aria-label", t); }
}
const refresh = paint;

/** ask the engine for the first answer of the scan `key` (a newer scan or a closed panel drops it) @param {any} p @param {St} s @param {string} key */
async function ask(p, s, key) {
  const stale = () => !p.el?.isConnected || s.key !== key;
  try {
    const q = W.LIB.queryOf(p);
    if (!q || !q.peaks.length) { s.state = "idle"; return; }
    if (!(q.prec > 0)) { s.state = "noprec"; return refresh(p); }
    const n = ((await W.LIB.call("list")).libs || []).length;
    if (stale()) return;
    if (!n) { s.state = "nolib"; return refresh(p); }
    const prof = W.LIB.profOf(q.f), r = await W.LIB.call("match", { peaks: q.peaks, prec: q.prec, isolation: q.isolation, charge: q.charge, pol: q.pol, tol: { v: prof.v, unit: prof.unit }, frag: prof.hr ? 0.01 : 0.5, top: 1, rt: q.rt, noCont: true });
    if (stale()) return;
    if (!r.libs) { s.state = "nolib"; return refresh(p); }
    const doc = r.text ? JSON.parse(r.text) : { compounds: [], libraries: [] }, c = doc.compounds[0], sp = c && c.spectra[0];      // libmatch/1, best first: the document of `spectrum match`
    s.hit = c ? { name: c.name, ent: sp.entropy, cos: sp.cosine, lib: (doc.libraries[sp.library] || {}).name || "" } : null; s.state = c ? "hit" : "none";
  } catch (e) { if (stale()) return; s.state = "idle"; s.hit = null; console.info("identify in library", e); }
  refresh(p);
}

/** called after each drawing of a spectrum panel: a new scan (or average) starts a search after a short wait, the same scan does nothing @param {any} p */
function sync(p) {
  if (!on(p)) return;
  paint(p);
  if (!W.LIB) return;
  const a = p._a, d = a && a.data && a.data.length === 1 ? a.data[0].d : null;
  if (!d || d.diff || !d.mz || !d.mz.length) return;
  const s = st(p), y = d.y0 || d.y, key = JSON.stringify([p.sid, d.sid, p.si, p.avg, p.r0, p.r1, p.filt, p.prec, p._prec, p.diaPeak?.mz, d.prec, d.scan && d.scan.prec, d.mz.length, d.mz[0], y[0]]);
  if (key === s.key) return;
  s.key = key; s.hit = null; if (s.state !== "nolib" && s.state !== "noprec") s.state = "idle";
  clearTimeout(s.t); s.t = setTimeout(() => ask(p, s, key), WAIT);
  if (s.state === "idle") refresh(p);
}
// a library was added, removed or downloaded: every open panel asks again (the grey state follows)
if (typeof addEventListener === "function") addEventListener("mzlab-libs", () => {
  for (const p of (typeof E !== "undefined" && E.panels) || []) if (on(p)) { const s = st(p); s.key = ""; sync(p); }
});

/** the click of the button and of the chip: the window of the candidates, or the libraries to download when none is installed @param {any} p */
function press(p) {
  if (!on(p) || reason(p) === T("libid.noprec")) return;
  return /** @type {any} */ (window.LIB).searchFrom(p);
}
export { sync, press, hit, reason, on, btn, tip };
W.SPIDENT = { sync, press, hit, reason, on, btn, tip };
if (typeof E !== "undefined") for (const p of E.panels) if (on(p)) sync(p);      // panels drawn before the module came in
