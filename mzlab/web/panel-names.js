// @ts-strict
// @ts-noany
// @ts-check
// File names and metadata of the images / Excel files a panel saves, split from pannelli.js (classic script, shared globals).
// ---- names and metadata of the saved images / Excel files
const fname = (/** @type {unknown} */ t) => String(t).replace(/[^\w.+\-]+/g, "_").replace(/^_+|_+$/g, "");
/** The name of a sample inside the name of a file: whole, a long one without its middle. The runs of a series differ at the end. @param {string} t */
const shortName = t => (t.length > 40 ? t.slice(0, 20) + "__" + t.slice(-18) : t);
/** @param {Pannello} p @returns {MzFile[]} */
function plotFiles(p) {
  const a = p._a, seen = /** @type {Map<number, MzFile>} */ (new Map());
  (a && a.sr ? a.sr.map((/** @type {Bag} */ s) => E.files[s.k]) : a && a.data ? a.data.map((/** @type {Bag} */ x) => x.f) : a && a.f ? [a.f] : []).forEach((/** @type {MzFile} */ f) => { if (f) seen.set(f.k, f); });
  return [...seen.values()];
}
/** The files an image names: also the reference of a difference map and the spectra under the first UV one. @param {Pannello} p @returns {MzFile[]} */
function imageFiles(p) {
  const a = p._a || {};
  return [...new Set(a.uvd ? a.uvd.ser.map((/** @type {Bag} */ s) => E.files[s.k]) : a.map && a.ref ? [a.f, a.ref] : plotFiles(p))].filter(Boolean);
}
/** A unit window is named by its two edges, as the chart writes it: its centre is a mass nobody asked for. */
function ionName(/** @type {Pannello} */ p, /** @type {number} */ v) {
  const w = (p.traces || []).find((/** @type {Traccia} */ t) => t.mz === v)?.w;
  return w != null && w >= 0.05 ? (v - w).toFixed(1) + "-" + (v + w).toFixed(1) : +v.toFixed(mzd(p));
}
function plotName(/** @type {Pannello} */ p) {
  const fs = imageFiles(p), a = p._a;
  const ft = fs.length === 1 ? (fs[0].type === "sample" && fs[0].time != null ? "t" + fs[0].time : shortName(fname(fs[0].label))) : fs.length ? I18N.t("export.file.files", { n: fs.length }) : "";
  const mzs = a && a.sr ? [...new Set(a.sr.map((/** @type {Bag} */ s) => s.mz).filter((/** @type {number} */ v) => v != null))] : [];
  const trs = a && a.sr && p.type === "mrm" ? [...new Set(a.sr.map((/** @type {Bag} */ s) => s.ion))] : [];
  const lst = (/** @type {any[]} */ arr, /** @type {(v: any) => any} */ f) => arr.length <= 3 ? arr.map(f).join("+") : I18N.t("export.file.ions", { n: arr.length });
  const rtm = p.r0 != null ? "RT" + ((p.r0 + p.r1) / 2).toFixed(1) : "";
  let parts;
  const pr = p.prec != null && p.prec !== "" ? "prec" + +(+p.prec).toFixed(2) : "";  // the ion a panel belongs to is in its file name too
  if (p.type === "chrom") parts = [kindUp(p) + (p.kind === "pda" && p.mz0 != null ? "-" + p.mz0 + (p.mz1 != null && p.mz1 !== p.mz0 ? "-" + p.mz1 : "") + "nm" : ""), pr, ft];
  else if (p.type === "xic") parts = ["XIC", mzs.length ? "m-z" + lst(mzs, (/** @type {number} */ v) => ionName(p, v)) : "", ft];
  else if (p.type === "mrm") parts = ["MRM", trs.length ? lst(trs, (/** @type {string} */ v) => String(v).replace(">", "-")) : "", ft];
  else if (p.type === "spec") parts = [p.uv ? "UV" : p.level > 1 ? I18N.t("export.file.spectrumMsn", { n: p.level }) : I18N.t("export.file.spectrum"), fs.length > 1 ? I18N.t("export.file.overlaid") + "_" + ft : ft, p.level > 1 ? pr : "", rtm];
  else parts = [I18N.t("export.file.map"), ft];
  if (p.title && p.title[0] !== "@") parts = [p.title, ft];  // a title typed by the student names the file; the default titles are codes
  return fname(parts.filter(Boolean).join("_")).slice(0, 90) || I18N.t("export.file.chart");
}
/** What was done to the measured signal, for the caption and the metadata of an image. @param {Pannello} p @returns {string[]} */
function plotCorr(p) {
  const d = [];
  if (ibOf(p)) d.push(I18N.t("export.desc.ibk", { text: ibkText(ibOf(p)) }));
  else if (p.fondo && (p.fondo.mode === "auto" || FONDOPOLY.is(p.fondo))) d.push(I18N.t("export.desc.fondoAuto", { text: fondoText(p) }));
  if (window.SUBREF && SUBREF.text(p)) d.push(SUBREF.text(p));
  if (window.AMPLI && AMPLI.text(p)) d.push(AMPLI.text(p));         // amplified stretches: the image says it, the data stay as measured
  return d;
}
function plotMeta(/** @type {Pannello} */ p) {
  const a = p._a || {}, fs = imageFiles(p), d = [];
  d.push({ chrom: I18N.t("export.desc.chrom", { kind: kindUp(p) }), xic: "XIC (" + p.traces.map((/** @type {Traccia} */ t) => t.w == null ? t.mz + " " + xicTolText([t], p) : (t.mz - t.w).toFixed(mzd(p)) + "-" + (t.mz + t.w).toFixed(mzd(p))).join("; ") + ")", mrm: I18N.t("export.desc.mrm"), spec: I18N.t("export.desc.spec", { ms: "MS" + (p.level || 1) }), map: I18N.t("export.desc.map") }[p.type] || p.type);
  const mzs = a.sr ? [...new Set(a.sr.map((/** @type {Bag} */ s) => s.mz).filter((/** @type {number} */ v) => v != null))] : [];
  if (mzs.length) d.push("m/z " + mzs.map(v => v.toFixed(mzd(p))).join(", "));
  if (p.type === "spec" && p.r0 != null) d.push(`RT ${p.r0.toFixed(2)}-${/** @type {number} */ (p.r1).toFixed(2)} min`);
  d.push(...plotCorr(p));
  if (a.x0 != null) d.push(I18N.t("export.desc.axis", { a: a.x0.toFixed(p.type === "spec" ? 1 : 2), b: a.x1.toFixed(p.type === "spec" ? 1 : 2) }));
  return [["Title", ptitleP(p) || I18N.t("export.meta.chart")], ["Description", d.join("; ")], ["Plot type", p.type + (p.kind ? " " + p.kind : "")], ["Source", fs.map(f => f.label).join(", ")]];
}
