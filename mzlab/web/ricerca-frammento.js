// @ts-strict
"use strict";
// Search box, «frag 91.0542», «nl 43.99», «product 91.05 65.04»: the MS2 scans of the open files that hold a fragment or lose a neutral mass (Rust, api/rawms2
// op=find: the text is read there too). Rows by the weakest peak, click = that MS2 spectrum with the fragment marked, one more row = the XIC of the precursors.
// Lazy (loadScript from ricerca.js); the tolerance and the least share of the base peak are the engine's and are printed in the title.

const RICFRAG = (() => {
  const T = (/** @type {string} */ k, /** @type {any} */ p = {}) => I18N.t(k, p);
  const MAX_ROWS = 8, MAX_XIC = 10, PER_FILE = 40;
  let ticket = 0;
  const nameOf = (/** @type {any} */ f) => String(f.name || f.file || "").split("#")[0];
  const sg = (/** @type {number} */ x) => (x >= 0 ? "+" : "−") + Math.abs(x).toFixed(1);
  const ICON = '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><path d="M2 13h12M5 13V8M8 13V3M11 13V6"/></svg>';

  /** The answer of the engine for every file that has scans: rows tagged with their file. @param {string} text */
  async function ask(text) {
    // a DDA file is two entries (MS1 and MS2) over one index: asked once
    const seen = new Set();
    const files = scanFiles(E.files.filter((/** @type {any} */ f) => !f.gone)).filter((/** @type {any} */ f) => { const b = nameOf(f); return !seen.has(b) && !!seen.add(b); });
    /** @type {{f: any, r: any}[]} */
    const rows = [];
    let tol = "", tolTxt = "", rel = 5, mixed = 0, src = "", tolRaw = { value: 5, unit: "ppm" };
    /** @type {Map<string, number[]>} */
    const found = new Map();
    for (const f of files) {
      let j = null;
      try { const r = await fetch(`api/rawms2?k=${f.k}&op=find&limit=${PER_FILE}&q=${encodeURIComponent(text)}`); j = r.ok ? await r.json() : null; } catch (_) { j = null; }
      if (!j || !Array.isArray(j.rows)) continue;
      if (!tol && j.tolerance) { src = String(j.tolerance.source || ""); tolRaw = { value: Number(j.tolerance.value), unit: String(j.tolerance.unit) }; tol = `±${j.tolerance.value} ${j.tolerance.unit}`; tolTxt = `${j.tolerance.value}${/ppm/i.test(j.tolerance.unit) ? "ppm" : "da"}`; }
      rel = j.min_rel ?? rel;
      mixed += j.summary?.n_mixed || 0;
      if (j.summary && Array.isArray(j.summary.matched_rt)) found.set(nameOf(f), j.summary.matched_rt);
      for (const r of j.rows) rows.push({ f, r });
    }
    rows.sort((a, b) => b.r.rel_min - a.r.rel_min || a.r.rt - b.r.rt);
    return { rows, tol, tolTxt, rel, mixed, found, src, tolRaw };
  }

  /** The MS2 spectrum of one row (a panel of its own, the time of that scan only) with the first peak found marked. @param {any} f @param {any} r */
  function openScan(f, r) {
    const d = 0.001, prec = r.precursor_mz;
    const p = addPanel("spec", { k: f.k, level: 2, prec, r0: r.rt - d, r1: r.rt + d, title: ptProduct(prec), tab: f.kind });
    reveal(openWithUndo(p));
    if (typeof measSet === "function" && r.hits[0]) measSet(p, r.hits[0].mz);
    // every matched ion gets a dotted line in the spectrum (drawSpec)
    p.fragMz = r.hits.map((/** @type {any} */ h) => h.mz); if (typeof redrawAll === "function") redrawAll();
  }

  /** @param {{f: any, r: any}} x  @returns {{ic: string, chip: string, html: string, detail: string, run: () => void}} */
  function rowOf({ f, r }) {
    const hr = typeof window.TBL_HR === "function" ? !!window.TBL_HR() : true, dec = hr ? 4 : 1;
    const hits = (r.mixed ? "⚠ " + T("pal.frag.mixed") + " · " : "") + r.hits.map((/** @type {any} */ h) => T(h.kind === "loss" ? "pal.frag.loss" : "pal.frag.hit", { t: String(h.target), mz: h.mz.toFixed(dec), ppm: sg(h.error_ppm), rel: Math.round(h.rel) })).join(" · ");
    const prec = r.precursor_mz == null ? "" : ` · ${T("pal.frag.prec", { mz: r.precursor_mz.toFixed(dec) })}`;
    return { ic: ICON, chip: T("pal.k.frag"), html: `${EH(nameOf(f))} <span class="pal-d">RT ${r.rt.toFixed(2)}${prec}</span>`, detail: hits, run: () => openScan(f, r) };
  }

  /** @param {string} text  @returns {Promise<any[]>} */
  async function groups(text) {
    const t = ++ticket;
    const { rows, tol, tolTxt, rel, mixed, found, src, tolRaw } = await ask(text);
    // the row of the parameters hands the student the same text with the tolerance and the share written out, to edit (the engine reads `tol` and `min` in the text)
    const base = text.replace(/\s+(?:tol|tolerance|min|rel)\s+\S+/gi, "").trim();
    const edit = () => {
      if (!window.PALETTE) return;
      PALETTE.open();
      const i = /** @type {HTMLInputElement | null} */ (document.querySelector("#pal-in")), v = `${base} tol ${tolTxt || "5ppm"} min ${rel}`;
      if (i) { i.value = v; i.dispatchEvent(new Event("input", { bubbles: true })); i.setSelectionRange(v.length, v.length); }
    };
    RICMARCHE.set(t === ticket, found);
    if (t === ticket && typeof RICCAMPI !== "undefined") RICCAMPI.show(base, tolRaw, rel, src);
    const title = T("pal.res.frag", { tol: tol || "—", rel });
    if (!rows.length) return [{ id: "frag", title, rows: [{ ic: ICON, chip: T("pal.k.frag"), html: EH(T("pal.frag.none")), detail: "", run: () => {} }] }];
    /** @type {any[]} */
    const out = rows.slice(0, MAX_ROWS).map(rowOf);
    out.push({ ic: ICON, chip: T("pal.k.frag"), html: EH(T("pal.frag.params", { tol: tol || "—", rel })), detail: T("pal.frag.same"), run: edit });
    const nm = [...found.values()].reduce((a, v) => a + v.length, 0);
    out.push({ ic: ICON, chip: T("pal.k.frag"), html: EH(T("pal.frag.marked", { n: nm })), detail: mixed ? T("pal.frag.mixedn", { n: mixed }) : "", run: () => {} });
    if (rows.length > MAX_ROWS) out.push({ ic: ICON, chip: T("pal.k.frag"), html: EH(T("pal.frag.more", { n: rows.length - MAX_ROWS })), detail: "", run: () => {} });
    // the XIC of the precursors of the scans found, strongest first, each m/z once
    const mzs = [...new Set(rows.map(x => x.r.precursor_mz).filter((/** @type {any} */ m) => m != null).map((/** @type {number} */ m) => Math.round(m * 1000) / 1000))].slice(0, MAX_XIC);
    if (mzs.length && typeof ricHasScans === "function" && ricHasScans())
      out.push({ ic: ICON, chip: T("pal.k.xic"), html: EH(T("pal.go.fragxic", { n: mzs.length })), detail: mzs.join(", "), run: () => openXic(null, { mz: mzs[0], mzs, diretto: true }) });
    return [{ id: "frag", title, rows: out }];
  }

  return { groups };
})();
window.RICFRAG = RICFRAG;
