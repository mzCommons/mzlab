// @ts-strict
// One MS² hypothesis per measured scan. The worker enumerates subformulas and losses.
// Drawing only lays out returned candidates. A zoom never issues a new request.
const T = (/** @type {string} */ k, /** @type {Bag} */ v = {}) => I18N.t(k, v);
/** @type {WeakMap<Pannello, Bag[]>} */
const recent = new WeakMap();
let serial = 0;

/** @param {Pannello} p */
export function reset(p) {
  const b = p.el.querySelector("[data-ms2-setup]");
  if (b && (p.level !== 2 || p.uv)) b.remove();
  else if (b) b.setAttribute("hidden", "");
}

/** @param {Pannello} p @param {Bag} s */
function current(p, s) {
  return p.el.isConnected && p.level === 2 && !p.uv && p._a?.ms2 === s &&
    p._a.figureToken === p._tok && E.files[s.file.k] === s.file;
}

/** @param {Bag} s @param {Bag} peak @param {Bag} candidate */
function compatible(s, peak, candidate) {
  // A singly charged precursor omits the redundant charge on its fragments.
  const z = candidate.charge ?? s.result.precursor.charge, observed = s.charges?.[peak.i];
  return Number.isInteger(z) && z !== 0 && (!observed || Math.abs(observed) === Math.abs(z));
}

/** @param {Bag} s @param {Bag} peak */
function single(s, peak) {
  return peak?.status === "ok" && !peak.truncated && peak.cands.length === 1 && compatible(s, peak, peak.cands[0]);
}

/** @param {Bag} candidate */
function loss(candidate) {
  const l = candidate.loss;
  return l?.formula ? "−" + l.formula + (l.radical ? "•" : "") : "";
}

/** @param {Bag} s */
function labels(s) {
  const out = new Map(), seen = new Set();
  for (const peak of s.result.peaks) {
    // The canvas identifies a peak by its exact m/z. Duplicate m/z stays table-only.
    if (seen.has(peak.mz)) { out.delete(peak.mz); continue; }
    seen.add(peak.mz);
    if (!single(s, peak)) continue;
    const c = peak.cands[0], text = s.losses ? loss(c) : c.formula;
    if (text) out.set(peak.mz, text);
  }
  return out;
}

/** The lines of the box that opens on a peak: theoretical m/z, RDB and the delta of every candidate formula (unit of the tolerance), or the reason
 * there is none. Nothing before the formulas are in. @param {Pannello} p @param {number} m observed m/z @returns {string} */
export function peakInfo(p, m) {
  const s = p._a?.ms2; if (!s?.result || s.pending || !current(p, s)) return "";
  const q = s.result.peaks.find((/** @type {Bag} */ x) => Math.abs(x.mz - m) < 1e-4);
  if (!q) return "";
  if (!q.cands.length) return `<div class="sm muted">${T("pk.ms2.none")}</div>`;
  const mda = s.settings?.unit === "mda", sg = (/** @type {number} */ v, /** @type {number} */ n) => (v < 0 ? "−" : "+") + I18N.num(Math.abs(v), n);
  return q.cands.map((/** @type {Bag} */ c) => {
    const parts = [T("pk.ms2.theo", { mz: I18N.num(c.mz, s.dec ?? 4) })];
    if (c.dbe != null) parts.push(T("pk.ms2.rdb", { n: I18N.num(c.dbe, 1) }));
    parts.push(T("pk.ms2.delta", { d: sg(mda ? c.err_mda : c.err_ppm, mda ? 2 : 1), u: mda ? "mDa" : "ppm" }));
    return `<div class="sm">${q.cands.length > 1 ? `<i>${window.fmtFormula(c.formula)}</i>: ` : ""}${parts.join(", ")}</div>`;
  }).join("");
}

/** @param {Bag} s */
function reference(s) {
  return T("ctx.ms2.ref", { mz: s.result.ref.mz.toFixed(s.dec) });
}

/** @param {Bag} s */
function hypothesis(s) {
  const q = s.result.precursor;
  return T("ctx.ms2.hypothesis", { formula: q.neutral, adduct: q.adduct, mz: q.mz.toFixed(s.dec) });
}

/** Include the hypothesis and reference in exported spectrum captions too. @param {Pannello} p */
export function caption(p) {
  const s = p._a.ms2, el = document.createElement("span");
  el.textContent = " · " + hypothesis(s) + (s.losses ? " · " + reference(s) : "");
  p.leg.append(el);
}

/** @param {Pannello} p @param {Bag} s */
function header(p, s) {
  let b = /** @type {HTMLButtonElement | null} */ (p.el.querySelector("[data-ms2-setup]"));
  if (!b) {
    b = document.createElement("button");
    b.type = "button"; b.className = "bt"; b.dataset.ms2Setup = "";
    b.style.cssText = "max-width:28%;white-space:nowrap;overflow:hidden;text-overflow:ellipsis";
    b.setAttribute("aria-haspopup", "dialog");
    p.el.querySelector(".ttl")?.after(b);
  }
  b.hidden = false;
  const q = s.result?.precursor;
  b.dataset.ms2Setup = q ? "formula" : "";                 // fitHd keeps a header button that carries a formula out of «⋯»
  b.textContent = q ? subText(q.neutral) + " " + q.adduct + (s.losses ? ", " + reference(s) : "") :
    T(s.pending ? "ctx.ms2.wait" : "ctx.ms2.formulas");
  b.title = T(q ? "ctx.ms2.edit" : "ctx.ms2.setup");
  b.setAttribute("aria-label", b.textContent + ", " + b.title);
  b.onclick = () => { if (current(p, s)) edit(p, s); };
}

/** @param {Pannello} p */
export function prepare(p) {
  const a = p._a, { d, f, prec } = a.data[0], y = d.y0 || d.y;
  if (window.TITOLI?.fixedScan(f)) { a.ms2Reason = T("ctx.ms2.notProduct"); return; }
  if (a.data.length !== 1 || d.diff || p.iso?.only || d.mz.length > 5000) {
    a.ms2Reason = T(d.mz.length > 5000 ? "ctx.ms2.limit" : "ctx.ms2.single");
    return;
  }
  const key = JSON.stringify([p.sid, d.sid, p.si, p.avg, p.r0, p.r1, p.filt, prec, d.prec, d.scan?.prec, a.data[0].ion, a.hrp]);
  const list = recent.get(p) || [];
  let s = list.find(r => r.file === f && r.key === key);
  const charges = d.scan?.extra?.find((/** @type {Bag} */ x) => x.cv === "MS:1000516")?.values;
  if (s && (!same(s.peaks, d.mz, y) || s.charges?.length !== charges?.length ||
      charges?.some((/** @type {number} */ z, /** @type {number} */ i) => z !== s?.charges[i]))) s = undefined;
  if (!s) {
    const precursor = d.scan?.prec ?? d.prec ?? a.data[0].ion ?? prec;
    s = { key, file: f, precursor, res: a.hrp ? "hr" : "lr",
      peaks: Array.from(d.mz, (/** @type {number} */ m, i) => [m, y[i]]),
      charges: charges?.slice() };
  }
  const previous = list[0];
  if (previous && previous !== s && previous.pending) {
    previous.tag = ++serial;
    previous.pending = false;
  }
  // Limit retained scans and their candidate lists even when stepping a large file.
  recent.set(p, [s, ...list.filter(r => r.file !== f || r.key !== key).slice(0, 3)]);
  a.ms2 = s; s.dec = a.dec;
  header(p, s);
  if (s.result) return labels(s);
  // A scan left during a pending request can be revisited with its confirmed settings.
  if (s.settings && !s.pending && !s.failed) queueMicrotask(() => {
    if (s.settings && !s.pending && !s.result && !s.failed) run(p, s, s.settings, s.losses, s.reference);
  });
}

/** @param {number[][]} peaks @param {number[]} mz @param {number[]} y */
function same(peaks, mz, y) {
  return peaks.length === mz.length && peaks.every(([m, v], i) => m === mz[i] && v === y[i]);
}

/** @param {Pannello} p @param {Bag} s @param {Bag} settings @param {boolean} losses @param {Bag} [peak] */
async function run(p, s, settings, losses, peak) {
  if (!current(p, s)) return;
  const ref = peak ? { index: peak.i } : "precursor";
  const key = JSON.stringify([settings, ref]);
  s.losses = losses;
  if (s.keySent === key && (s.pending || s.result)) { drawSoon(p); return; }
  const tag = s.tag = ++serial;
  Object.assign(s, { keySent: key, settings, reference: peak ? { i: peak.i } : undefined, pending: true, result: null, failed: false });
  drawSoon(p);
  try {
    const r = await post("api/ms2annot", { ...settings, peaks: s.peaks, res: s.res, max: 5, ref, tag });
    if (s.tag !== tag) return;
    if (r?.schema !== "ms2-annot/1" || r.tag !== tag || !r.precursor?.charge ||
        !Array.isArray(r.peaks) || r.peaks.length !== s.peaks.length ||
        !r.peaks.every((/** @type {Bag} */ q, /** @type {number} */ i) => q.i === i && Array.isArray(q.cands)) ||
        (peak ? r.ref?.kind !== "peak" || r.ref.index !== peak.i || !r.ref.formula : r.ref?.kind !== "precursor")) throw new Error();
    if (p._a?.ms2 !== s || E.files[s.file.k] !== s.file) { s.pending = false; return; }
    s.result = r;
  } catch {
    if (s.tag !== tag) return;
    s.failed = true;
  }
  s.pending = false;
  if (!current(p, s)) return;
  drawSoon(p);
  if (s.failed) info(T("ctx.ms2.failed"));
}

/** @param {Pannello} p @param {Bag} s */
function clear(p, s) {
  Object.assign(s, { tag: ++serial, result: null, pending: false, settings: null, failed: false, losses: false });
  drawSoon(p);
}

/** @param {Bag} s */
function table(s) {
  const rows = [], mda = s.settings.unit === "mda";
  for (const q of s.result.peaks) {
    if (q.status !== "ok") continue;
    for (const c of q.cands) {
      const valid = compatible(s, q, c);
      const status = T(!valid ? "ctx.ms2.charge" : q.truncated ? "ctx.ms2.truncated" :
        q.cands.length > 1 ? "ctx.ms2.ambiguous" : "ctx.ms2.unique");
      const error = mda ? I18N.num(c.err_mda, 2) : I18N.num(c.err_ppm, 1);
      rows.push([I18N.num(q.mz, s.dec), c.formula, String(c.charge ?? s.result.precursor.charge), error, valid ? loss(c) : "", status]);
    }
  }
  TDATI.table({ title: T("ctx.ms2.title"), note: hypothesis(s) + " · " + reference(s),
    head: ["m/z", T("ctx.ms2.candidate"), T("tabp.c.z"), T("msngrafo.col.err") + (mda ? " (mDa)" : " (ppm)"),
      T("ctx.ms2.loss"), T("ctx.ms2.status")], rows });
}

/** @param {Pannello} p @param {Bag} s */
async function edit(p, s, fromPrecursor = false) {
  const d = p._a.data[0].d, sid = d.scan?.sid ?? d.sid;
  let adduct = s.settings?.adduct;
  if (!adduct && s.file.polarity === "mixed" && sid != null) {
    const scan = await J(`api/scaninfo?k=${s.file.k}&sid=${sid}`).catch(() => null);
    if (!current(p, s) || document.getElementById("ms2-setup")) return;
    if (scan?.polarity === "negative" || scan?.polarity === "positive") adduct = defAdduct([scan]);
  }
  const dlg = document.createElement("dialog");
  dlg.id = "ms2-setup";
  dlg.setAttribute("aria-labelledby", "ms2-title");
  const opts = s.settings || {}, hr = s.res === "hr";
  // a TOF starts at the tolerance the engine gives its product ions; an unknown analyzer keeps 5 ppm
  const p2 = s.file.prof2, preset = !hr ? 300 : p2?.an === "TOFMS" || p2?.an === "ASTMS" ? p2.tol : 5;
  // A manually applied formula does not record its adduct. Require confirmation.
  const match = s.precursor != null && p.fm?.find((/** @type {Bag} */ v) => v.m === s.precursor);
  dlg.innerHTML = h`<form style="display:grid;gap:12px;max-width:min(390px,78vw)">
    <strong id="ms2-title">${T("ctx.ms2.title")}</strong>
    <div class="row" style="flex-wrap:wrap">
      <label>${T("ctx.ms2.neutral")} <input name="formula" size="16" maxlength="160" required autocomplete="off" spellcheck="false" value="${opts.formula ?? match?.text ?? ""}"></label>
      <label>${T("lib.col.adduct")} <input name="adduct" size="10" maxlength="64" required autocomplete="off" spellcheck="false" value="${adduct || defAdduct([s.file])}"></label>
    </div>
    <div class="row" style="flex-wrap:wrap">
      <label>${T("ctx.ms2.tol")} <input name="tol" type="number" step="any" min="0.000001" required style="width:7em" value="${opts.tol ?? preset}"></label>
      <select name="unit" aria-label="${T("ctx.ms2.unit")}"><option value="ppm">ppm</option><option value="mda">mDa</option></select>
    </div>
    <label>${T("ctx.ms2.minrel")} <input name="minrel" type="number" step="any" min="0" max="100" required style="width:6em" value="${opts.minrel ?? 0}"></label>
    <span role="status" class="sm muted"></span>
    <div class="row" style="flex-wrap:wrap">
      <button type="button" data-view>${T("ctx.ms2.table")}</button>
      <button type="button" data-cancel>${T("common.cancel")}</button>
      <button type="submit" class="go">${T("ctx.ms2.apply")}</button>
    </div>
  </form>`;
  const form = /** @type {HTMLFormElement} */ (dlg.querySelector("form"));
  const view = /** @type {HTMLButtonElement} */ (form.querySelector("[data-view]"));
  const status = /** @type {HTMLElement} */ (form.querySelector("[role=status]"));
  view.hidden = !s.result;
  if (s.result) status.textContent = hypothesis(s) + " · " + T("ctx.ms2.count", { n: s.result.counts.assigned });
  else if (s.failed) status.textContent = T("ctx.ms2.failed");
  else status.hidden = true;
  view.onclick = () => { if (current(p, s) && s.result) table(s); };
  form.querySelector("[data-cancel]")?.addEventListener("click", () => dlg.close());
  const field = (/** @type {string} */ name) => /** @type {HTMLInputElement} */ (form.elements.namedItem(name));
  field("unit").value = opts.unit || (hr ? "ppm" : "mda");
  form.onsubmit = e => {
    e.preventDefault();
    dlg.close();
    run(p, s, { formula: MOLUI.formulaInput(field("formula").value.trim()), adduct: MOLUI.formulaInput(field("adduct").value.trim()),
      tol: field("tol").valueAsNumber, unit: field("unit").value, minrel: field("minrel").valueAsNumber },
      fromPrecursor || !!s.losses, !fromPrecursor && s.losses ? s.reference : undefined);
  };
  dlg.onclose = () => { dlg.remove(); if (p.el.isConnected) p.cv.focus({ preventScroll: true }); };
  document.body.append(dlg); dlg.showModal(); field("formula").focus();
}

/** Menu entries go through the same registry as the existing formula and ruler commands.
 * @param {{p: Pannello, a: Bag, m: number}} c @param {string} id */
export function commands(c, id) {
  const { p, a } = c, s = a?.ms2, result = s?.result, formulas = id === "spec.ms2Formulas";
  if (!s) return formulas && a?.ms2Reason ? [{ name: T("ctx.ms2.setup"), dim: true, info: true, tip: a.ms2Reason, run() {} }] : [];
  /** @param {string} key @param {() => void} fn @param {string} [reason] */
  const row = (key, fn, reason = "") => ({ name: T(key), dim: !!reason, info: true, tip: reason,
    run: () => { if (!reason && current(p, s) && s.result === result) fn(); } });
  if (formulas) {
    const rows = [row(s.settings ? "ctx.ms2.edit" : "ctx.ms2.setup", () => edit(p, s))];
    if (s.result) {
      rows.push(row("ctx.ms2.table", () => table(s)));
      if (s.losses) rows.push(row("ctx.ms2.show", () => run(p, s, s.settings, false)));
    }
    if (s.settings) rows.push(row("ctx.ms2.remove", () => clear(p, s)));
    return rows;
  }
  if (!s.result) return [row("ctx.ms2.precursor", () => edit(p, s, true))];
  const matches = s.result.peaks.filter((/** @type {Bag} */ q) => q.mz === c.m);
  const pick = matches.length === 1 && single(s, matches[0]);
  const rows = [row("ctx.ms2.precursor", () => run(p, s, s.settings, true)),
    row("ctx.ms2.pick", () => run(p, s, s.settings, true, matches[0]), pick ? "" : T("ctx.ms2.need"))];
  if (s.losses) rows.push(row("ctx.ms2.clear", () => run(p, s, s.settings, false)));
  return rows;
}
