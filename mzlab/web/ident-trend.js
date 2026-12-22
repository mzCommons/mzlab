// @ts-strict
// The precursor of the spectrum across the open files, next to the spectrum line of the Libraries tab (LIB-TREND-SPARK): one small mark per file, in the order of the
// file list. The areas and verdicts are the engine's (`api/rawxic`, the same rows as `mzlab-cli raw xic FILE... --mz M --rt A,B --da D`); nothing is integrated here.
// Information only: no score, level or order depends on it. Shown with at least two comparable files.
import { idOf } from "./ident-controlli.js";

/** Half of the RT window around the spectrum (min). */
const HALF_RT = 0.25;
/** Files asked at the same time, and the pause before asking, so that stepping through the scans does not read every file at each step. */
const AT_ONCE = 3, PAUSE = 350;
/** @typedef {{ name: string, blank: boolean, area: number | null, verdict: string }} Point */
/** @type {Map<string, Promise<{ area: number | null, verdict: string }>>} */
const memo = new Map();
let seq = 0;

// a file whose MS1 has a chromatogram: not product ion, MRM or infusion (the registry says which); an unknown type is tried
const ms1Trace = (/** @type {string} */ kind) => { const e = ESP.voce(kind); return !e || (e.spettri && !e.unico && !e.nodi); };
/** The files with survey scans in the polarity of the spectrum, in the order of the list: one per sample (its MS2 and MRM entries hold no MS1 trace). */
export function filesOf(/** @type {any} */ q, /** @type {any[]} */ files) {
  const pol = q.f.polarity, known = (/** @type {string} */ p) => !!p && p !== "unknown";
  return files.filter(f => f && !f.gone && ms1Trace(f.kind) && (!known(pol) || !known(f.polarity) || f.polarity === pol));
}

/** The question asked to every file: the window of the search tolerance around the precursor, and the RT window around the spectrum. */
export function question(/** @type {any} */ q, /** @type {{ v: number, unit: string }} */ prof) {
  const da = Math.min(5, Math.max(0.001, prof.unit === "ppm" ? q.prec * prof.v / 1e6 : prof.v));
  return { mz: Number(q.prec.toFixed(5)), da: Number(da.toFixed(5)), a: Math.max(0, q.rt - HALF_RT).toFixed(3), b: (q.rt + HALF_RT).toFixed(3) };
}

/** The engine's row of one file. «Nothing» is an area of zero; a file that gives no answer has none. A failed request is asked again next time. */
function areaOf(/** @type {any} */ f, /** @type {ReturnType<typeof question>} */ w) {
  const url = `api/rawxic?k=${f.k}&mz=${w.mz}&rt=${w.a},${w.b}&da=${w.da}`, key = `${idOf(f)}|${url}`, none = { area: null, verdict: "no_data" };
  const old = memo.get(key); if (old) return old;
  const p = fetch(url).then(r => r.json()).then(j => {
    const r = j && !j.error && Array.isArray(j.rows) ? j.rows[0] : null;
    if (!r) { memo.delete(key); return none; }
    return { verdict: String(r.verdict), area: r.verdict === "nothing" ? 0 : r.verdict !== "no_data" && Number.isFinite(r.area) ? Number(r.area) : null };
  }).catch(() => { memo.delete(key); return none; });
  memo.set(key, p); if (memo.size > 2000) memo.delete(String(memo.keys().next().value));
  return p;
}

const W = 132, H = 26, PAD = 5;
/** The curve: a disc for a sample, an open square for a blank, a cross where there is no value; the line stops at a missing value. */
export function sparkSvg(/** @type {Point[]} */ pts, /** @type {string} */ label) {
  const top = pts.reduce((m, p) => Math.max(m, p.area || 0), 0) || 1, w = Math.min(320, Math.max(W, pts.length * 9)), step = pts.length > 1 ? (w - 2 * PAD) / (pts.length - 1) : 0;
  const X = (/** @type {number} */ i) => (PAD + i * step).toFixed(1), Y = (/** @type {number} */ v) => (H - PAD - v / top * (H - 2 * PAD)).toFixed(1);
  let path = "", pen = false;
  pts.forEach((p, i) => { if (p.area == null) { pen = false; return; } path += `${pen ? "L" : "M"}${X(i)} ${Y(p.area)}`; pen = true; });
  const mark = (/** @type {Point} */ p, /** @type {number} */ i) => {
    const x = Number(X(i));
    if (p.area == null) { const y = H - PAD; return `<path class="no" data-mark="none" d="M${x - 2.5} ${y - 2.5}l5 5m0 -5l-5 5"/>`; }
    const y = Number(Y(p.area));
    return p.blank ? `<rect class="blk" data-mark="blank" x="${x - 3}" y="${(y - 3).toFixed(1)}" width="6" height="6"/>` : `<circle class="smp" data-mark="sample" cx="${x}" cy="${y}" r="2.8"/>`;
  };
  return h`<svg id="idn-trend-svg" width="${w}" height="${H}" viewBox="0 0 ${w} ${H}" role="img" aria-label="${label}"><path class="ln" d="${path}"/>${raw(pts.map(mark).join(""))}</svg>`;
}

const css = `#idn-trend svg{overflow:visible;flex:none}#idn-trend .ln{fill:none;stroke:var(--muted);stroke-width:1}#idn-trend .smp{fill:var(--accent)}#idn-trend .blk{fill:var(--panel,var(--bg));stroke:var(--ink);stroke-width:1.2}#idn-trend .no{fill:none;stroke:var(--muted);stroke-width:1.2}`;
const VERDICT = /** @type {Record<string, () => string>} */ ({ peak: () => I18N.t("bn.idn.tr.peak"), trace: () => I18N.t("bn.idn.tr.trace"), nothing: () => I18N.t("bn.idn.tr.nothing"), no_data: () => I18N.t("bn.idn.tr.noData") });

/** Draws the points in the slot, with the numbers behind the «Data table» button. */
function draw(/** @type {HTMLElement} */ slot, /** @type {Point[]} */ pts, /** @type {ReturnType<typeof question>} */ w) {
  if (!document.getElementById("idn-trend-css")) { const st = document.createElement("style"); st.id = "idn-trend-css"; st.textContent = css; document.head.appendChild(st); }
  const smp = pts.filter(p => !p.blank), blk = pts.filter(p => p.blank), found = (/** @type {Point[]} */ l) => l.filter(p => p.verdict === "peak").length;
  const text = I18N.t("bn.idn.tr.sum", { n: found(smp), of: smp.length }) + (blk.length ? " · " + I18N.t("bn.idn.tr.blanks", { n: found(blk), of: blk.length }) : "");
  const tip = I18N.t("bn.idn.tr.tip", { mz: w.mz.toFixed(4), da: w.da, a: Number(w.a).toFixed(2), b: Number(w.b).toFixed(2) });
  slot.innerHTML = h`<span class="muted" title="${tip}">${I18N.t("bn.idn.tr.head")}</span>${raw(sparkSvg(pts, `${tip}. ${text}`))}<span id="idn-trend-sum" title="${tip}">${text}</span>`;
  slot.hidden = false;
  const TD = /** @type {any} */ (window).TDATI, svg = slot.querySelector("svg");
  if (TD && svg) TD.addButton(svg, () => ({ title: tip, rowHeader: true, head: [I18N.t("bn.idn.tr.file"), I18N.t("bn.idn.tr.type"), I18N.t("bn.idn.tr.area"), I18N.t("bn.idn.tr.found")],
    rows: pts.map(p => [p.name, I18N.t(p.blank ? "bn.idn.tr.blank" : "bn.idn.tr.sample"), p.area == null ? "" : TD.num(p.area, 4), (VERDICT[p.verdict] || VERDICT.no_data)()]) }));
}

/** Fills `#idn-trend` of the tab for the spectrum `q`: hidden with fewer than two files; an answer that arrives after another spectrum was chosen is dropped. */
export async function mountTrend(/** @type {HTMLElement} */ b, /** @type {any} */ q, /** @type {any} */ prof) {
  const mine = ++seq, slot = /** @type {HTMLElement | null} */ (b.querySelector("#idn-trend"));
  if (!slot) return;
  slot.hidden = true; slot.textContent = "";
  if (!q || !q.f || !(q.prec > 0) || q.rt == null || typeof E === "undefined") return;
  const files = filesOf(q, /** @type {any[]} */ (E.files)); if (files.length < 2) return;
  const w = question(q, prof), late = () => mine !== seq || !slot.isConnected;
  if (!memo.has(`${idOf(files[0])}|api/rawxic?k=${files[0].k}&mz=${w.mz}&rt=${w.a},${w.b}&da=${w.da}`)) { await new Promise(r => setTimeout(r, PAUSE)); if (late()) return; }
  const S = /** @type {any} */ (window).SAMPLES_DOC, pts = /** @type {Point[]} */ (new Array(files.length));
  let next = 0;
  const work = async () => {
    while (next < files.length && !late()) {
      const i = next++, f = files[i], r = await areaOf(f, w);
      pts[i] = { name: String(f.label || f.name || f.file || i + 1), blank: (S ? S.kindOf(f) : f.type) === "blank", ...r };
    }
  };
  await Promise.all(Array.from({ length: AT_ONCE }, work));
  if (!late()) draw(slot, pts, w);
}
