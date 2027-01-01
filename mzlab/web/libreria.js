// @ts-strict
// @ts-noany
"use strict";
// Part D: compare a MS2 spectrum with the spectral libraries (MSP, MGF) the user has loaded. Classic script, loaded after settings.js/explore.js.
// This stub stays at start-up: the menu actions, the synchronous helpers (query of a spectrum, levels, grouping, mirror plot) and LIB, whose other members
// load libreria-corpo.js on first use (worker supervisor, «Librerie» window, low-resolution results window). «What is it?» and «Identify all the MS2» are libreria-finestra.js.
// Nothing here touches drawSpec: the mirror is a canvas of its own.
function libraryMirrorCaptions(/** @type {CanvasRenderingContext2D} */ g, /** @type {HTMLCanvasElement} */ cv, /** @type {Bag} */ r, /** @type {number} */ width) {
  const exp = I18N.t("lib.plot.exp"), shared = window.mirrorShared(cv, r);
  g.font = fpx(12);
  const split = g.measureText(exp).width + g.measureText(shared).width + 16 > width;
  return { exp, shared, split };
}
function libraryMirrorTable(/** @type {HTMLCanvasElement} */ cv, /** @type {Bag} */ q, /** @type {Bag} */ r) {
  // description and table: the experimental peaks above, the library ones below
  if (window.TDATI) {
    cv.setAttribute("aria-label", I18N.t("lr.mirror.aria")); TDATI.describe(cv, I18N.t("lr.mirror.desc", { n: q.mz.length, m: r.mz.length, name: r.name || "" }));
    TDATI.addButton(cv, () => ({ title: I18N.t("lr.mirror.aria"), head: [I18N.t("lr.mirror.col.src"), "m/z", I18N.t("tdati.col.rel")], rowHeader: true,
      rows: [...q.mz.map((/** @type {number} */ m, /** @type {number} */ i) => [I18N.t("lr.mirror.exp"), TDATI.num(m, 4), TDATI.num(q.it[i], 4)]), ...r.mz.map((/** @type {number} */ m, /** @type {number} */ i) => [I18N.t("lr.mirror.lib"), TDATI.num(m, 4), TDATI.num(r.it[i], 4)])] }));
  }
}
const libraryWindow = (() => {
  function isolationQuery(/** @type {Bag} */ f, /** @type {number} */ lo, /** @type {number} */ hi, /** @type {number|undefined} */ prec, /** @type {number|null} */ picked = null) {
    const dia = f?.acq?.includes("DIA");
    if (!(lo > 0 && hi > lo) || (!dia && !f?.acq?.includes("DDA"))) return null;
    return { acquisition: dia ? "DIA" : "DDA", lo, hi, source: dia ? picked == null ? "window_center" : "ms1_peak" : "file",
      search_mz: dia ? picked ?? lo + (hi - lo) / 2 : prec };
  }
  function queryOf(/** @type {Bag} */ p) {
    const a = p._a, d0 = a && a.data && a.data[0]; if (!d0 || !d0.d) return null;
    const d = d0.d, y = d.y0 || d.y, f = d0.f, peaks = d.mz.map((/** @type {number} */ m, /** @type {number} */ i) => [m, y[i]]).filter((/** @type {number[]} */ q) => q[1] > 0);
    const sc = d.scan || {};      // ion: the isolated ion, given only when the file's precursor is another one
    const prec = globalThis.TITOLI?.fixedScan(f) ? undefined : [d.ion, sc.ion, d.prec, p._prec, d0.ion, sc.prec, p.prec].map(Number).find(v => Number.isFinite(v) && v > 0);
    const pol = f && f.polarity === "positive" ? 1 : f && f.polarity === "negative" ? -1 : 0;
    const rt = p.r0 != null ? (p.r0 + p.r1) / 2 : null;
    const sid = p.sid ?? sc.sid, D = !p.avg?.length && sid != null && f?.k != null ? window.DDA?.ready(f.k) : null;
    const j = D?.idx.get(sid), lo = D?.lo?.[j], hi = D?.hi?.[j], dia = f?.acq?.includes("DIA");
    const picked = dia && sid != null && p.diaPeak?.sid === sid ? p.diaPeak.mz : null;
    const isolation = D ? isolationQuery(f, lo, hi, prec, picked) : null;
    return { peaks, isolation, prec: isolation?.search_mz ?? prec ?? picked, charge: D?.z?.[j] ?? p._scan?.charge, pol, f, rt, title: `${(f && f.label) || ""}${rt != null ? " · RT " + rt.toFixed(2) + " min" : ""}` };
  }

  // A DIA isolation interval is not evidence that the instrument picked its centre.
  const t = (/** @type {string} */ k) => I18N.t(k);

  /** @param {Bag} q */
  function windowNote(q) {
    const w = q.isolation;
    if (!w) return "";
    const source = w.source === "file" ? t("lw.dia.file") : w.source === "ms1_peak" ? t("lw.dia.picked") : t("lw.dia.center");
    return ` · ${w.acquisition} · m/z ${w.lo}–${w.hi} · ${source}`;
  }

  /** @param {Bag} q */
  function windowMeta(q) {
    const w = q.isolation;
    return w ? { acquisition: w.acquisition, window_lo: w.lo, window_hi: w.hi, precursor_source: w.source,
      search_mz: w.search_mz, precursor: w.source === "window_center" ? "" : w.search_mz } : {};
  }

  // Open only on demand. The extraction has no channel filter: it must never be labelled as window-specific.
  /** @param {HTMLElement} box @param {Bag} q @param {number} tol */
  function fragmentTrace(box, q, tol) {
    const peak = q.peaks.reduce((/** @type {number[]} */ a, /** @type {number[]} */ b) => b[1] > a[1] ? b : a);
    const details = document.createElement("details"), summary = document.createElement("summary");
    summary.textContent = `${t("lw.dia.trace")} · m/z ${peak[0]} ± ${tol} Da`;
    details.append(summary);
    box.append(details);
    details.ontoggle = async () => {
      if (!details.open) return;
      details.ontoggle = null;
      try {
        const { rt, y } = await getXic(q.f.k, peak[0], tol, 2);
        if (!details.isConnected) return;
        if (!rt.length || rt.length !== y.length) throw Error();
        const cv = document.createElement("canvas"), g = cv.getContext("2d");
        if (!g) throw Error();
        cv.width = 640; cv.height = 84; cv.style.width = "100%";
        const end = rt[rt.length - 1], span = end - rt[0] || 1;
        let max = 0;
        for (const v of y) max = Math.max(max, v);
        const caption = `${rt[0]}–${end} min · NL ${max.toPrecision(4)}`;
        cv.setAttribute("aria-label", summary.textContent + " · " + caption);
        g.strokeStyle = getComputedStyle(summary).color;
        for (let i = 0; i < y.length; i++) g.lineTo(1 + 638 * (rt[i] - rt[0]) / span, 82 - 80 * y[i] / (max || 1));
        g.stroke();
        details.append(cv, caption);
      } catch (_) { details.append(t("lw.dia.empty")); }
    };
  }

  return { queryOf, isolationQuery, windowMeta, windowNote, fragmentTrace };
})();
const LIB = (() => {
  const { queryOf, isolationQuery } = libraryWindow;
  // tolerances: the profile of hr.js when it exists, otherwise 10 ppm for a high resolution instrument and 0.5 Da
  function profOf(/** @type {Bag} */ f) {
    try { if (window.HR && HR.prof) { const q = HR.prof(f, 2); if (q) return { hr: !!q.hr, v: q.hr ? q.tol : 0.5, unit: q.hr ? "ppm" : "Da" }; } } catch (e) { /* the fallback below */ }
    const hr = /orbitrap|exploris|fusion|q.?exactive|tof|ft-?icr|astral/i.test(String((f && f.instrument) || ""));
    return hr ? { hr: true, v: 10, unit: "ppm" } : { hr: false, v: 0.5, unit: "Da" };
  }
  // ------------------------------------------------------------ the results window
  function mirror(/** @type {HTMLCanvasElement} */ cv, /** @type {Bag} */ q, /** @type {Bag} */ r) {
    libraryMirrorTable(cv, q, r);
    const s = setup(cv), g = s.g, W = s.W, H = s.H, ml = 56, mr = 14, mb = 34;
    const { exp, shared, split } = libraryMirrorCaptions(g, cv, r, W - ml - mr);
    const mt = (q.loss ? 50 : 14) + (split ? 16 : 0), tu = mt + (q.loss ? 32 : 18), tb = H - mb - 26, mid = (tu + tb) / 2, half = (tb - tu) / 2;   // room above the tallest bar for the caption and the label row, below for the label row and the caption
    const all = [...q.mz, ...r.mz], f0 = Math.floor(minOf(all) / 10) * 10 - 5, f1 = Math.ceil(maxOf(all, r.prec) / 10) * 10 + 5, zm = /** @type {Bag} */ (cv)._zoomMz;   // zoom of libreria-zoom.js, or the whole spectrum
    const lo = zm ? zm[0] : f0, hi = zm ? zm[1] : f1, X = (/** @type {number} */ m) => ml + (m - lo) / (hi - lo) * (W - ml - mr);
    const acc = css("--accent"), ink = css("--ink"), mut = css("--muted"), line = css("--line"), shc = css("--ok");
    g.clearRect(0, 0, W, H); g.fillStyle = css("--panel"); g.fillRect(0, 0, W, H);
    g.save(); g.beginPath(); g.rect(ml, 0, W - ml - mr, H); g.clip();   // zoomed in, what falls outside the axis is not drawn over the margins
    const wd = window.mirrorWeight(r), common = { q: new Set(r.pairs.map((/** @type {Bag} */ p) => p[0])), l: new Set(r.pairs.map((/** @type {Bag} */ p) => p[1])) };
    // lines between the paired peaks (type 0 = same m/z, 1 = shifted by the precursor difference) and between peaks that share a neutral loss without sharing the m/z; what is drawn is recorded in cv.dataset
    const nlp = [], nlq = new Set(), nll = new Set(), /** @type {any[][]} */ lines = [], tolNl = q.frag || 0.01, qy = (/** @type {number} */ i) => mid - q.it[i] * half, ly = (/** @type {number} */ j) => mid + r.it[j] * half, warn = css("--warn");
    if (q.prec > 0 && r.prec > 0) {
      const used = new Set((r.pairs || []).map((/** @type {Bag} */ p) => p[0] + "|" + p[1]));
      for (let i = 0; i < q.mz.length; i++) for (let j = 0; j < r.mz.length; j++) {
        const a = q.prec - q.mz[i], b = r.prec - r.mz[j];
        if (a > 0.5 && b > 0.5 && Math.abs(a - b) <= tolNl && !used.has(i + "|" + j) && !nlq.has(i) && !nll.has(j)) { nlp.push([i, j]); nlq.add(i); nll.add(j); }
      }
    }
    g.save(); g.globalAlpha = 0.55; g.lineWidth = 1;
    (r.pairs || []).forEach((/** @type {any[]} */ pr) => { const t = pr[2] ? 1 : 0; lines.push([pr[0], pr[1], t]); g.beginPath(); g.setLineDash(t ? [5, 3] : []); g.strokeStyle = t ? shc : acc; g.moveTo(X(q.mz[pr[0]]), qy(pr[0])); g.lineTo(X(r.mz[pr[1]]), ly(pr[1])); g.stroke(); });
    nlp.forEach(pr => { g.beginPath(); g.setLineDash([1, 3]); g.strokeStyle = warn; g.lineWidth = 1.5; g.moveTo(X(q.mz[pr[0]]), qy(pr[0])); g.lineTo(X(r.mz[pr[1]]), ly(pr[1])); g.stroke(); });
    g.restore(); cv.dataset.lines = JSON.stringify(lines); cv.dataset.nl = JSON.stringify(nlp);
    g.lineWidth = 1.5; g.font = fpx(12);
    const [lblq, lbll] = window.mirrorLabels(g, { X, mid, half, mt, ml, mr, mb, W, H, zoom: !!zm }, q, r, common);   // which m/z labels fit (libreria-ms1.js)
    // analogues: peaks matched after the shift
    const shq = new Set((r.pairs || []).filter((/** @type {Bag} */ p) => p[2]).map((/** @type {Bag} */ p) => p[0])), shl = new Set((r.pairs || []).filter((/** @type {Bag} */ p) => p[2]).map((/** @type {Bag} */ p) => p[1]));
    const bars = (/** @type {number[]} */ mz, /** @type {number[]} */ it, /** @type {Set<number>} */ set, /** @type {number} */ dir) => mz.forEach((/** @type {number} */ m, /** @type {number} */ i) => {
      const hh = it[i] * half, sh = (dir > 0 ? shq : shl).has(i), nl = (dir > 0 ? nlq : nll).has(i); g.strokeStyle = sh ? shc : nl ? warn : set.has(i) ? acc : mut; g.lineWidth = set.has(i) ? wd(dir, i) : 1.3;
      g.beginPath(); g.moveTo(X(m), mid); g.lineTo(X(m), mid - dir * hh); g.stroke();
      if ((dir > 0 ? lblq : lbll).has(i)) { g.fillStyle = sh ? shc : nl ? warn : set.has(i) ? acc : mut; g.textAlign = "center"; g.fillText(m.toFixed(r.prec > 0 && q.hr ? 4 : 2), X(m), dir > 0 ? mid - hh - 4 : mid + hh + 13); }
    });
    bars(q.mz, q.it, common.q, 1); bars(r.mz, r.it, common.l, -1); g.restore();
    g.strokeStyle = line; g.lineWidth = 1; g.beginPath(); g.moveTo(ml, mid); g.lineTo(W - mr, mid); g.stroke();
    g.fillStyle = mut; g.textAlign = "center"; g.beginPath(); g.strokeStyle = mut; g.moveTo(ml, H - mb + 6); g.lineTo(W - mr, H - mb + 6); g.stroke();
    const step = [0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1, 2, 5, 10, 20, 25, 50, 100, 200].find(v => (hi - lo) / v <= 9) || 500, dg = step >= 1 ? 0 : step >= 0.1 ? 1 : step >= 0.01 ? 2 : 3;   // zoomed in: ticks and their digits follow the range
    for (let v = Math.ceil(lo / step) * step; v <= hi; v += step) { g.beginPath(); g.moveTo(X(v), H - mb + 6); g.lineTo(X(v), H - mb + 10); g.stroke(); g.fillText(v.toFixed(dg), X(v), H - mb + 22); }
    g.fillStyle = ink; g.textAlign = "left"; g.fillText(exp, ml + 4, mid - half - 20); g.fillText(r.name || I18N.t("lib.plot.lib"), ml + 4, mid + half + 27);
    g.save(); g.fillStyle = mut; g.textAlign = "center"; g.translate(14, mid); g.rotate(-Math.PI / 2); g.fillText(I18N.t("lib.plot.rel"), 0, 0); g.restore();
    g.fillStyle = acc; g.textAlign = "right"; g.fillText(shared, W - mr - 4, split ? 12 : mid - half - 20, Math.max(1, W - mr - 8));
    // geometry and peaks of the last drawing: the hover of libreria-finestra.js finds the peak under the pointer
    /** @type {Bag} */ (cv)._mg = { X, mid, half, q, r, lblq, lbll, shq, shl, nlq, nll, lo, hi, W, H, ml, mr, full: [f0, f1] };
  }
  // confidence levels: livelli.js (rules and thresholds in the data file livelli-1.js, the user's thresholds in qqq.lib.thresholds). The candidates carry ik, ent, cos, shared, dprec (ppm), nlib
  const assess = (/** @type {Bag[]} */ cands, /** @type {Bag} */ o = {}) => LIVELLI.assess({ cands, analogs: o.analogs, nScans: o.nScans, std: o.std || null, formulaUnique: !!o.formulaUnique });
  // the voice of the menu exists only for high-resolution spectra (low resolution gives no answers)
  const isHr = (/** @type {Bag} */ p) => { const q = queryOf(p); return !!(q && profOf(q.f).hr); };
  // cosine on the visible peaks (cos_vis of Attributio): the reference peaks below the lower limit of the MS2 scan window are removed; null when nothing is cut
  function cosVis(/** @type {Bag} */ q, /** @type {Bag} */ r, /** @type {number} */ lo) {
    if (!(lo > 0) || !r.mz.some((/** @type {number} */ m) => m < lo)) return null;
    let dot = 0, na = 0, nb = 0; for (const v of q.it) na += v;
    r.mz.forEach((/** @type {number} */ m, /** @type {number} */ j) => { if (m >= lo) nb += r.it[j]; });
    for (const pr of r.pairs || []) if (r.mz[pr[1]] >= lo) dot += Math.sqrt(q.it[pr[0]] * r.it[pr[1]]);
    return na > 0 && nb > 0 ? dot / Math.sqrt(na * nb) : 0;
  }
  // «Identify all the MS2»: the scans of one precursor (10 ppm) and one peak (RT within 0.2 min) are grouped
  function groupRows(/** @type {Bag[]} */ rows, ppm = 10, dRt = 0.2) {
    const R = rows.filter((/** @type {Bag} */ r) => r.prec).sort((/** @type {Bag} */ a, /** @type {Bag} */ b) => a.prec - b.prec), byPrec = [];
    for (const r of R) { const g = byPrec[byPrec.length - 1]; if (g && Math.abs(r.prec - g[g.length - 1].prec) <= r.prec * ppm * 1e-6) g.push(r); else byPrec.push([r]); }
    /** @type {Bag[]} */ const out = [];
    for (const g of byPrec) {
      g.sort((a, b) => a.rt - b.rt); let cur = [g[0]];
      const flush = () => {
        const named = cur.filter(r => r.name && r.ent != null), best = (named.length ? named : cur).reduce((x, y) => ((y.ent ?? -1) > (x.ent ?? -1) ? y : x));
        out.push({ rt: best.rt, prec: cur.reduce((x, r) => x + r.prec, 0) / cur.length, n: cur.length, best, rows: cur });
      };
      for (let i = 1; i < g.length; i++) { if (g[i].rt - g[i - 1].rt <= dRt) cur.push(g[i]); else { flush(); cur = [g[i]]; } }
      flush();
    }
    return out.sort((a, b) => a.rt - b.rt);
  }
  // the level of a group of scans of one precursor: its best candidate, the best one of ANOTHER structure (`alt`, from the worker) and the number of scans
  function groupAssess(/** @type {Bag} */ g) {
    const b = g.best && g.best.name ? g.best : null;
    // the whole window of a DIA scan was searched: a similarity, no level (`weak`: under the entropy threshold)
    if (b?.whole) return { proposed: "", decided: null, best: b, gates: [], lines: [], decisive: I18N.t("lw.dia.choose"), weak: !(b.ent >= LIVELLI.thresholds().entropy_min) };
    return assess(b ? [b, b.alt].filter(Boolean) : [], { nScans: g.n });
  }
  // the body loads once, on the first member that needs it; the worker is created later still, on the first call
  /** @type {Promise<Bag> | null} */ let loading = null;
  /** @type {number | null} */ let nLibs = null;          // libraries loaded, as the last `list` of the engine said; null = not asked yet
  /** The grey-with-reason test of «Search libraries» on an MS1 peak: false only once the engine said that no library is loaded (the first right click asks). */
  const hasLib = () => { fwd("call")("list").then((/** @type {Bag} */ r) => { nLibs = (r.libs || []).length; }, () => {}); return nLibs !== 0; };      // asks every time (cheap): the next menu knows what was loaded or removed since
  const body = () => loading || (loading = loadScript("libreria-corpo.js").then(() => /** @type {Bag} */ (window).LIBCORE({ queryOf, profOf, mirror, whatIs })).catch((/** @type {unknown} */ e) => { loading = null; throw e; }));
  /** @type {Bag} */ let core = /** @type {any} */ (null);
  const fwd = (/** @type {string} */ name) => async (/** @type {unknown[]} */ ...a) => { core = core || await body(); return core[name](...a); };
  /** the search needs its window, its worker and its .wasm: «Loading…» (carica.js) until they are in @template T @param {Promise<T>} job @returns {Promise<T>} */
  const told = job => window.sayLoading(job);
  const searchFrom = (/** @type {unknown[]} */ ...a) => told(fwd("searchFrom")(...a));
  // «What is it?» and «Identify all the MS2»: the master/detail window of libreria-finestra.js, loaded on first use
  const win = async () => { await loadScript("m:libreria-finestra.js"); return /** @type {Bag} */ (window).LIBWIN; };
  /** @param {Pannello | Bag} p @param {Bag} [q0] */ const whatIs = (p, q0) => told(win().then(w => w.whatIs(p, q0)));
  const identifyAll = async (/** @type {number} */ k) => (await told(win())).identifyAll(k);
  // the action of the spectrum menu (registry actions/1): «What is it?» (high resolution) or «Search the libraries» of an MS2 spectrum
  if (typeof AZIONI !== "undefined") AZIONI.register({ id: "spec.lib", group: "lib", order: 1, views: ["spec"], visible: (/** @type {Bag} */ c) => c.p.level >= 2 && !c.p.uv,
    name: (/** @type {Bag} */ c) => I18N.t(isHr(c.p) ? "ctx.libWhat" : "ctx.libSearch"), run: (/** @type {Bag} */ c) => isHr(c.p) ? whatIs(c.p) : searchFrom(c.p) });
  // a file opened after the one-click download whose polarity has no package yet: one notice (libreria-pick.js), only for users who used the button
  if (typeof addEventListener === "function") addEventListener("mzlab-index", (/** @type {any} */ e) => {
    if (!(e.detail && e.detail.frac >= 1)) return;
    try { if (!localStorage.getItem(NOMI.KEY("lib.defaults"))) return; } catch (_) { return; }
    setTimeout(() => fwd("nudge")().catch(() => {}), 1500);
  });
  if (typeof loadScript === "function") loadScript("libreria-ms1.js").catch((/** @type {unknown} */ e) => console.info("libreria-ms1", e));          // the entry of the Full Scan menu (its own file: size limit)
  // two MS2 spectra of unit-resolution data against each other (`spectrum compare`): the card of spettro-confronto.js, loaded on first use
  if (typeof AZIONI !== "undefined") AZIONI.register({ id: "spec.compare", group: "lib", order: 2, views: ["spec"], visible: (/** @type {Bag} */ c) => c.p.level === 2 && !isHr(c.p),
    name: () => I18N.t("ctx.spec.compare"), run: async (/** @type {Bag} */ c) => { await loadScript("m:spettro-confronto.js"); /** @type {Bag} */ (window).SPCMP.open(c.p); } });
  // the chromatogram menu: the MS2 spectra of a high-resolution file against the libraries
  if (typeof AZIONI !== "undefined") AZIONI.register({ id: "chrom.identAll", group: "lib", views: ["chrom"], name: () => I18N.t("ctx.chrom.identAll"),
    visible: (/** @type {Bag} */ c) => !!window.HR && (HR.isHr(E.files[c.k], 1) || HR.isHr(E.files[c.k], 2)), needs: "ms2f", run: (/** @type {Bag} */ c) => identifyAll(c.k) });
  // for the tests: the state of the engine, and a way to kill it
  const engine = { info: async () => { core = core || await body(); return core.engine.info(); }, crash: async () => { core = core || await body(); return core.engine.crash(); } };
  const ensureCss = (/** @type {unknown[]} */ ...a) => { if (core) return core.ensureCss(...a); return body().then((/** @type {Bag} */ c) => { core = c; return c.ensureCss(...a); }); };
  return { hasLib, open: (/** @type {unknown[]} */ ...a) => told(fwd("open")(...a)), addFiles: fwd("addFiles"), queryOf, isolationQuery, libraryWindow, profOf, searchFrom, whatIs, isHr, mirror, cosVis, call: fwd("call"), offer: fwd("offer"), take: fwd("take"), counts: fwd("counts"), identifyAll, groupRows, groupAssess, assess, scansOf: fwd("scansOf"), engine, ensureCss };
})();
window.LIB = LIB;

// «MS2 at RT…» on a total trace of a DDA file: the MS2 scan nearest in time goes to the MS2 panel (hidden when the file has no MS2)
function libraryMs2Rows(/** @type {Bag} */ c) {
  const f = E.files[c.k]; if (!f || f.kind !== ESP.full || !window.DDA || !DDA.trio(f) || !DDA.ms2Item(f) || c.x == null) return [];
  const linked = () => E.panels.find((/** @type {Bag} */ q) => q.type === "spec" && q.link === c.p.id && q.el);
  const s1 = linked(); if (!s1 || E.files[s1.k] !== f) return [];
  return [{ name: I18N.t("ctx.chrom.ms2AtRt"), tip: I18N.t("ctx.chrom.ms2AtRt.tip"), run: async () => {
    const D = await DDA.get(f.k), i = DDA.nearest(D.rt, c.x); if (i < 0) return;
    // Scan IDs are local to the file of the linked spectrum, which the user may have pinned.
    if (linked() !== s1 || E.files[s1.k] !== f || f.gone) return;
    DDA.ensure(c.p);
    const s2 = E.panels.find((/** @type {Bag} */ q) => q.id === s1.duo && q.el);
    if (s2 && await DDA.selectMs2(s2, D.sid[i])) s2.el?.scrollIntoView({ block: "nearest", behavior: FRAME.behavior() });
  } }];
}
if (typeof AZIONI !== "undefined") AZIONI.register({ id: "chrom.ms2AtRt", group: "extract", order: 2, views: ["chrom"], rows: libraryMs2Rows });
