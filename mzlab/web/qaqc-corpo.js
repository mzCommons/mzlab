// @ts-strict
"use strict";
// QA/QC panel, second half: the measures of the series and the drawing of the panel. Read by loadScript() the first time qaqc.js needs it; the state
// (ions, threshold, window) and the last results stay in qaqc.js (QAQC.state, QAQC.results), which the workflow file and the report read.
// the two small charts under a control ion: one mark per file, joined in the order of the series
const QAQC_CHART = (() => {
  // circle, square, diamond, triangle, cross: not only colour
  const MARK = { sample: "c", blank: "s", qc: "d", standard: "t", dark: "x" };
  const t = (k, p) => I18N.t(k, p);
  const eh = s => EH(s == null ? "" : s);
  const fmt = (v, d = 2) => I18N.sci(v, d);
  function mark(kind, x, y, col, lab) {
    const s = 3.6;
    const a = `fill="${col}" stroke="var(--ink)" stroke-width=".6"`;
    const g = kind === "s" ? `<rect x="${x - s}" y="${y - s}" width="${2 * s}" height="${2 * s}" ${a}/>`
      : kind === "d" ? `<path d="M${x} ${y - s - 1}L${x + s + 1} ${y}L${x} ${y + s + 1}L${x - s - 1} ${y}Z" ${a}/>`
      : kind === "t" ? `<path d="M${x} ${y - s - 1}L${x + s + 1} ${y + s}L${x - s - 1} ${y + s}Z" ${a}/>`
      : kind === "x" ? `<path d="M${x - s} ${y - s}L${x + s} ${y + s}M${x + s} ${y - s}L${x - s} ${y + s}" stroke="${col}" stroke-width="2" fill="none"/>`
      : `<circle cx="${x}" cy="${y}" r="${s}" ${a}/>`;
    return `<g>${lab ? `<title>${eh(lab)}</title>` : ""}${g}</g>`;
  }
  // one value per file along the order of the series; `lines`: [{label, vals, color, dash}], roles of the files for the shape of the marks; with
  // `opt.xs` (one x per file, null = left out) the x axis is that value (`opt.xlab`, ends written) and each line joins its points in x order
  function chart(title, lines, roles, ylab, opt = {}) {
    const W = 300, H = 120, L = 38, R = 6, T = 8, B = 20, n = roles.length, xs = opt.xs;
    const all = lines.flatMap(l => l.vals.filter((v, i) => !xs || (xs[i] != null && isFinite(xs[i])))).filter(v => v != null && isFinite(v));
    const xv = xs ? xs.filter(v => v != null && isFinite(v)) : [];
    if (!all.length || (xs ? xv.length < 1 : n < 2)) return "";
    let lo = minOf(all), hi = maxOf(all);
    if (lo === hi) { lo -= 1; hi += 1; }
    const pad = (hi - lo) * 0.08, yf = opt.yfmt || (v => fmt(v, 2)); lo -= pad; hi += pad;
    let x0 = xv.length ? minOf(xv) : 0, x1 = xv.length ? maxOf(xv) : 1;
    if (x0 === x1) { x0 -= 1; x1 += 1; }
    const X = xs ? (/** @type {number} */ i) => L + ((xs[i] - x0) * (W - L - R)) / (x1 - x0) : (/** @type {number} */ i) => L + (n === 1 ? 0 : (i * (W - L - R)) / (n - 1)), Y = v => T + (1 - (v - lo) / (hi - lo)) * (H - T - B);
    let s = `<svg class="qq-chart" viewBox="0 0 ${W} ${H}" role="img" aria-label="${eh(title)}"><title>${eh(title)}</title>`;
    s += `<line x1="${L}" y1="${H - B}" x2="${W - R}" y2="${H - B}" stroke="var(--line)"/><line x1="${L}" y1="${T}" x2="${L}" y2="${H - B}" stroke="var(--line)"/>`;
    s += `<text x="${L - 3}" y="${T + 4}" text-anchor="end" font-size="8" fill="var(--muted)">${eh(yf(hi - pad))}</text><text x="${L - 3}" y="${H - B}" text-anchor="end" font-size="8" fill="var(--muted)">${eh(yf(lo + pad))}</text>`;
    s += `<text x="${(L + W - R) / 2}" y="${H - 4}" text-anchor="middle" font-size="8" fill="var(--muted)">${eh(xs ? opt.xlab || "" : t("qaqc.chart.x"))}</text>`;
    if (xs) s += `<text x="${L}" y="${H - 4}" font-size="8" fill="var(--muted)">${eh(fmt(minOf(xv), 1))}</text><text x="${W - R}" y="${H - 4}" text-anchor="end" font-size="8" fill="var(--muted)">${eh(fmt(maxOf(xv), 1))}</text>`;
    s += `<text x="6" y="${(T + H - B) / 2}" font-size="8" fill="var(--muted)" transform="rotate(-90 6 ${(T + H - B) / 2})" text-anchor="middle">${eh(ylab)}</text>`;
    lines.forEach(l => {
      const pts = l.vals.map((v, i) => (v == null || !isFinite(v) || (xs && (xs[i] == null || !isFinite(xs[i]))) ? null : [X(i), Y(v), i, v])).filter(Boolean);
      if (xs) pts.sort((a, b) => a[0] - b[0]);
      if (pts.length > 1) s += `<polyline fill="none" stroke="${l.color}" stroke-width="1.2" stroke-dasharray="${l.dash || ""}" points="${pts.map(p => p[0].toFixed(1) + "," + p[1].toFixed(1)).join(" ")}"/>`;
      pts.forEach(p => { s += mark(MARK[roles[p[2]]] || "c", p[0], p[1], l.color, `${l.label} · ${xs ? `${opt.xlab || ""} ${fmt(xs[p[2]], 2)}` : `#${p[2] + 1}`} · ${QAQC.roleName(roles[p[2]])} · ${opt.yfmt ? opt.yfmt(p[3]) : fmt(p[3], 3)}`); });
    });
    return s + "</svg>";
  }
  return { fmt, chart };
})();

const QAQC_CORPO = (() => {
  const COL = ["var(--lv1)", "var(--lv3)", "var(--lv2a)", "var(--lv4)", "var(--lv2b)", "var(--lv5)"];
  const { ROLES, series, roleOf, roleName, save } = QAQC;
  const t = (k, p) => I18N.t(k, p);
  const Q1 = s => document.querySelector(s);
  const eh = s => EH(s == null ? "" : s);
  const isHr = () => !!(window.HR && typeof BANCO !== "undefined" && BANCO.on());

  // ---------------------------------------------------------------- ions: m/z or formula, RT expected
  async function resolveMz(text) {
    const s = String(text || "").trim().replace(",", ".");
    if (/^\d+(\.\d+)?$/.test(s)) return { mz: parseFloat(s), formula: null };
    const j = await getFormula(s, defAdduct(series()));         // [M-H]- when the series is all negative, as in the XIC form
    return { mz: isHr() ? j.mz5 : j.mz, formula: j.formula };
  }
  function window_(mz) {                                        // [center, half width, unit] of the extraction window
    if (isHr()) return [mz, (typeof UIP !== "undefined" && UIP.hrPpm) || 5, "ppm"];
    const w = xicWin(mz, false);
    return [(w[0] + w[1]) / 2, (w[1] - w[0]) / 2, "da"];
  }
  async function query(mz, rt, ratio) {
    const fs = series();
    if (!fs.length) throw new Error(t("qaqc.err.nofiles"));
    const [c, tol, unit] = window_(mz);
    const q = `k=${fs.map(f => f.k).join(",")}&roles=${fs.map(roleOf).join(",")}&mz=${c}&rt=${rt}&win=${QAQC.state.win}&tol=${tol}&unit=${unit}&level=1&thr=${QAQC.state.thr}` + (ratio ? "&ratio=1" : "");
    return { files: fs, roles: fs.map(roleOf), r: await J("api/qaqc?" + q) };
  }

  async function addIon(text, rt, label, kind) {
    const r = await resolveMz(text);
    const x = numIt(rt);
    if (!(r.mz > 0) || !(x >= 0)) throw new Error(t("qaqc.err.input"));
    QAQC.state.ions.push({ id: QAQC.state.seq++, kind: kind === "known" && isHr() ? "known" : "is", text: String(text).trim(), mz: r.mz, rt: x, label: label || r.formula || String(r.mz) });
    save();
  }

  // ---------------------------------------------------------------- run
  // The answer of an older request never replaces that of a newer one: each kind of measure keeps the number of its last request.
  const last = { ions: 0, ratio: 0, feat: 0 };
  const ticket = (/** @type {"ions" | "ratio" | "feat"} */ what) => { const n = ++last[what], st = QAQC.state; return () => n === last[what] && st === QAQC.state; };
  async function run() {
    const out = [], current = ticket("ions");
    for (const ion of [...QAQC.state.ions]) {
      try { const q = await query(ion.mz, ion.rt, false); out.push({ ion, files: q.files.map(f => f.file), roles: q.roles, r: q.r }); }
      catch (e_) { const e = /** @type {Lanciato} */ (e_); out.push({ ion, error: String(e && e.message || e) }); }
    }
    if (current()) {
      QAQC.results.ions = out.filter(o => QAQC.state.ions.some(i => i.id === o.ion.id));      // an ion removed in the meantime stays removed
      QAQC.results.at = new Date().toISOString();
    }
    return { ...QAQC.results, ions: out };
  }
  // the ion of the last «Calculate», not what is being typed in the form
  async function runRatio() {
    const { text, rt } = QAQC.state.ratio, current = ticket("ratio");
    const r = await resolveMz(text), x = numIt(rt);
    if (!(r.mz > 0) || !(x >= 0)) throw new Error(t("qaqc.err.input"));
    const q = await query(r.mz, x, true);
    const out = { text, mz: r.mz, rt: x, thr: q.r.ratio.threshold, files: q.files.map(f => f.file), roles: q.roles, r: q.r };
    if (current()) QAQC.results.ratio = out;
    return out;
  }
  async function runFeatures() {
    const tb = window.UNTUI && UNTUI.state && UNTUI.state.table;
    const current = ticket("feat"), thr = QAQC.state.thr;
    if (!tb || !isHr()) { QAQC.results.feat = null; return null; }
    const names = (tb.samples || []).map(s => (typeof s === "string" ? s : s.name));
    const roleByName = Object.fromEntries(series().map(f => [f.file, roleOf(f)]));
    const base = n => String(n).replace(/\.mzml$/i, "").toLowerCase();
    const byBase = Object.fromEntries(series().map(f => [base(f.file), roleOf(f)]));
    const roleFor = n => roleByName[n] || byBase[base(n)] || "sample";
    const blanks = names.filter(n => roleFor(n) === "blank"), samples = names.filter(n => !["blank", "dark"].includes(roleFor(n)));
    const roles = names.map(roleFor);
    // same rule as the Statistics section «Difference from the reference», with the blanks (mean area) as the reference
    const j = await fetch("api/stat/reference", { method: "POST", headers: { "content-type": "application/json" },
      body: JSON.stringify({ matrix: tb.features.map(f => names.map(n => (f.areas && f.areas[n]) || 0)), roles, times: names.map(() => null), reference: roles.flatMap((r, i) => (r === "blank" ? [i] : [])), factor: thr, stat: "mean" }) }).then(r => r.json());
    if (j.error) throw I18N.err(j);
    j.rows = j.rows.map((q, i) => { const f = tb.features[i]; return { key: f.key, mz: f.mz, rt: f.rt, blank_area: q.ref_level, sample_area: q.treated_max, ratio: q.ratio, absent_in_blank: q.ratio == null, at_least: q.ratio == null ? q.treated_max > 0 : q.ratio >= thr }; });
    const out = { thr, blanks, samples, rows: j.rows };
    if (current()) QAQC.results.feat = out;
    return out;
  }

  // ---------------------------------------------------------------- drawing
  const { fmt, chart } = QAQC_CHART;
  function table(head, rows) {
    return `<table class="qq-tab"><thead><tr>${head.map(h => `<th scope="col">${eh(h)}</th>`).join("")}</tr></thead><tbody>${rows.map(r => `<tr>${r.map((c, i) => `<td${i ? ' class="num"' : ""}>${i ? eh(c) : c}</td>`).join("")}</tr>`).join("")}</tbody></table>`;
  }
  // the name the file list shows: the identity of a file of several levels carries «#MS1»
  const shown = (/** @type {string} */ file) => { const f = series().find(x => x.file === file); return f && f.label || file; };
  // the area of a row; a star when the engine found no limits of a peak and measured the whole RT window, with one line under the table that says so
  const areaText = (/** @type {any} */ x) => I18N.sciE(x.area) + (x.limits === "window" ? " *" : "");
  const starNote = (/** @type {any[]} */ rows) => (rows.some(x => x && x.limits === "window") ? `<div class="sm">${t("qaqc.window.note")}</div>` : "");
  function ionBlock(o, i) {
    const ion = o.ion;
    if (o.error) return `<div class="qq-ion"><b>${eh(ion.label)}</b> <span class="sm bad">${eh(o.error)}</span></div>`;
    const r = o.r, hr = isHr(), rows = r.rows;
    const head = [t("qaqc.col.file"), t("qaqc.col.type"), "RT", "ΔRT", t("qaqc.col.area"), t("qaqc.col.rel")].concat(hr ? ["Δppm"] : []);
    const body = o.files.map((f, k) => {
      const x = rows[k];
      return [`<span class="qq-n">${k + 1}</span> ${eh(shown(f))}`, roleName(o.roles[k])].concat(x ? [fmt(x.rt, 3), fmt(x.drt, 3), areaText(x), fmt(x.rel, 2)].concat(hr ? [fmt(x.dppm, 2)] : []) : ["–", "–", "–", "–", "–"].concat(hr ? ["–"] : []));
    });
    const sum = [];
    if (r.cv_area != null) sum.push(`<li>${t("qaqc.sum.cv", { v: fmt(r.cv_area, 1) })}</li>`);
    if (r.cv_area_qc != null) sum.push(`<li>${t("qaqc.sum.cvqc", { v: fmt(r.cv_area_qc, 1) })}</li>`);
    if (r.rt_drift_per_file != null) sum.push(`<li>${t("qaqc.sum.drift", { v: fmt(r.rt_drift_per_file, 4) })}</li>`);
    if (hr && r.mass_accuracy) sum.push(`<li>${t("qaqc.sum.ppm", { mean: fmt(r.mass_accuracy.mean, 2), max: fmt(r.mass_accuracy.max_abs, 2), n: r.mass_accuracy.n })}</li>`);
    const col = COL[i % COL.length];
    // without the limits of a peak the RT is that of the highest noise: not a point of the RT chart (the drift leaves it out too)
    const c1 = chart(t("qaqc.chart.rt", { ion: ion.label }), [{ label: ion.label, vals: rows.map(x => (x && x.limits !== "window" ? x.drt : null)), color: col }], o.roles, "ΔRT (min)");
    const c2 = chart(t("qaqc.chart.area", { ion: ion.label }), [{ label: ion.label, vals: rows.map(x => (x ? x.rel : null)), color: col }], o.roles, t("qaqc.col.rel"));
    return `<div class="qq-ion"><div class="qq-h"><b>${eh(ion.label)}</b> <span class="sm">m/z ${eh(fmt(ion.mz, 4))} · RT ${eh(fmt(ion.rt, 2))} · ${t(ion.kind === "known" ? "qaqc.kind.known" : "qaqc.kind.is")}</span> <button type="button" data-rm="${ion.id}" aria-label="${eh(t("qaqc.remove", { n: ion.label }))}" title="${eh(t("qaqc.remove", { n: ion.label }))}">×</button></div>${c1}${c2}${sum.length ? `<ul class="sm qq-sum">${sum.join("")}</ul>` : ""}<div class="qq-scroll">${table(head, body)}</div>${starNote(rows)}</div>`;
  }
  function ratioBlock(rt) {
    if (!rt) return "";
    const rows = rt.files.map((f, k) => {
      const a = rt.r.rows[k], q = rt.r.ratio.rows[k];
      return [eh(shown(f)), roleName(rt.roles[k]), a ? areaText(a) : I18N.sciE(0), rt.roles[k] === "blank" ? "–" : !q ? "–" : q.absent_in_blank ? t("qaqc.ratio.absent") : fmt(q.ratio, 1), rt.roles[k] === "blank" || !q ? "–" : t(q.at_least ? "qaqc.yes" : "qaqc.no")];
    });
    return `<div class="qq-ion"><div class="sm" id="qq-rsum">${t("qaqc.ratio.sum", { mz: fmt(rt.mz, 4), thr: rt.thr, blank: fmt(rt.r.ratio.blank_area, 0) })}</div><div class="qq-scroll" tabindex="0" role="region" aria-labelledby="qq-rsum">${table([t("qaqc.col.file"), t("qaqc.col.type"), t("qaqc.col.area"), t("qaqc.ratio.col"), t("qaqc.ratio.atleast", { thr: rt.thr })], rows)}</div>${starNote(rt.r.rows)}</div>`;
  }
  function featBlock(f) {
    if (!f) return "";
    const rows = f.rows.filter(x => x.ratio != null || x.absent_in_blank).sort((a, b) => (b.absent_in_blank ? 1e99 : b.ratio) - (a.absent_in_blank ? 1e99 : a.ratio));
    const n = rows.filter(x => x.at_least).length;
    return `<div class="qq-ion"><div class="sm" id="qq-fsum">${t("qaqc.feat.sum", { n, tot: f.rows.length, thr: f.thr, b: f.blanks.length })}</div><div class="qq-scroll" tabindex="0" role="region" aria-labelledby="qq-fsum">${table(["m/z", "RT", t("qaqc.col.area"), t("qaqc.ratio.col"), t("qaqc.ratio.atleast", { thr: f.thr })], rows.slice(0, 200).map(x => [fmt(x.mz, 4), fmt(x.rt, 2), fmt(x.sample_area, 0), x.absent_in_blank ? t("qaqc.ratio.absent") : fmt(x.ratio, 1), t(x.at_least ? "qaqc.yes" : "qaqc.no")]))}</div></div>`;
  }

  // ---------------------------------------------------------------- panel
  const roleRows = () => series().map((f, k) => `<tr><td><span class="qq-n">${k + 1}</span> ${eh(f.label || f.file)}</td><td><select data-role="${eh(f.file)}" aria-label="${eh(t("qaqc.role.of", { f: f.label || f.file }))}">${ROLES.map(r => `<option value="${r}"${roleOf(f) === r ? " selected" : ""}>${eh(roleName(r))}</option>`).join("")}</select></td></tr>`).join("") || `<tr><td>${t("qaqc.err.nofiles")}</td></tr>`;      // SIM and MRM have no scans to measure
  // what the panel measures: the files with their names and types
  const seen = () => JSON.stringify([isHr(), series().map(f => [f.k, f.file, f.label, !!f._pre, roleOf(f)])]);
  let live = /** @type {any} */ (null), drawn = "", timer = 0;
  function paint(box) {
    const hr = isHr();
    const hasTable = hr && window.UNTUI && UNTUI.state && UNTUI.state.table;
    box.innerHTML = `<p class="sm qq-intro">${t(hr ? "qaqc.intro.hr" : "qaqc.intro.lr")}</p>
<details open><summary>${t("qaqc.types")}</summary><table class="qq-tab"><tbody id="qq-roles">${roleRows()}</tbody></table></details>
<details open><summary>${t("qaqc.ions")}</summary>
<form id="qq-add" class="qq-form"><label><span>${t("qaqc.in.mz")}</span> <input id="qq-in" autocomplete="off" required></label><label>${t("qaqc.in.rt")} <input id="qq-rt" data-num="0:" inputmode="decimal" size="5" required></label>
${hr ? `<label>${t("qaqc.in.kind")} <select id="qq-kind"><option value="is">${t("qaqc.kind.is")}</option><option value="known">${t("qaqc.kind.known")}</option></select></label>` : ""}
<label>${t("qaqc.in.win")} <input id="qq-win" data-num=">0" inputmode="decimal" size="4" value="${QAQC.state.win}"></label><button type="submit" id="qq-addb">${t("qaqc.add")}</button></form>
<div id="qq-msg" class="sm bad" role="alert"></div><div id="qq-res"></div></details>
<details open><summary>${t("qaqc.ratio")}</summary>
<form id="qq-rform" class="qq-form"><label><span>${t("qaqc.in.mz")}</span> <input id="qq-rin" value="${eh(QAQC.state.ratio.text)}" autocomplete="off" required></label><label>${t("qaqc.in.rt")} <input id="qq-rrt" data-num="0:" value="${eh(QAQC.state.ratio.rt)}" inputmode="decimal" size="5" required></label>
<label>${t("qaqc.thr")} <select id="qq-thr"><option value="3"${QAQC.state.thr === 3 ? " selected" : ""}>3:1</option><option value="10"${QAQC.state.thr === 10 ? " selected" : ""}>10:1</option></select></label>
<button type="submit">${t("qaqc.ratio.go")}</button>${hasTable ? `<button type="button" id="qq-feat">${t("qaqc.feat.go")}</button>` : ""}</form>
<div class="qq-form"><button type="button" id="qq-rep-html">${t("qaqc.rep.html")}</button><button type="button" id="qq-rep-json">${t("qaqc.rep.json")}</button></div>
<div id="qq-rres"></div></details>`;
    drawn = seen();
    paintIons(box); paintRatio(box);
  }
  function paintRatio(box) {
    const el = box.querySelector("#qq-rres");
    if (el) el.innerHTML = ratioBlock(QAQC.results.ratio) + featBlock(QAQC.results.feat);
  }
  function paintIons(box) {
    const el = box.querySelector("#qq-res");
    if (el) el.innerHTML = QAQC.results.ions.map(ionBlock).join("") || `<p class="sm">${t("qaqc.none")}</p>`;
  }
  const failed = (/** @type {any} */ box, /** @type {any} */ e) => { const m = box.querySelector("#qq-msg"); if (m) m.textContent = String(e && e.message || e); };
  // the ions, then the sample/blank ratio and the features already asked for: the same files, types, window and threshold for all
  async function refresh(box, log = true) {
    const msg = box.querySelector("#qq-msg");
    try { await run(); if (msg) msg.textContent = ""; } catch (e) { failed(box, e); }
    paintIons(box);
    if (log && window.WORKFLOW && WORKFLOW.logOp) WORKFLOW.logOp("qaqc_measure", { n: QAQC.state.ions.length });
    await refreshRatio(box);
  }
  async function refreshRatio(box) {
    if (QAQC.results.ratio) { try { await runRatio(); } catch (e) { QAQC.results.ratio = null; failed(box, e); } }
    if (QAQC.results.feat) { try { await runFeatures(); } catch (e) { QAQC.results.feat = null; failed(box, e); } }
    paintRatio(box);
  }
  // the open panel follows the list of the files (removed, added, renamed, another type chosen in the Samples table); what is being typed stays
  function follow() {
    const box = live;
    if (!box || !box.isConnected || !box.offsetParent || !box.querySelector("#qq-roles")) return;      // closed: painted again at the next opening
    const now = seen(), was = drawn;
    if (now === was) return;
    if (JSON.parse(now)[0] !== JSON.parse(was)[0]) paint(box);
    else {
      const el = box.querySelector("#qq-roles"), at = /** @type {HTMLElement | null} */ (document.activeElement), on = at && el.contains(at) ? at.dataset.role : null;
      el.innerHTML = roleRows(); drawn = now;
      if (on != null) { const same = [...el.querySelectorAll("select")].find(x => x.dataset.role === on); if (same) same.focus(); }
    }
    refresh(box, false);
  }
  document.addEventListener("filelist", () => { clearTimeout(timer); timer = setTimeout(follow, 120); });      // one repaint for a group of files

  function mount(box) {
    live = box;
    paint(box);
    if (QAQC.state.ions.length || QAQC.results.ratio || QAQC.results.feat) refresh(box);
    box.onchange = e => {
      const r = e.target.closest("select[data-role]");
      if (r) { samplesEdit([{ file: r.dataset.role, role: { standard: "std" }[r.value] || r.value }]); follow(); }
      if (e.target.id === "qq-thr") { QAQC.state.thr = +e.target.value; save(); refreshRatio(box); }
      if (e.target.id === "qq-win") { const v = numIt(e.target.value); if (v > 0) { QAQC.state.win = v; save(); refresh(box); } }
    };
    box.onclick = e => {
      const b = e.target.closest("button[data-rm]");
      if (b) { QAQC.state.ions = QAQC.state.ions.filter(i => String(i.id) !== b.dataset.rm); QAQC.results.ions = QAQC.results.ions.filter(o => String(o.ion.id) !== b.dataset.rm); save(); paintIons(box); }
      if (e.target.id === "qq-rep-html" || e.target.id === "qq-rep-json") RAPPORTO.export(e.target.id === "qq-rep-json" ? "json" : "html").catch(err => failed(box, err));
      if (e.target.id === "qq-feat") runFeatures().then(() => paintRatio(box)).catch(err => failed(box, err));
    };
    box.onsubmit = async e => {
      e.preventDefault();
      const msg = box.querySelector("#qq-msg");
      try {
        if (e.target.id === "qq-add") {
          await addIon(box.querySelector("#qq-in").value, box.querySelector("#qq-rt").value, "", (box.querySelector("#qq-kind") || {}).value);
          e.target.reset(); await refresh(box);
        } else {
          QAQC.state.ratio = { text: box.querySelector("#qq-rin").value, rt: box.querySelector("#qq-rrt").value }; save();
          await runRatio(); paintRatio(box); if (window.WORKFLOW && WORKFLOW.logOp) WORKFLOW.logOp("qaqc_ratio", { thr: QAQC.state.thr });
        }
        msg.textContent = "";
      } catch (err) { failed(box, err); }
    };
  }

  return { mount, run, runRatio, runFeatures, addIon };
})();
window.QAQC_CORPO = QAQC_CORPO;
