// @ts-nocheck
// Calibration view of the card «Integrations» (Data tab): per analyte the calibration line of the integrated peaks, with the roles and
// concentrations of the sample table (SAMPLES_DOC) as standards. Every number is the Rust's (POST api/curve, mzlab_ops curve_route: the bytes of
// `mzlab-cli flow run` with quant.curve@1); the page only draws them. Model, weighting, origin, internal standard and exclusions are the user's
// and go to the engine as the step's parameters, so the log of the answer says every choice. Loaded by integrazioni-manuali.js on the first click.
const G = window;
const t = (k, p = {}) => G.I18N.t(k, p);
const live = () => E.files.filter(f => f && !f.gone);
const hi = a => a.reduce((m, v) => (v > m ? v : m), -Infinity), lo = a => a.reduce((m, v) => (v < m ? v : m), Infinity);
const stem = n => String(n || "").replace(/^.*[\\/]/, "").replace(RUN_ENDS, "$1");
/** A number with `d` decimals, more below 1 where they would leave fewer than three digits (a LOD of 0.00141 is not 0.001).
 *  Only zeros after the point are dropped: 100 is not 1. */
const fx = (v, d = 4) => v == null || v === "" || !Number.isFinite(+v) ? "–" : Math.abs(+v) >= 1e4 || (Math.abs(+v) < Math.max(1e-3, 10 ** -d) && +v !== 0) ? (+v).toExponential(3) : (+v).toFixed(+v ? Math.max(d, 2 - Math.floor(Math.log10(Math.abs(+v)))) : d).replace(/(\.\d*?)0+$/, "$1").replace(/\.$/, "");
const S = { model: "linear", weight: "1/x", zero: false, signal: "area", istd: "", istds: {}, exclude: [], spikes: [], batches: "together", src: 0, why: "" };
const WEIGHTS = ["1", "1/x", "1/x2", "1/y", "1/y2"];
/** The choices live in the notebook (`NB.qcal`): a corrected peak or a reload must not change the line in silence. */
const keep = () => { const { why, ...q } = S; NB.qcal = structuredClone(q); nbSave(); };
/** The saved choices, field by field: a notebook of another version may hold anything. */
function recall() {
  const q = NB.qcal; if (!q || typeof q !== "object") return;
  if (["linear", "quadratic"].includes(q.model)) S.model = q.model;
  if (WEIGHTS.includes(q.weight)) S.weight = q.weight;
  if (["area", "height"].includes(q.signal)) S.signal = q.signal;
  S.batches = q.batches === "separate" ? "separate" : "together";
  S.zero = q.zero === true; S.istd = typeof q.istd === "string" ? q.istd : "";
  S.istds = Object.fromEntries(Object.entries(q.istds && typeof q.istds === "object" ? q.istds : {}).filter(([, v]) => typeof v === "string"));
  S.src = q.src === 1 ? 1 : 0;
  S.spikes = (Array.isArray(q.spikes) ? q.spikes : []).filter(k => k && [k.s, k.u].every(v => typeof v === "string" && v) && k.x > 0).map(({ s, x, u }) => ({ s, x, u }));
  S.exclude = (Array.isArray(q.exclude) ? q.exclude : []).filter(e => e && [e.a, e.s, e.why].every(v => typeof v === "string" && v)).map(({ a, s, why }) => ({ a, s, why }));
}
let tables = [], last = null, revision = 0, sampleRevision = 0;
document.addEventListener("samples", () => { sampleRevision++; });

/** The rows of a CSV of the engine (quotes as written by `Out` and the curve), without the `'` it puts before a name that starts like a formula. */
function csvRows(text) {
  const plain = v => /^'+[=+\-@\t\r]/.test(v) ? v.slice(1) : v;
  const out = []; let row = [], cur = "", q = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (q) { if (c === '"' && text[i + 1] === '"') { cur += '"'; i++; } else if (c === '"') q = false; else cur += c; continue; }
    if (c === '"') q = true; else if (c === ",") { row.push(cur); cur = ""; } else if (c === "\n") { row.push(cur); out.push(row); row = []; cur = ""; } else if (c !== "\r") cur += c;
  }
  if (cur || row.length) { row.push(cur); out.push(row); }
  return out.map(r => r.map(plain));
}

/** The [analyte, sample] of every row of a peak table that is not a total (the curve's analyte: `label`, else `channel`). */
function peaks(text) {
  const all = csvRows(text), head = all[0] || [], iL = head.indexOf("label"), iC = head.indexOf("channel"), iS = head.indexOf("sample");
  const bounds = ["start_min", "end_min"].map(k => head.indexOf(k));
  const total = r => r[iS] === "sum" && bounds.every(i => i >= 0 && !r[i]?.trim());
  return all.slice(1).filter(r => r[iS] && !total(r)).map(r => [(iL >= 0 && r[iL]) || (iC >= 0 ? r[iC] : ""), r[iS]]).filter(([a]) => a);
}
/** The analytes of a peak table in the curve's order, for the internal standard choice. */
const analytes = text => [...new Set(peaks(text).map(([a]) => a))];

/** The internal standard of one analyte: its own choice (`S.istds`, "" = none), else the one of the whole table. */
const istdOf = a => S.istds[a] ?? S.istd;

/** Two batches or more in the sample table: only then a line for each one is a choice. */
const manyBatches = () => new Set(samplesDoc().samples.map(s => s.batch).filter(Boolean)).size > 1;

/** The step's parameters. A choice that names an analyte, or a standard of it, the table does not hold now (a closed file) is kept for later and not sent: the engine refuses it. */
function params() {
  const held = peaks(tables[S.src] || ""), names = new Set(held.map(([a]) => a)), out = S.exclude.filter(e => held.some(([a, s]) => a === e.a && s === e.s));
  const own = Object.entries(S.istds).filter(([a, v]) => names.has(a) && a !== v && (!v || names.has(v))), all = names.has(S.istd);
  const istd = own.length ? [...(all ? [["", S.istd]] : []), ...own] : all ? { literal: S.istd } : null;
  const samples = new Set(held.map(([, s]) => s)), taken = standards(), added = S.spikes.filter(k => samples.has(k.s) && samples.has(k.u) && !taken.has(k.s));
  return { model: S.model, weight: S.weight, zero: S.zero, signal: S.signal, ...(manyBatches() && S.batches === "separate" ? { batches: "separate" } : {}), ...(istd ? { istd } : {}),
    ...(out.length ? { exclude: out.map(e => [e.a, e.s, e.why]) } : {}), ...(added.length ? { spikes: added.map(k => [k.s, k.x, k.u]) } : {}) };
}

/** The samples of the table that are standards in the sample table: a spike cannot be one of them. */
function standards() {
  const open = live(), roles = samplesDoc().samples;
  return new Set(roles.flatMap((r, i) => ["std", "calibration"].includes(r.kind) && r.concentration != null && open[i] ? [fileBase(open[i].file), stem(open[i].file), open[i].file] : []));
}

/** The spiked samples (matrix with a known addition): each with its added amount and the file without it, and the fields for one more. */
function spikes() {
  const names = [...new Set(peaks(tables[S.src] || "").map(([, s]) => s))], taken = standards(), free = names.filter(n => !taken.has(n));
  if (free.length < 2) return "";
  const list = S.spikes.map((k, i) => h`<li>${t("qcal.spike.row", { s: k.s, x: String(k.x), u: k.u })} <button type="button" class="manint-ic" data-spike-del="${String(i)}" aria-label="${t("qcal.spike.del", { s: k.s })}" title="${t("qcal.spike.del", { s: k.s })}">✕</button></li>`).join("");
  const units = [...new Set((last?.cal?.curves || []).map(c => c.unit).filter(Boolean))], added = t("qcal.spike.added") + (units.length === 1 ? ` (${units[0]})` : "");
  const pick = (k, label) => h`<label>${label} <select data-spike="${k}">${raw(opt("", "", t("qcal.spike.pick")) + free.map(n => opt(n, "", n)).join(""))}</select></label>`;
  return h`<details class="qcal-spikes"${raw(S.spikes.length ? " open" : "")}><summary title="${t("qcal.spike.tip")}">${t("qcal.spike.title")}</summary><form data-spike-form style="display:flex;flex-wrap:wrap;gap:6px 14px;align-items:center;margin:6px 0">${raw(pick("s", t("qcal.spike.sample")))}
<label title="${t("qcal.spike.added.tip")}">${added} <input type="number" data-spike="x" min="0" step="any" inputmode="decimal" required style="width:8em"></label>${raw(pick("u", t("qcal.spike.matrix")))}<button type="submit" class="manint-ic">${t("qcal.spike.add")}</button></form>${raw(list ? `<ul data-spike-list>${list}</ul>` : "")}</details>`;
}

/** Adding and removing a spiked sample; the engine does the arithmetic. */
function wireSpikes(d, redraw) {
  d.querySelector("[data-spike-form]")?.addEventListener("submit", e => {
    e.preventDefault();
    const get = k => d.querySelector(`[data-spike="${k}"]`), s = get("s").value, u = get("u").value, x = +get("x").value;
    const bad = !s ? [get("s"), "qcal.spike.need"] : !(x > 0) ? [get("x"), "qcal.spike.need"] : !u || u === s ? [get("u"), "qcal.spike.other"] : null;
    if (bad) { bad[0].setCustomValidity(t(bad[1])); bad[0].reportValidity(); bad[0].addEventListener("input", () => bad[0].setCustomValidity(""), { once: true }); return; }
    S.spikes = [...S.spikes.filter(k => k.s !== s), { s, x, u }];
    e.target.reset(); keep(); redraw();
  });
  d.querySelectorAll("[data-spike-del]").forEach(el => el.addEventListener("click", () => { S.spikes = S.spikes.filter((_, i) => i !== +el.dataset.spikeDel); keep(); redraw(); }));
}

/** The sample table of the open files with three columns of columns-samples.js: «Dilution factor» as the free value `dilution` the engine multiplies the amount by, «Batch» and «Matrix». */
function samplesDoc() {
  const files = live(), doc = SAMPLES_DOC.doc(files), typed = NB.sampleEx || {};
  doc.samples.forEach((s, i) => {
    const { dil: v, batch, matrix } = typed[fileBase(files[i].file)] || {};
    if (v != null && v !== "") s.extra = { dilution: +v };
    if (batch) s.batch = String(batch);
    if (matrix) s.matrix = String(matrix);
  });
  return doc;
}

/** The engine's answer for the table chosen: {calibration, concentrations, warnings} or {error_key}. */
async function ask() {
  const body = JSON.stringify({ params: params(), responses: tables[S.src], standards: JSON.stringify(samplesDoc()) });
  const r = await fetch("api/curve", { method: "POST", body });
  const j = JSON.parse(await r.text());
  return r.ok ? { cal: JSON.parse(j.calibration), csv: j.concentrations, warnings: j.warnings || [] } : { error: j.error_key || "err", params: j.params || {} };
}

/** Why a standard is out of the line, in words: the user's own reason, else the note of the engine. */
const whyOut = (a, s, reason) => (reason === "excluded_by_user" && (last.cal.log || []).find(l => l.reason === reason && l.analyte === a && l.sample === s)?.note) || (reason ? t(`qcal.note.${reason}`) : "");

/** The line of a curve as SVG: standards used (filled), left out (hollow, reason on hover), the fit from a, b, c only. */
function plot(c) {
  const W = 340, H = 200, L = 56, B = 26, pts = (c.points || []).filter(p => p.x != null && p.y != null);
  if (!pts.length) return "";
  const f = x => +c.a + +c.b * x + +(c.c || 0) * x * x;
  const xs = pts.map(p => +p.x), x1 = hi(xs) * 1.05 || 1, ys = [...pts.map(p => +p.y), ...(c.error ? [] : [f(0), f(x1)])];
  if (!c.error && +c.c) {
    const vertex = -c.b / (2 * c.c);
    if (vertex > 0 && vertex < x1) ys.push(f(vertex));
  }
  const y0 = Math.min(0, lo(ys)), y1 = Math.max(0, hi(ys)) * 1.05 || 1;
  const X = x => L + (x / x1) * (W - L - 12), Y = y => H - B - ((y - y0) / (y1 - y0 || 1)) * (H - B - 12);
  const line = c.error ? "" : `<path class="qcal-fit" style="fill:none;stroke:var(--accent);stroke-width:1.5" d="${Array.from({ length: 41 }, (_, i) => { const x = x1 * i / 40; return `${i ? "L" : "M"}${X(x).toFixed(1)},${Y(f(x)).toFixed(1)}`; }).join("")}"/>`;
  const dots = pts.map(p => h`<g class="${p.used ? "qcal-pt" : "qcal-pt qcal-out"}" transform="translate(${X(+p.x).toFixed(1)} ${Y(+p.y).toFixed(1)})" style="cursor:pointer" data-go="${p.sample}" role="button" tabindex="0">
    <title>${p.sample}: x ${fx(p.x)}, y ${fx(p.y)}${p.used ? "" : ` (${t("qcal.left.out")}: ${whyOut(c.analyte, p.sample, p.reason)})`}</title>
    <rect x="-13" y="-13" width="26" height="26" fill="transparent"/>
    <circle r="4" style="${p.used ? "fill:var(--ink);stroke:none" : "fill:none;stroke:var(--muted);stroke-width:1.5"}"/></g>`).join("");
  return `<svg class="qcal-svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" role="group" aria-label="${h`${t("qcal.plot.aria", { a: c.analyte })}`}">`
    + `<path class="qcal-ax" style="fill:none;stroke:var(--line)" d="M${L},8V${H - B}H${W - 8}"/><text x="${L - 4}" y="12" text-anchor="end" style="fill:var(--muted);font-size:10px">${fx(y1, 3)}</text><text x="${W - 8}" y="${H - 8}" text-anchor="end" style="fill:var(--muted);font-size:10px">${fx(x1, 3)} ${h`${c.unit || ""}`}</text>`
    + line + dots + "</svg>";
}

/** The choice of the internal standard of one analyte beside its name (isotope dilution: each analyte over its own labelled standard); "" when the table holds too few analytes to choose. */
function istdPick(a) {
  const names = analytes(tables[S.src] || "").filter(n => n !== a), cur = istdOf(a);
  return names.length < 2 ? "" : h`<label title="${t("qcal.istd.tip")}">${t("qcal.istd")} <select data-is="${a}">${raw(opt("", cur, t("qcal.istd.none")) + names.map(n => opt(n, cur, n)).join(""))}</select></label>`;
}

/** The caption of a curve: equation, R², n, range and the ICH limits (the method names stay on hover). */
function caption(c) {
  if (c.error) return h`<p class="qcal-err">${t(c.error)}</p>`;
  const term = v => (+v < 0 ? ` − ${fx(-v)}` : ` + ${fx(v)}`);
  const eq = `y = ${fx(c.a)}${term(c.b)}·x` + (+c.c ? `${term(c.c)}·x²` : "");
  const lim = (arr, k) => (arr || []).filter(l => l.value != null).map(l => h`<span title="${l.method}">${t(k)} (${t(l.method.startsWith("sn_") ? "qcal.sn" : "qcal.ich")}) ${fx(l.value, 3)}</span>`).join(" · ");
  return h`<p class="qcal-cap">${eq} · R² ${fx(c.r2, 5)} · n ${String(c.n)} · ${t("qcal.range")} ${fx(c.range && c.range[0], 3)}–${fx(c.range && c.range[1], 3)} ${c.unit || ""}${raw(c.istd && !istdPick(c.analyte) ? h` · ${t("qcal.istd")} ${c.istd}` : "")} ${raw(lim(c.lod, "qcal.lod"))} ${raw(lim(c.loq, "qcal.loq"))}</p>`;
}

/** The checks of a line in words: standards and QCs near their nominal amount, a highest standard that answers too little, the ion ratios, the blank against the lowest standard, the spread of the internal standard. */
function checks(c) {
  const k = c.checks; if (!k || c.error) return "";
  const signed = v => (v > 0 ? "+" : "") + fx(v, 1), of = (n, all) => `${n}/${all}`, bits = [];
  if (k.standards.n) bits.push(h`<span title="${t("qcal.chk.std.tip")}">${t("qcal.chk.std", { n: of(k.standards.within, k.standards.n) })}</span>`);
  if (k.highest && k.highest.pct < 85) bits.push(h`<span title="${t("qcal.chk.high.tip")}">${t("qcal.chk.high", { v: fx(k.highest.pct, 1) })}</span>`);
  const r = k.ion_ratio;
  if (r && r.n) bits.push(h`<span title="${t("qcal.chk.ratio.tip", { n: r.n - r.checked })}">${t("qcal.chk.ratio", { n: of(r.checked - r.fail_40, r.checked) })}</span>`);
  for (const q of k.qc) bits.push(h`<span title="${t("qcal.chk.qc.tip", { tol: q.tol_pct })}">${t("qcal.chk.qc", { x: fx(q.x), unit: c.unit || "", n: of(q.within, q.n) })}${q.bias_pct == null ? "" : ", " + t("qcal.chk.bias", { v: signed(q.bias_pct) })}${q.cv_pct == null ? "" : ", " + t("qcal.chk.cv", { v: fx(q.cv_pct, 1) })}</span>`);
  const blank = hi(k.blanks.map(b => b.lloq_pct).filter(v => v != null));
  if (Number.isFinite(blank)) bits.push(h`<span title="${t("qcal.chk.blank.tip")}">${t("qcal.chk.blank", { v: fx(blank, 1) })}</span>`);
  if (k.istd && k.istd.cv_pct != null) bits.push(h`<span title="${t("qcal.chk.istd.tip", { lo: fx(k.istd.lowest?.pct, 0), hi: fx(k.istd.highest?.pct, 0) })}">${t("qcal.chk.istd", { v: fx(k.istd.cv_pct, 1) })}</span>`);
  for (const v of k.recovery || []) bits.push(h`<span title="${t("qcal.chk.rec.tip")}">${t("qcal.chk.rec", { x: fx(v.x), unit: c.unit || "", n: `${v.measured}/${v.n}` })}${v.mean_pct == null ? "" : `: ${fx(v.mean_pct, 1)}%`}${v.cv_pct == null ? "" : ", " + t("qcal.chk.cv", { v: fx(v.cv_pct, 1) })}</span>`);
  return bits.length ? h`<p data-qcal-checks>${raw(bits.join(" · "))}</p>` : "";
}
/** The matrix effect of each matrix of an analyte: the number and its standard uncertainty, nothing else. */
function matrixEffect(c) {
  const list = c.matrix_effect || [], cell = v => v == null ? "–" : fx(v, 1);
  if (!list.length) return "";
  const rows = list.map(m => h`<tr><th scope="row">${m.matrix}</th><td class="num">${cell(m.pct)}</td><td class="num">${cell(m.u_pct)}</td></tr>`).join("");
  return h`<table class="qq-tab" data-qcal-matrix style="width:auto"><thead><tr><th scope="col">${t("qcal.me.matrix")}</th><th scope="col" title="${t("qcal.me.tip")}">${t("qcal.me.pct")}</th><th scope="col">${t("qcal.me.u")}</th></tr></thead><tbody>${raw(rows)}</tbody></table>`;
}

/** The QC levels measured in several batches, one line each. */
const acrossBatches = list => (list || []).length ? h`<section class="qcal-one" data-qcal-batches><h4>${t("qcal.across")}</h4>${raw(list.map(q => h`<p>${t("qcal.across.row", { a: q.analyte, x: fx(q.x), unit: q.unit || "", n: q.n, k: q.batches, bias: (q.bias_pct > 0 ? "+" : "") + fx(q.bias_pct, 1), cw: fx(q.cv_within_pct, 1), ct: fx(q.cv_total_pct, 1) })}</p>`).join(""))}</section>` : "";

/** The results of one analyte: every sample of the concentrations CSV; a standard has its «use» box (unticked = left out with the reason). */
function results(c, rows, head) {
  const i = n => head.indexOf(n), mine = rows.filter(r => r[i("analyte")] === c.analyte && (c.batch == null || r[i("batch")] === c.batch));
  const ex = s => S.exclude.some(e => e.a === c.analyte && e.s === s);
  const diluted = s => {
    const l = (last.cal.log || []).find(e => e.reason === "dilution" && e.sample === s && (!e.analyte || e.analyte === c.analyte));
    return l ? h` <span class="muted sm">${t("qcal.dilution", { n: l.note })}</span>` : "";
  };
  const ratio = r => {
    const value = r[i("ion_ratio")], ref = r[i("ion_ratio_ref")], tol = r[i("ion_ratio_tol")];
    const label = key => {
      const v = r[i(key)];
      return v === "fail" ? t("canali.manint.ir.fail") : v === "pass" ? t("canali.manint.ir.pass") : t("qcal.unchecked");
    };
    if (!value || !(Number(ref) > 0)) return h`${t("qcal.unchecked")}`;
    return h`${t("qcal.ratio.values", { value, ref })} · ${tol ? "±" + fx(+tol * 100, 2) + "%" : "–"} ${label("ion_ratio_eu")} · ±40% ${label("ion_ratio_40")}`;
  };
  const trs = mine.map(r => {
    const s = r[i("sample")], std = r[i("role")] === "standard";
    const box = std ? h`<input type="checkbox" data-use="${s}" data-a="${c.analyte}" aria-label="${t("qcal.use.aria", { s })}"${raw(ex(s) ? "" : " checked")}>` : "";
    return h`<tr><td>${raw(box)}</td><th scope="row"><button type="button" class="qcal-go" data-go="${s}" title="${t("qcal.go")}">${s}</button></th><td>${t(`qcal.role.${r[i("role")] || "sample"}`)}</td><td class="num">${fx(r[i("signal")], 2)}</td><td class="num">${fx(r[i("response")])}</td><td class="num">${fx(r[i("concentration")])}${raw(diluted(s))}</td><td>${r[i("unit")]}</td><td>${raw(ratio(r))}</td><td class="num">${fx(r[i("accuracy_pct")], 1)}</td><td title="${r[i("note")] === "excluded_by_user" ? whyOut(c.analyte, s, r[i("note")]) : ""}">${t(`qcal.note.${r[i("note")] || "ok"}`)}</td></tr>`;
  }).join("");
  return h`<table class="qq-tab qcal-tab"><thead><tr><th scope="col"><span class="sr-only">${t("qcal.h.use")}</span></th><th scope="col">${t("qcal.h.sample")}</th><th scope="col">${t("qcal.h.role")}</th><th scope="col">${t("qcal.h.signal")}</th><th scope="col" title="${t("qcal.h.resp.tip")}">${t("qcal.h.resp")}</th><th scope="col">${t("qcal.h.conc")}</th><th scope="col">${t("qcal.h.unit")}</th><th scope="col">${t("qcal.ratio")}</th><th scope="col">${t("qcal.h.acc")}</th><th scope="col">${t("qcal.h.note")}</th></tr></thead><tbody>${raw(trs)}</tbody></table>`;
}

const opt = (v, cur, label) => h`<option value="${v}"${raw(v === cur ? " selected" : "")}>${label}</option>`;
/** The choices of the line (the step's parameters), the table when the card holds two, the reason given to the standards left out. */
function controls() {
  const names = analytes(tables[S.src] || "");
  const src = tables.length > 1 ? h`<label>${t("qcal.src")} <select data-k="src">${raw(tables.map((_, k) => opt(String(k), String(S.src), t(k ? "canali.manint.xlsx.traces" : "int.xlsx.sheet"))).join(""))}</select></label>` : "";
  return h`<div class="qcal-ctl" style="display:flex;flex-wrap:wrap;gap:6px 14px;align-items:center;margin-bottom:8px">${raw(src)}<label title="${t("qcal.model.tip")}">${t("qcal.model")} <select data-k="model">${raw(opt("linear", S.model, t("qcal.model.linear")) + opt("quadratic", S.model, t("qcal.model.quadratic")))}</select></label>
<label title="${t("qcal.weight.tip")}">${t("qcal.weight")} <select data-k="weight">${raw(WEIGHTS.map(w => opt(w, S.weight, w)).join(""))}</select></label>
<label title="${t("qcal.zero.tip")}"><input type="checkbox" data-k="zero"${raw(S.zero ? " checked" : "")}> ${t("qcal.zero")}</label>
${raw(manyBatches() ? h`<label title="${t("qcal.batches.tip")}">${t("qcal.batches")} <select data-k="batches">${raw(opt("together", S.batches, t("qcal.batches.together")) + opt("separate", S.batches, t("qcal.batches.separate")))}</select></label>` : "")}
<label>${t("qcal.signal")} <select data-k="signal">${raw(opt("area", S.signal, t("qcal.signal.area")) + opt("height", S.signal, t("qcal.signal.height")))}</select></label>
<label title="${t("qcal.istd.tip")}">${t("qcal.istd")} <select data-k="istd">${raw(opt("", S.istd, t("qcal.istd.none")) + names.map(n => opt(n, S.istd, n)).join("") + (S.istd && !names.includes(S.istd) ? opt(S.istd, S.istd, t("qcal.istd.gone", { a: S.istd })) : ""))}</select></label>
<label title="${t("qcal.why.tip")}" style="display:flex;align-items:center;gap:6px">${t("qcal.why")} <input type="text" data-k="why" maxlength="80" size="22" value="${S.why}"></label></div>`;
}

/** The Excel file: the results, the lines and the log, the engine's numbers as numbers. */
function xlsx() {
  if (!last || last.error) return;
  const num = v => v !== "" && Number.isFinite(+v) ? +v : v, all = csvRows(last.csv);
  const { model, weight, zero } = last.cal, limit = (l, k) => (l || []).find(v => v.method.startsWith(k))?.value;
  const curves = (last.cal.curves || []).map(c => [c.analyte, c.istd || "", c.unit || "", c.a, c.b, c.c, c.n, c.r2, c.s_yx, c.range ? c.range[0] : "", c.range ? c.range[1] : "", c.error || "",
    model, weight, String(!!zero), limit(c.lod, "ich_"), limit(c.loq, "ich_"), limit(c.lod, "sn_"), limit(c.loq, "sn_"), c.batch, c.checks?.standards.n, c.checks?.standards.within, c.checks?.highest?.pct, c.checks?.ion_ratio?.checked, c.checks?.ion_ratio?.fail_40].map(v => v == null ? "" : v));
  const rec = (last.cal.curves || []).flatMap(c => (c.checks?.recovery || []).flatMap(v => v.samples.map(s => [c.analyte, c.batch || "", c.unit || "", v.x, s.sample, s.found ?? "", s.unspiked ?? "", s.pct ?? "", String(s.outside_range)])));
  const QC = ["x", "n", "measured", "within", "tol_pct", "mean", "bias_pct", "cv_pct"];
  const qc = (last.cal.curves || []).flatMap(c => (c.checks?.qc || []).map(q => [c.analyte, c.batch || "", c.unit || "", ...QC.map(k => q[k] ?? "")]));
  const me = (last.cal.curves || []).flatMap(c => (c.matrix_effect || []).map(m => [c.analyte, c.batch || "", m.matrix, m.pct ?? "", m.u_pct ?? ""]));
  const log = (last.cal.log || []).map(l => [l.analyte, l.sample, l.choice, l.reason, l.note, l.batch || ""]);
  G.dlx(t("qcal.xlsx.file"), [
    { name: t("qcal.xlsx.results"), head: all[0] || [], rows: all.slice(1).map(r => r.map((v, i) => ["level", "signal", "istd_signal", "response", "concentration", "accuracy_pct", "sn", "ion_ratio", "ion_ratio_ref", "ion_ratio_tol"].includes(all[0][i]) ? num(v) : v)), widths: (all[0] || []).map(() => 14) },
    { name: t("qcal.xlsx.curves"), head: ["analyte", "istd", "unit", "a", "b", "c", "n", "r2", "s_yx", "range_min", "range_max", "error", "model", "weight", "through_zero", "lod_ich", "loq_ich", "lod_sn", "loq_sn", "batch", "standards", "standards_within", "highest_standard_pct", "ion_ratios_checked", "ion_ratios_fail_40"], rows: curves, widths: Array(25).fill(14) },
    ...(qc.length ? [{ name: t("qcal.xlsx.qc"), head: ["analyte", "batch", "unit", ...QC], rows: qc, widths: Array(11).fill(14) }] : []),
    ...(rec.length ? [{ name: t("qcal.xlsx.rec"), head: ["analyte", "batch", "unit", "added", "sample", "found", "unspiked", "recovery_pct", "outside_range"], rows: rec, widths: Array(9).fill(14) }] : []),
    ...(me.length ? [{ name: t("qcal.xlsx.me"), head: ["analyte", "batch", "matrix", "matrix_effect_pct", "standard_uncertainty_pct"], rows: me, widths: Array(5).fill(14) }] : []),
    { name: t("qcal.xlsx.log"), head: ["analyte", "sample", "choice", "reason", "note", "batch"], rows: log, widths: [14, 16, 20, 24, 30, 14] },
  ], { table: "calibration" });
}

/** Draws the dialog from the engine's answer; every change of a choice asks the engine again. */
async function draw(d) {
  const request = ++revision, samples = sampleRevision;
  last = null;
  const previous = d.querySelector(".qcal-body");
  const pendingFocus = d.contains(document.activeElement) && document.activeElement.dataset;
  if (previous) { previous.inert = true; previous.setAttribute("aria-busy", "true"); }
  const exportButton = d.querySelector("[data-qcal-xlsx]");
  if (exportButton) exportButton.disabled = true;
  const answer = await ask().catch(e => ({ error: "qcal.fail", params: { e: String(e) } }));
  if (request !== revision) return false;
  if (samples !== sampleRevision) return draw(d);
  if (CAMPI.hold(d, () => draw(d))) return false;      // the new drawing waits until the field being typed in is left
  last = answer;
  const body = last.error ? h`<p class="qcal-err">${t(last.error, last.params)}</p>` : (() => {
    const all = csvRows(last.csv), head = all[0] || [], rows = all.slice(1), cs = last.cal.curves || [];
    const warn = last.warnings.length ? h`<p class="qcal-warn">${last.warnings.map(w => t(w)).join(" ")}</p>` : "";
    return warn + (cs.length ? cs.map(c => h`<section class="qcal-one"><div style="display:flex;flex-wrap:wrap;gap:4px 14px;align-items:baseline"><h4>${c.analyte}${c.batch == null ? "" : ` (${c.batch || t("qcal.batch.none")})`}</h4>${raw(istdPick(c.analyte))}</div>${raw(caption(c))}${raw(checks(c))}${raw(matrixEffect(c))}<div style="display:flex;flex-wrap:wrap;gap:12px;align-items:flex-start">${raw(plot(c))}<div style="flex:1 1 810px;min-width:0;overflow-x:auto">${raw(results(c, rows, head))}</div></div></section>`).join("") + acrossBatches(last.cal.qc_batches) : h`<p>${t("qcal.none")}</p>`);
  })();
  // Follow the current control even if the user moved on while the request was pending.
  const focus = document.activeElement === document.body ? pendingFocus :
    d.contains(document.activeElement) && document.activeElement.dataset;
  // a spiked sample typed and not added yet stays over the new drawing
  const draft = [...d.querySelectorAll("[data-spike]")].map(el => [el.dataset.spike, el.value]), unfolded = d.querySelector(".qcal-spikes")?.open;
  d.innerHTML = h`<h3 id="qcal-h" title="${t("qcal.tip")}">${t("qcal.title")}</h3>${raw(controls())}${raw(spikes())}<div class="qq-scroll qcal-body">${raw(body)}</div><div class="carry-act"><button type="button" class="manint-ic manint-xl" data-qcal-xlsx aria-label="${t("qcal.xlsx")}" title="${t("qcal.xlsx")}"${raw(last.error ? " disabled" : "")}>xlsx</button><button type="button" class="manint-ic" data-qcal-close aria-label="${t("qcal.close")}" title="${t("qcal.close")}">✕</button></div>`;
  for (const [k, v] of draft) { const el = d.querySelector(`[data-spike="${k}"]`); if (el && v) el.value = v; }
  if (unfolded) d.querySelector(".qcal-spikes")?.setAttribute("open", "");
  if (focus && d.open) {
    const target = focus.k ? d.querySelector(`[data-k="${focus.k}"]`) : focus.spike ? d.querySelector(`[data-spike="${focus.spike}"]`) :
      focus.is ? [...d.querySelectorAll("[data-is]")].find(el => el.dataset.is === focus.is) :
      [...d.querySelectorAll("[data-use]")].find(el => el.dataset.a === focus.a && el.dataset.use === focus.use);
    target?.focus();
  }
  // the plotted points as a table too (key T on the focused plot): used points and left-out points as two series
  if (G.TDATI && last && !last.error) d.querySelectorAll("svg.qcal-svg").forEach((svg, i) => {
    const c = (last.cal.curves || []).filter(k => (k.points || []).some(p => p.x != null && p.y != null))[i];
    const part = used => { const q = c.points.filter(p => p.x != null && p.y != null && !!p.used === used); return { name: t(used ? "qcal.plot.used" : "qcal.left.out"), x: q.map(p => +p.x), y: q.map(p => +p.y) }; };
    if (c) G.TDATI.series(svg, { title: t("qcal.plot.aria", { a: c.analyte }), xl: t("qcal.plot.x"), yl: t("qcal.plot.y"), series: [part(true), part(false)].filter(s => s.x.length) }, true);
  });
  d.querySelectorAll("[data-k]").forEach(el => el.addEventListener("change", () => {
    const k = el.dataset.k; S[k] = el.type === "checkbox" ? el.checked : k === "src" ? +el.value : el.value;
    if (k === "src") { S.istd = ""; S.istds = {}; S.exclude = []; S.spikes = []; d.querySelector("[data-spike-form]")?.reset(); }
    if (k !== "why") { keep(); draw(d); }
  }));
  wireSpikes(d, () => draw(d));
  d.querySelectorAll("[data-is]").forEach(el => el.addEventListener("change", () => {
    if (request !== revision) return;
    const { [el.dataset.is]: _, ...rest } = S.istds;
    S.istds = el.value === S.istd ? rest : { ...rest, [el.dataset.is]: el.value };
    keep(); draw(d);
  }));
  d.querySelectorAll("[data-use]").forEach(el => el.addEventListener("change", () => {
    if (request !== revision) return;
    const a = el.dataset.a, s = el.dataset.use;
    if (el.checked) S.exclude = S.exclude.filter(e => !(e.a === a && e.s === s));
    else if (!S.why.trim()) { el.checked = true; const w = d.querySelector('[data-k="why"]'); w.focus(); w.setCustomValidity(t("qcal.why.need")); w.reportValidity(); w.addEventListener("input", () => w.setCustomValidity(""), { once: true }); return; }
    else S.exclude.push({ a, s, why: S.why.trim() });
    keep(); draw(d);
  }));
  d.querySelectorAll("[data-go]").forEach(el => el.addEventListener("click", () => {
    if (request !== revision) return;
    const k = sampleIndex(el.dataset.go);
    if (k >= 0) { d.close(); G.activeFile(k); }
  }));
  d.querySelectorAll(".qcal-pt[data-go]").forEach(el => el.addEventListener("keydown", e => {
    if (e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    el.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  }));
  d.querySelector("[data-qcal-xlsx]").addEventListener("click", xlsx);
  d.querySelector("[data-qcal-close]").addEventListener("click", () => d.close());
  return true;
}

// Match manint::sample_of first. A broader filename fallback must be unambiguous.
function sampleIndex(sample) {
  const exact = [], fallback = [];
  E.files.forEach((f, i) => {
    if (!f || f.gone) return;
    const name = f.file || f.name || "";
    if (name.length > 5 && /\.mzml$/i.test(name) ? name.slice(0, -5) === sample : name === sample) exact.push(i);
    if (stem(name) === stem(sample)) fallback.push(i);
  });
  const matches = exact.length ? exact : fallback;
  return matches.length === 1 ? matches[0] : -1;
}

/** Opens the dialog on the CSV texts of the card (`list`: the engine's tables, empty ones left out). */
async function open(list) {
  recall();
  tables = list.filter(Boolean); if (S.src >= tables.length) S.src = 0;
  last = null;
  if (!tables.length) { revision++; return; }
  let d = document.getElementById("qcal-dlg");
  if (!d) { d = document.createElement("dialog"); d.id = "qcal-dlg"; d.className = "carry-dlg qcal-dlg"; d.style.width = "min(1320px, 94vw)"; d.style.maxWidth = "94vw"; d.setAttribute("aria-labelledby", "qcal-h"); document.body.append(d); }
  d.querySelector("[data-spike-form]")?.reset();
  if (await draw(d) && !d.open) d.showModal();
}

G.QUANCURVE = { open };
