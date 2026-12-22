// @ts-check
// Mass calibration check of a high-resolution file (TIC menu «Check calibration (contaminants)…», azione chrom.masscal in composizione.js): asks api/masscal for the
// mass error of the contaminant ions that stay in the MS1 scans (massacc/1, the Rust engine; the lab list contaminanti.json) and shows it as a table, two charts
// (error against m/z or against RT, one at a time, with its data table) and a large headline: the offset, coloured by the user's threshold. Intro, trend and limits are a
// tooltip, threshold and intensity sit behind the gear, the table is folded. Numbers only: the threshold colours the errors, it never hides a result. Loaded on first use.
const T = (/** @type {string} */ k, /** @type {Record<string, unknown>} */ p = {}) => I18N.t(k, p);
const KEY = () => (NOMI.KEY("masscal"));
const MIN_REFS = 3;                                       // as the step: fewer references are listed but no offset is given
const COLS = ["masscal.col.ion", "masscal.col.mz", "masscal.col.obs", "masscal.col.err", "masscal.col.scans", "masscal.col.int", "masscal.col.rt"];
const W = 640, H = 260, M = { l: 46, r: 12, t: 12, b: 34 };

/** @typedef {{ name: string, mz: number, rt: number, err_ppm: number, intensity: number, scans: number, outlier: boolean }} Point */
/** @typedef {{ polarity: number, n_refs: number, assessable: boolean, offset_ppm: number | null, spread_ppm: number | null, model: string | null, coef: Record<string, number> | null, points: Point[] }} FileReport */

/** the settings kept between visits: { thr, minInt } */
function saved() {
  try { const v = JSON.parse(localStorage.getItem(KEY()) || "{}"); return { thr: v.thr > 0 ? +v.thr : 3, minInt: v.minInt >= 0 ? +v.minInt : 1e4 }; } catch (_) { return { thr: 3, minInt: 1e4 }; }
}
/** @param {{ thr: number, minInt: number }} s */
function keep(s) { try { localStorage.setItem(KEY(), JSON.stringify(s)); } catch (_) { /* private window: the settings stay for this panel only */ } }

/** @param {number} v @param {number} d */
const fx = (v, d) => (Number.isFinite(v) ? v.toFixed(d) : "–");
/** a signed ppm @param {number} v */
const sg = v => (Number.isFinite(v) ? (v > 0 ? "+" : v < 0 ? "−" : "") + Math.abs(v).toFixed(2) : "–");

/**
 * The scatter of the error against `xs`, with the threshold lines; the points past the threshold are diamonds in the second colour (shape and colour).
 * @param {{ xs: number[], ys: number[], names: string[], thr: number, xl: string, title: string }} o
 */
function plot(o) {
  const ymax = maxOf(o.ys.map(Math.abs), o.thr) * 1.15 || 1;
  const lo = minOf(o.xs), hi = maxOf(o.xs), span = hi > lo ? hi - lo : 1;
  const px = (/** @type {number} */ x) => M.l + (hi > lo ? (x - lo) / span : 0.5) * (W - M.l - M.r);
  const py = (/** @type {number} */ y) => M.t + (1 - (y + ymax) / (2 * ymax)) * (H - M.t - M.b);
  const yt = [-ymax, -ymax / 2, 0, ymax / 2, ymax].map(v => `<text x="${M.l - 6}" y="${py(v) + 4}" text-anchor="end" class="mc-tk">${fx(v, 1)}</text>`).join("");
  const xt = [0, 1, 2, 3, 4].map(i => { const v = lo + (span * i) / 4; return `<text x="${px(v)}" y="${H - M.b + 16}" text-anchor="middle" class="mc-tk">${fx(v, span < 20 ? 2 : 0)}</text>`; }).join("");
  const dots = o.xs.map((x, i) => {
    const y = o.ys[i], out = Math.abs(y) > o.thr, cx = px(x), cy = py(y), tip = `<title>${EH(o.names[i])}: ${sg(y)} ppm</title>`;
    return out ? `<path d="M${cx} ${cy - 6}L${cx + 6} ${cy}L${cx} ${cy + 6}L${cx - 6} ${cy}Z" class="mc-out">${tip}</path>` : `<circle cx="${cx}" cy="${cy}" r="4.5" class="mc-in">${tip}</circle>`;
  }).join("");
  const line = (/** @type {number} */ v, /** @type {string} */ c) => `<line x1="${M.l}" x2="${W - M.r}" y1="${py(v)}" y2="${py(v)}" class="${c}"/>`;
  return `<svg viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" class="mc-plot">${line(0, "mc-zero")}${line(o.thr, "mc-thr")}${line(-o.thr, "mc-thr")}
    <rect x="${M.l}" y="${M.t}" width="${W - M.l - M.r}" height="${H - M.t - M.b}" class="mc-box"/>${yt}${xt}${dots}
    <text x="${(W + M.l - M.r) / 2}" y="${H - 4}" text-anchor="middle" class="mc-ax">${EH(o.xl)}</text>
    <text transform="translate(12 ${(H - M.b + M.t) / 2}) rotate(-90)" text-anchor="middle" class="mc-ax">${EH(T("masscal.ax.err"))}</text></svg>`;
}

/** @param {FileReport} f @param {string} file */
function csv(f, file) {
  // a leading ' when a spreadsheet would run the name as a formula (csv_safe of the engine, #4920)
  const q = (/** @type {string} */ s) => '"' + (/^[=+\-@\t\r]/.test(s) ? "'" : "") + s.replace(/"/g, '""') + '"';
  const head = ["file", "ion", "theoretical_mz", "observed_mz", "error_ppm", "scans", "intensity", "rt_min"].join(",");
  return [head, ...f.points.map(p => [q(file), q(p.name), p.mz.toFixed(6), (p.mz * (1 + p.err_ppm * 1e-6)).toFixed(6), p.err_ppm.toFixed(3), p.scans, p.intensity, p.rt.toFixed(3)].join(","))].join("\n") + "\n";
}

/** the polarity switch of a switching file: one button per entry (positive first), the shown one pressed; a single-polarity file has none
 * @param {HTMLElement} box @param {FileReport[]} reps @param {FileReport | null} rep @param {(f: FileReport) => void} pick */
function polSwitch(box, reps, rep, pick) {
  box.hidden = reps.length < 2; box.replaceChildren();
  if (box.hidden) return;
  for (const f of reps) {
    const b = document.createElement("button"); b.type = "button"; b.className = "bt tgl" + (f === rep ? " on" : ""); b.setAttribute("aria-pressed", String(f === rep));
    b.title = T("masscal.pol.tip"); b.textContent = T(f.polarity > 0 ? "masscal.pol.pos" : "masscal.pol.neg"); b.onclick = () => pick(f);
    box.append(b);
  }
}

/** the x axis of the one plot: m/z or RT, the shown one pressed
 * @param {HTMLElement} box @param {string} cur @param {(a: string) => void} pick */
function axisSwitch(box, cur, pick) {
  box.replaceChildren();
  for (const [a, lab, tip] of [["mz", T("masscal.axis.mz"), T("masscal.axis.mz.tip")], ["rt", T("masscal.axis.rt"), T("masscal.axis.rt.tip")]]) {
    const b = document.createElement("button"); b.type = "button"; b.className = "bt tgl" + (a === cur ? " on" : ""); b.setAttribute("aria-pressed", String(a === cur));
    b.dataset.axis = a; b.title = tip; b.textContent = lab; b.onclick = () => pick(a);
    box.append(b);
  }
}

/** the headline: the offset large, coloured by the threshold (within / beyond), and one muted line with spread and count; few ions: the plain sentence
 * @param {HTMLElement} sum @param {FileReport} rep @param {number} thr */
function headline(sum, rep, thr) {
  const n = rep.points.length;
  if (!rep.assessable || rep.offset_ppm == null) { sum.className = "mc-sum"; sum.textContent = T("masscal.sum.few", { n, min: MIN_REFS }); return; }
  sum.className = "mc-sum " + (Math.abs(rep.offset_ppm) <= thr ? "mc-good" : "mc-warn");
  sum.innerHTML = h`<span class="mc-big">${T("masscal.big", { off: sg(rep.offset_ppm) })}</span> <span class="mc-sub">${T("masscal.sum", { n, spread: fx(rep.spread_ppm ?? NaN, 2) })}</span>`;
}

/** the tooltip of the ⓘ button: what the check reads, the trend of the fit, its limits */
function about(/** @type {FileReport | null} */ rep) {
  const c = rep && rep.coef, out = [T("masscal.intro")];
  if (c && "slope_ppm_per_100_mz" in c) out.push("slope_ppm_per_min" in c ? T("masscal.trend", { mz: sg(c.slope_ppm_per_100_mz), rt: sg(c.slope_ppm_per_min), model: rep && rep.model })
    : T("masscal.trend.mz", { mz: sg(c.slope_ppm_per_100_mz), model: rep && rep.model }));
  out.push(T("masscal.limits"));
  return out.join("\n\n");
}

/** the rows of the folded table @param {Point[]} pts @param {number} thr */
const tableRows = (pts, thr) => pts.map(p => `<tr><th scope="row">${EH(p.name)}</th><td>${fx(p.mz, 5)}</td><td>${fx(p.mz * (1 + p.err_ppm * 1e-6), 5)}</td>
      <td class="${Math.abs(p.err_ppm) > thr ? "mc-hi" : ""}">${sg(p.err_ppm)}${Math.abs(p.err_ppm) > thr ? ` <span aria-hidden="true">◆</span><span class="sr-only">${EH(T("masscal.beyond"))}</span>` : ""}</td>
      <td>${p.scans}</td><td>${p.intensity.toExponential(2)}</td><td>${fx(p.rt, 2)}</td></tr>`).join("");

const INFO = '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true" focusable="false"><circle cx="8" cy="8" r="6"/><path d="M8 7.2v3.6M8 5.2v.1"/></svg>';

/** @param {number} k index of the file in E.files */
export async function open(k) {
  const file = E.files[k];
  if (!file) return;
  const opener = /** @type {HTMLElement | null} */ (document.activeElement);
  const old = document.getElementById("masscal"); if (old) old.remove();
  const set = saved();
  const d = document.createElement("dialog"); d.id = "masscal"; d.className = "tdati masscal"; d.setAttribute("aria-labelledby", "masscal-h");
  d.innerHTML = h`<div class="td-hd"><h3 id="masscal-h">${T("masscal.title", { file: file.label })}</h3><button type="button" class="bt" data-mc="x" aria-label="${T("masscal.close")}" title="${T("masscal.close")}">&times;</button></div>
    <div class="mc-top"><p id="mc-sum" class="mc-sum" role="status" aria-live="polite"></p>
      <button type="button" class="bt" data-mc="info" aria-label="${T("masscal.info")}">${raw(INFO)}</button>
      <button type="button" class="bt" data-mc="gear" aria-expanded="false" aria-controls="mc-set" aria-label="${T("masscal.set")}" title="${T("masscal.set")}">${raw(AZIONI_ICONE.svg("gear"))}</button></div>
    <div id="mc-set" class="mc-ctl" hidden><label>${raw(T("masscal.thr", { input: `<input id="mc-thr" data-num=">0" value="${set.thr}" aria-label="${EH(T("masscal.thr", { input: "" }))}">` }))}</label>
      <label>${raw(T("masscal.minint", { input: `<input id="mc-int" data-num="0:" value="${set.minInt}" aria-label="${EH(T("masscal.minint", { input: "" }))}">` }))}</label>
      <button type="button" class="go" data-mc="run">${T("masscal.run")}</button></div>
    <div class="mc-ctl"><div id="mc-pol" class="mc-sw" role="group" aria-label="${T("masscal.pol")}" hidden></div><div id="mc-axis" class="mc-sw" role="group" aria-label="${T("masscal.axis")}"></div></div>
    <div id="mc-out"></div>
    <div class="td-ft"><button type="button" class="go" data-mc="csv" disabled>${T("masscal.csv")}</button><button type="button" class="go" data-mc="x">${T("masscal.close")}</button></div>`;
  document.body.appendChild(d);
  const $ = (/** @type {string} */ s) => /** @type {HTMLElement} */ (d.querySelector(s));
  const close = () => { d.close(); d.remove(); if (opener && document.contains(opener)) opener.focus(); };
  d.querySelectorAll('[data-mc="x"]').forEach(b => { /** @type {HTMLElement} */ (b).onclick = close; });
  d.addEventListener("cancel", e => { e.preventDefault(); close(); });
  /** @type {FileReport | null} */ let rep = null;
  /** @type {FileReport[]} */ let reps = [];            // one entry per polarity of a switching file (massacc/1), positive first
  const thrNow = () => { const v = numIt(/** @type {HTMLInputElement} */ ($("#mc-thr")).value); return v > 0 ? v : 3; };
  let rep0 = 0, axis = "mz", tblOpen = false;              // the polarity chosen (kept when the check runs again), the x axis of the one plot, the table unfolded
  const gear = $('[data-mc="gear"]');
  gear.onclick = () => { const on = $("#mc-set").hidden; $("#mc-set").hidden = !on; gear.setAttribute("aria-expanded", String(on)); };
  const axes = () => axisSwitch($("#mc-axis"), axis, a => { axis = a; draw(); });
  function draw() {
    const out = $("#mc-out"), sum = $("#mc-sum"), btn = /** @type {HTMLButtonElement} */ ($('[data-mc="csv"]'));
    btn.disabled = !rep || !rep.points.length;
    $('[data-mc="info"]').title = about(rep);
    polSwitch($("#mc-pol"), reps, rep, f => { rep = f; rep0 = f.polarity; draw(); }); axes();
    if (!rep || !rep.points.length) { out.innerHTML = ""; sum.className = "mc-sum"; sum.textContent = T("masscal.none"); return; }
    const thr = thrNow(), pts = [...rep.points].sort((a, b) => a.mz - b.mz), n = pts.length;
    headline(sum, rep, thr);
    const errs = pts.map(p => p.err_ppm), names = pts.map(p => p.name);
    const p = axis === "mz" ? { key: "masscal.plot.mz", xs: pts.map(q => q.mz), xl: "m/z" } : { key: "masscal.plot.rt", xs: pts.map(q => q.rt), xl: T("masscal.col.rt") };
    const nOut = errs.filter(e => Math.abs(e) > thr).length, t = fx(thr, thr % 1 ? 1 : 0);
    out.innerHTML = h`<figure class="mc-fig"><div data-plot="0">${raw(plot({ xs: p.xs, ys: errs, names, thr, xl: p.xl, title: T(p.key) }))}</div>
      <figcaption class="mc-leg"><span><svg width="10" height="10" aria-hidden="true"><circle cx="5" cy="5" r="4" class="mc-in"/></svg> ${T("masscal.leg.in", { thr: t, n: n - nOut })}</span>
      <span><svg width="12" height="12" aria-hidden="true"><path d="M6 1L11 6L6 11L1 6Z" class="mc-out"/></svg> ${T("masscal.leg.out", { thr: t, n: nOut })}</span></figcaption></figure>
      <details class="mc-tbl"${raw(tblOpen ? " open" : "")}><summary>${T("masscal.table", { n })}</summary><div class="td-sc" tabindex="0" role="region" aria-label="${T("masscal.title", { file: file.label })}"><table><caption class="sr-only">${T("masscal.title", { file: file.label })}</caption>
      <thead><tr>${raw(COLS.map(c => `<th scope="col">${EH(T(c))}</th>`).join(""))}</tr></thead><tbody>${raw(tableRows(pts, thr))}</tbody></table></div></details>`;
    /** @type {HTMLDetailsElement} */ (out.querySelector("details.mc-tbl")).ontoggle = e => { tblOpen = /** @type {HTMLDetailsElement} */ (e.target).open; };
    const svg = out.querySelector('[data-plot="0"] svg');
    if (!svg || !window.TDATI) return;
    svg.setAttribute("aria-label", T(p.key));
    TDATI.describe(/** @type {any} */ (svg), T("masscal.plot.desc", { title: T(p.key), n, a: sg(minOf(errs)), b: sg(maxOf(errs)) }));
    TDATI.addButton(/** @type {any} */ (svg), () => ({ title: T(p.key), head: [T("masscal.col.ion"), p.xl, T("masscal.col.err")], rowHeader: true, rows: pts.map((q, j) => [q.name, TDATI.num(p.xs[j], 4), TDATI.num(q.err_ppm, 3)]) }));
  }

  async function run() {
    const s = { thr: thrNow(), minInt: Math.max(0, numIt(/** @type {HTMLInputElement} */ ($("#mc-int")).value) || 0) };
    keep(s);
    $("#mc-sum").className = "mc-sum"; $("#mc-sum").textContent = T("masscal.busy"); $("#mc-out").innerHTML = ""; rep = null; reps = [];
    try {
      const r = await fetch(`api/masscal?k=${k}&min_intensity=${s.minInt}`), j = await r.json();
      if (!r.ok) throw I18N.err(j);
      reps = [...(j.files || [])].sort((a, b) => b.polarity - a.polarity); rep = reps.find(f => f.polarity === rep0) || reps[0] || null;
    } catch (e_) { const e = /** @type {Error} */ (e_); $("#mc-sum").innerHTML = h`<span class="fail">${e.message}</span>`; $('[data-mc="csv"]').setAttribute("disabled", ""); return; }
    draw();
  }
  $('[data-mc="run"]').onclick = run;
  $("#mc-thr").addEventListener("change", () => { keep({ thr: thrNow(), minInt: saved().minInt }); draw(); });
  $('[data-mc="csv"]').onclick = () => { if (rep) dl(`mass-calibration-${String(file.label).replace(/[^\w.-]+/g, "_")}${reps.length > 1 ? (rep.polarity > 0 ? "-pos" : "-neg") : ""}.csv`, csv(rep, String(file.label)), "text/csv"); };
  d.showModal();
  $('[data-mc="x"]').focus();
  await run();
}
