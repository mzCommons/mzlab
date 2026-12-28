// @ts-strict
// @ts-noany
"use strict";
// Full Scan (MS1) spectrum menu: «Search libraries…» on a peak that has an MS2 scan, straight into the result window of libreria-finestra.js (LIB.whatIs).
// A separate file only to keep libreria.js under its size limit; loaded after it (carica.js).
(() => {
  /** Which m/z labels of the two halves of the mirror get drawn (sets of peak indexes). Priority: base peak, strong matched, other matched, the rest; a label is kept
   * only if its measured text clears the kept ones and the plot edges, so weaker labels are hidden first. The captions and the axis have their own rows (libreria.js), so they never hide a label. Called at every redraw (zoom, resize). */
  /** Line width of a matched peak from how common its fragment is in the searched libraries (`frag_df`, pair element 3): thin from a fifth of the spectra, thick at 1 % or fewer, else 2. */
  window.mirrorWeight = (/** @type {Bag} */ r) => {
    const df = new Map((r.pairs || []).filter((/** @type {Bag} */ p) => p[3] != null).map((/** @type {Bag} */ p) => [p[1], p[3]])), at = new Map((r.pairs || []).map((/** @type {Bag} */ p) => [p[0], p[1]]));
    return (/** @type {number} */ dir, /** @type {number} */ i) => { const d = df.get(dir > 0 ? at.get(i) : i); return d == null ? 2 : d >= 0.2 ? 1 : d <= 0.01 ? 3 : 2; };
  };
  /** The caption at the top right of the mirror: shared peaks, then the specific ones (the tooltip of the plot says how they are read). */
  window.mirrorShared = (/** @type {HTMLElement} */ cv, /** @type {Bag} */ r) => {
    const sh = I18N.t("lib.plot.shared", { n: r.shared });
    if (r.spec == null) return sh;
    cv.title = I18N.t("lib.plot.specificTip"); return `${sh} · ${I18N.t("lib.plot.specific", { n: r.spec })}`;
  };
  window.mirrorLabels = (/** @type {CanvasRenderingContext2D} */ g, /** @type {Bag} */ e, /** @type {Bag} */ q, /** @type {Bag} */ r, /** @type {Bag} */ common) => {
    const dec = r.prec > 0 && q.hr ? 4 : 2;
    const side = (/** @type {number[]} */ mz, /** @type {number[]} */ it, /** @type {Set<number>} */ set, /** @type {number} */ dir) => {
      const top = it.reduce((a, b) => (b > a ? b : a), 0), rank = (/** @type {number} */ i) => (it[i] === top ? 0 : set.has(i) && it[i] >= 0.3 ? 1 : set.has(i) ? 2 : 3), kept = /** @type {number[][]} */ ([]), shown = new Set();
      mz.map((_, i) => i).filter(i => it[i] > (e.zoom ? 0.01 : 0.08)).sort((a, b) => rank(a) - rank(b) || it[b] - it[a]).forEach(i => {   // zoomed in there is room for the small peaks too
        const w = g.measureText(mz[i].toFixed(dec)).width + 6, x = e.X(mz[i]);
        if (x - w / 2 < e.ml - 28 || x + w / 2 > e.W - e.mr + 4 || kept.some(k => x - w / 2 < k[1] && x + w / 2 > k[0])) return;
        kept.push([x - w / 2, x + w / 2]); shown.add(i);
      });
      return shown;
    };
    return [side(q.mz, q.it, common.q, 1), side(r.mz, r.it, common.l, -1)];
  };
// MS1 spectrum: right click on a peak that was fragmented (a flag of the Full Scan) -> the library search of its MS2, one step. Several MS2 of the ion: the one closest in time
// to the spectrum (the nearest precursor within the scan that triggered them); the tooltip says which. An MS2 of the same ion is looked up in the DDA scan list of the file.
/** The MS2 (level 2 only) of the clicked peak, the closest in time to the spectrum; ties by precursor distance. @param {Bag} c */
const ms1Pick = c => {
  try {
    if (c.p.level !== 1 || !c.has || !window.DDA || !c.p._a) return null;
    const f = E.files[c.p.k]; if (!f) return null;
    const D = DDA.ready(f.k); if (!D) { DDA.preload(f.k); return null; }
    const mid = c.p.r0 != null ? (c.p.r0 + c.p.r1) / 2 : null;
    const hit = DDA.ms2For(c.p, c.m, c.p.duo == null || c.p._a.data[0].d.sid == null ? { rt: c.p.r0 != null ? [c.p.r0, c.p.r1] : [Infinity, -Infinity] } : undefined).filter((/** @type {Bag} */ h) => !D.lev || D.lev[h.j] === 2);
    if (!hit.length) return null;
    const rt = (/** @type {Bag} */ h) => (mid != null ? Math.abs(D.rt[h.j] - mid) : 0);
    hit.sort((/** @type {Bag} */ x, /** @type {Bag} */ y) => rt(x) - rt(y) || Math.abs(x.prec - c.m) - Math.abs(y.prec - c.m));
    if (!LIB.isHr(c.p) && !(c.p.duo != null && E.panels.find((/** @type {Bag} */ x) => x.id === c.p.duo && x.el))) return null;      // unit resolution searches through the linked MS2 panel
    return { D, j: hit[0].j, n: hit.length };
  } catch (e) { return null; }
};
if (typeof AZIONI !== "undefined") AZIONI.register({ id: "spec.libMs1", iconKey: "book", group: "ms2", order: 5, views: ["spec"], visible: (/** @type {Bag} */ c) => !!ms1Pick(c), needs: () => "lib",
  name: () => I18N.t("ctx.libSearch"), aria: (/** @type {Bag} */ c) => I18N.t("ctx.libMs1.aria", { mz: c.lab }),
  tip: (/** @type {Bag} */ c) => { const q = ms1Pick(c); return q ? I18N.t(q.n > 1 ? "ctx.libMs1.tipN" : "ctx.libMs1.tip", { rt: q.D.rt[q.j].toFixed(2), n: q.n }) : ""; },
  run: async (/** @type {Bag} */ c) => {
    const q = ms1Pick(c), f = E.files[c.p.k], f2 = f && window.DDA && DDA.ms2Item(f); if (!q || !f2) return;
    const s2 = c.p.duo != null ? E.panels.find((/** @type {Bag} */ x) => x.id === c.p.duo && x.el) : null;
    if (!LIB.isHr(c.p) && s2) {
      const sid = q.D.sid[q.j];
      if (!(await DDA.selectMs2(s2, sid))) return;
      const ready = () => !!(s2._a && s2._a.data && s2._a.data[0] && s2._a.data[0].d && s2._a.data[0].d.sid === sid && (!s2._a.data[0].f || s2._a.data[0].f.k === f2.k));
      for (let t = 0; t < 60 && !ready(); t++) await new Promise(r => setTimeout(r, 50));
      if (!ready()) { if (typeof toast === "function") toast(I18N.t("dda.slow")); return; }      // the scan did not arrive: say so, no search on the previous peaks      // wait for that scan's peaks, not the previous ones
      return LIB.searchFrom(s2);
    }      // unit resolution: its own search (Da tolerances)
    if (!LIB.isHr(c.p)) return;
    const j = await J(`api/scan?k=${f2.k}&sid=${q.D.sid[q.j]}` + (window.HR ? HR.q() : "")), prec = j.ion ?? j.prec ?? q.D.tgt[q.j], rt = q.D.rt[q.j];
    const peaks = j.mz.map((/** @type {number} */ m, /** @type {number} */ i) => [m, j.y[i]]).filter((/** @type {number[]} */ v) => v[1] > 0);
    LIB.whatIs({ k: f2.k }, { peaks, prec, pol: f2.polarity === "positive" ? 1 : f2.polarity === "negative" ? -1 : 0, f: f2, rt, title: I18N.t("ctx.libMs1.title", { file: f2.label || "", rt: rt.toFixed(2), scan: q.D.sid[q.j] }) });
  } });

// MS2 spectrum: right click -> «Save to My lab library» (CONT-MS2-TAG, #5927). The spectra are kept in this browser and written as one MSP file, «My lab», which the library engine imports like any other
// library (the same file name replaces the old one), so it is searched with the rest and stays on unless the user turns it off. A spectrum already saved (same file, precursor and time) is not added twice.
const LAB = { KEY: "mzlab.mylab.spectra", FILE: "My lab.msp", MAX: 500, PEAKS: 300 };
const labRead = () => { try { const a = JSON.parse(localStorage.getItem(LAB.KEY) || "[]"); return Array.isArray(a) ? a : []; } catch (_) { return []; } };
const labMsp = (/** @type {Bag[]} */ list) => list.map(x => x.msp ? `${x.msp}\n` : `Name: ${String(x.name).replace(/[\r\n]+/g, " ")}\nPrecursorMZ: ${x.prec}\nIon_mode: ${x.pol < 0 ? "N" : "P"}\nComments: ${String(x.note).replace(/[\r\n]+/g, " ")}\nNum Peaks: ${x.peaks.length}\n${x.peaks.map((/** @type {number[]} */ p) => `${p[0].toFixed(5)} ${p[1]}`).join("\n")}\n`).join("\n");
const say = (/** @type {string} */ k, /** @type {Bag} */ a = {}) => { if (typeof toast === "function") toast(I18N.t(k, a)); };
// the MSP editor (libreria-editor.js) opens «My lab» as the file it is, and gives back the text of each record it kept: from then on that text is the record
const labIndex = (/** @type {Bag[]} */ list) => LIB.call("add", { file: new File([labMsp(list)], LAB.FILE, { type: "text/plain" }) });
LIB.myLab = { count: () => labRead().length, file: () => new File([labMsp(labRead())], LAB.FILE, { type: "text/plain" }),
  async save(/** @type {string[]} */ texts, /** @type {Bag[]} */ rows) {
    const old = labRead(), next = rows.map((r, i) => ({ ...old[r.record - 1], name: r.name, msp: texts[i] }));
    localStorage.setItem(LAB.KEY, JSON.stringify(next));
    await labIndex(next);
  } };
async function labSave(/** @type {Bag} */ p) {
  const q = LIB.queryOf(p); if (!q || !q.prec || !q.peaks.length) { say("ctx.labSave.none"); return; }
  const top = q.peaks.reduce((/** @type {number} */ a, /** @type {number[]} */ v) => Math.max(a, v[1]), 0), peaks = q.peaks.slice().sort((/** @type {number[]} */ a, /** @type {number[]} */ b) => b[1] - a[1]).slice(0, LAB.PEAKS).sort((/** @type {number[]} */ a, /** @type {number[]} */ b) => a[0] - b[0]).map((/** @type {number[]} */ v) => [v[0], Math.max(1, Math.round(v[1] / top * 999))]);
  const file = (q.f && (q.f.label || q.f.file)) || "", rt = q.rt != null ? Math.round(q.rt * 100) / 100 : null, list = labRead();
  if (list.some(x => x.file === file && x.rt === rt && Math.abs(x.prec - q.prec) < 1e-4)) { say("ctx.labSave.dup"); return; }
  if (list.length >= LAB.MAX) { say("ctx.labSave.full", { n: LAB.MAX }); return; }
  const next = [...list, { name: `m/z ${q.prec.toFixed(4)}${rt != null ? ` RT ${rt}` : ""}`, note: file, file, rt, prec: q.prec, pol: q.pol, peaks }];
  try {
    localStorage.setItem(LAB.KEY, JSON.stringify(next));
    await labIndex(next);
    say("ctx.labSave.done", { n: next.length });
  } catch (e) { try { localStorage.setItem(LAB.KEY, JSON.stringify(list)); } catch (_) { /* quota: the list stays as it was */ } say("ctx.labSave.fail", { err: String(/** @type {Bag} */ (e).message || e) }); }
}
if (typeof AZIONI !== "undefined") AZIONI.register({ id: "spec.labSave", iconKey: "book", group: "lib", order: 3, views: ["spec"], visible: (/** @type {Bag} */ c) => c.p.level === 2,
  name: () => I18N.t("ctx.labSave"), tip: () => I18N.t("ctx.labSave.tip"), run: (/** @type {Bag} */ c) => labSave(c.p) });
})();
