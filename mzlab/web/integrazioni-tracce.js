// @ts-nocheck
// The rows of the card «Integrations» for the windows drawn on the traces the page makes itself (chromatogram, XIC, DAD): the panels that are not
// transition panels. The engine measures them (POST api/mantraces, mzlab_core::manint::table_text, the same bytes as `mzlab-cli peak table --set traces=`),
// with the panel, the concentration of the sample, the correction note and what lies under the baseline. Loaded by integrazioni-manuali.js, which draws the card.
const G = window;
const t = (k, p = {}) => G.I18N.t(k, p);
const st = { sig: "", recs: [], ks: [], csv: "", busy: 0 };
const isXr = p => p && p.ints && p.ints.length && !ESP.mrm(p) && p._a && p._a.sr;
/** The window of a record as the engine reads it: the baseline it was drawn with (older records: its zero window or its two-point line, else the edges). */
const baseOf = it => it.bm === "line" && it.bl ? { baseline: "line", line: it.bl } : it.bm === "edges" && it.base ? { baseline: "line", line: it.base }
  : it.bm === "zero" || it.bm === "edges" ? { baseline: it.bm } : it.zero ? { baseline: "zero" } : it.base ? { baseline: "line", line: it.base } : { baseline: "edges" };
/** The stretch the S/N takes its noise from (the user's pick for the trace, picchi.js `noiseZone`). */
const noiseOf = (p, it) => { const z = it.nz && it.nz.z ? it.nz.z : typeof noiseZone === "function" ? noiseZone(p, it) : null; return z ? { noise: [Math.min(z[0], z[1]), Math.max(z[0], z[1])] } : {}; };
const sampleOf = n => n.replace(/\.mzml$/i, "");

/** The last trace seen for each window's trace (`panel id|key`): a file no longer shown (another one chosen in the bar) keeps its rows, measured on it.
 * FILEMEM.map: another file can come with the name and the place of a removed one. */
const TRACES = {}, seen = () => FILEMEM.map(TRACES);
/** The files (the samples of the windows with the traces they need) and the windows of the panels, with the record of each window; `miss` = the windows of a
 * file not shown whose trace is missing or belongs to older signal settings: sync asks the panel's series for that file alone. */
function build() {
  const files = new Map(), wins = [], recs = [], miss = [], signals = [], SEEN = seen();
  for (const p of E.panels) {
    if (!isXr(p)) continue;
    const ref = G.SUBREF?.eff(p);
    const signal = JSON.stringify([ref && G.SUBREF.qs(ref), p.fondo, p.tol, p.traces, p.mz0, p.mz1, p.filt, p.prec, p.ptol, p.flv, typeof UIP !== "undefined" && UIP.hrPpm]);
    signals.push(signal);
    for (const it of p.ints) {
      const id = `${p.id}|${it.key}`, on = p._a.sr.find(q => q.key === it.key), cached = SEEN.get(id), f = E.files[it.k];
      const s = on || (cached?.signal === signal && cached.file === f?.file && cached.s);
      if (on) SEEN.set(id, { signal, file: f?.file, s }); else if (!s && f && !f.gone) miss.push({ p, k: it.k, id, key: it.key, signal, file: f.file });
      if (!s || !f || f.gone || !s.x || s.x.length < 2) continue;
      const kind = SAMPLES.kindOf(f), conc = (kind === "std" || kind === "qc") && f.conc != null;
      let e = files.get(it.k);
      if (!e) { e = { i: files.size, name: f.file || "", source: G.MZLAB_LR?.sourceOf?.(f.file || "") || "", time: f.time ?? null, conc: conc ? f.conc : null, cunit: conc ? f.cunit || "" : "", trs: [], idx: new Map() }; files.set(it.k, e); }
      const panel = ptitle(p.title), label = String(s.xwcLabel || it.ion || it.name || ""), tk = JSON.stringify([panel, it.key, s.xwcLabel]);
      let ti = e.idx.get(tk);
      if (ti == null) { ti = e.trs.length; e.idx.set(tk, ti); e.trs.push({ panel, label, unit: CANALI.areaUnitOf(p, s) === "counts x s" ? "" : CANALI.areaUnitOf(p, s), s }); }
      wins.push({ file: e.i, tr: ti, a: Math.min(it.a, it.b), b: Math.max(it.a, it.b), ...baseOf(it), ...(it.corr ? { corr: it.corr } : {}), ...noiseOf(p, it), ...(it.nz && it.nz.scope === "file" ? { noise_scope: "file" } : {}) });
      recs.push({ p, it, panel, label, rt: s.x, sample: sampleOf(e.name) });
    }
  }
  return { files: [...files.values()], ks: [...files.keys()], wins, recs, miss, signals };
}
/** The series of panel p for file k alone, shown or not: the drawing's own route (grafici.js `seriesOf`) on a shadow of p that `shownFor` reads (`_only`). */
const seriesFor = (p, k) => { const q = Object.create(p); q._only = k; return seriesOf(q); };
/** Cache only usable traces. Multiple windows can share a source, but a failed read must be retried on the next refresh. */
async function fetchMissing(miss) {
  const tried = new Set(), SEEN = seen();      // taken before the wait: an answer of the old places is not kept
  for (const m of miss) {
    if (tried.has(m.id)) continue;
    tried.add(m.id);
    try {
      let all = await seriesFor(m.p, m.k);
      if (CHROM1.late()) { await CHROM1.late(); all = await seriesFor(m.p, m.k); }      // a provisional TIC is never measured
      const s = all.find(q => q.key === m.key);
      if (s && s.x?.length >= 2 && s.y?.length === s.x.length) SEEN.set(m.id, { signal: m.signal, file: m.file, s });
    } catch (_) { /* build() below checks which sources are still required */ }
  }
}
// Both axes can change in place. Mix both words of each sample in order,
// using one shared 8-byte buffer instead of copying the trace on each refresh.
const sample = new Float64Array(1), words = new Uint32Array(sample.buffer);
function fingerprint(values) {
  let a = 0x811c9dc5, b = 0x9e3779b9;
  for (let i = 0; i < values.length; i++) {
    sample[0] = Number.isFinite(values[i]) ? values[i] : NaN;
    a = Math.imul(a ^ words[0], 16777619);
    a = Math.imul(a ^ words[1], 16777619);
    b = Math.imul(b ^ words[1], 0x85ebca6b);
    b = Math.imul((b >>> 13 | b << 19) ^ words[0], 0xc2b2ae35);
  }
  return [values.length, a, b];
}
const sigOf = b => JSON.stringify([G.MANINT.opts(), G.MANINT.alkanes?.(), b.wins, b.signals, b.files.map(e => [e.name, e.source, e.time, e.conc, e.cunit,
  e.trs.map(x => [x.panel, x.label, x.unit, fingerprint(x.s.x), fingerprint(x.s.y)])])]);
const filesJson = b => JSON.stringify(b.files.map(e => ({ name: e.name, ...(e.source ? { source: e.source } : {}), time: e.time, ...(e.conc != null ? { conc: e.conc, conc_unit: e.cunit } : {}),
  transitions: e.trs.map(x => ({ panel: x.panel, label: x.label, unit: x.unit, rt: Array.from(x.s.x), y: Array.from(x.s.y) })) })));

/** Measures the windows again when they, the samples or the traces changed; true when the table changed. */
async function sync() {
  let b = build();
  if (b.miss.length) {
    await fetchMissing(b.miss);
    b = build();
    // Check before comparing signatures: the visible subset may match the last complete table.
    if (b.miss.length) { ++st.busy; st.sig = ""; st.csv = ""; st.recs = []; return null; }
  }
  const sig = sigOf(b);
  if (sig === st.sig) { st.recs = b.recs; return false; }
  st.sig = sig; st.recs = b.recs;
  const n = ++st.busy;
  st.csv = "";
  if (!b.wins.length) return true;
  let csv = "";
  try {
    const r = await fetch("api/mantraces", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ files: filesJson(b), windows: G.MANINT.wrap(JSON.stringify(b.wins)), sums: false, alkanes: G.MANINT.alkanes?.() }) });
    if (r.ok && n === st.busy) csv = await r.text();
  } catch (_) { /* Leave this measurement unavailable and retry on the next refresh. */ }
  // Reading the response body can finish after another edit, even after a clear.
  if (n !== st.busy) return false;
  if (!csv) { st.sig = ""; return null; }
  st.csv = csv; st.ks = b.ks;
  return true;
}

/** The rows of the table, read once per text of the engine: a table of hundreds of peaks asks for them at every row. */
let table = { csv: "", head: [], body: [], c: () => -1 };
const parsed = () => {
  if (table.csv !== st.csv) { const all = G.MANINT.rows(st.csv), head = all[0] || []; table = { csv: st.csv, head, body: all.slice(1), c: n => head.indexOf(n) }; }
  return table;
};
const count = () => st.csv ? parsed().body.length : 0;
/** The record of a row: same panel, channel and sample, the same nearest samples the integrator used. */
function recOf(r, c) {
  return st.recs.find(x => x.panel === r[c("panel")] && x.label === r[0] && x.sample === r[c("sample")] && x.rt[nearIdx(x.rt, Math.min(x.it.a, x.it.b))] === +r[c("start_min")] && x.rt[nearIdx(x.rt, Math.max(x.it.a, x.it.b))] === +r[c("end_min")]) || null;
}
const COLS = ["panel", "channel", "sample", "time_min", "conc", "apex_rt_min", "area", "start_min", "end_min", "height", "snr", "baseline", "below", "correction"];
const KEY = ["apex_rt_min", "area"];      // the two columns the eye looks for, as in the card (app.css `.manint-key`)
const cls = k => [NUM.includes(k) ? "num" : "", KEY.includes(k) ? "manint-key" : ""].filter(Boolean).join(" "), clsAttr = k => cls(k) ? ` class="${cls(k)}"` : "";
/** The optional columns the engine added (S/N of the noise stretch, w1/2, plates, tailing, quality), after the others in this order. */
const MORE = ["sn_zone", "w_half_min", "plates", "tailing", "gaussian", "asymmetry", "noise_score", "auto_area", "auto_start_min", "auto_end_min", "auto_diff_pct", "auto_state", "ri"];
const cols = () => { const { head } = parsed(); return [...COLS, ...MORE.filter(k => head.includes(k))]; };
const NUM = ["ri", "auto_area", "auto_start_min", "auto_end_min", "auto_diff_pct", "sn_zone", "w_half_min", "plates", "tailing", "gaussian", "asymmetry", "noise_score", "time_min", "conc", "apex_rt_min", "area", "start_min", "end_min", "height", "snr", "below"];
const HEAD = { panel: "canali.manint.h.panel", channel: "canali.manint.h.channel", sample: "canali.manint.h.sample", time_min: "canali.manint.h.time", conc: "canali.manint.h.conc",
  area: "canali.manint.h.area", start_min: "canali.manint.h.start", end_min: "canali.manint.h.end", apex_rt_min: "canali.manint.h.apex", height: "canali.manint.h.height",
  sn_zone: "canali.manint.h.snz", w_half_min: "canali.manint.h.w50", plates: "int.tbl.plates", tailing: "int.tbl.tail", gaussian: "int.tbl.gauss", asymmetry: "int.tbl.asym", noise_score: "int.tbl.nscore",
  auto_area: "canali.manint.h.autoArea", auto_start_min: "canali.manint.h.autoStart", auto_end_min: "canali.manint.h.autoEnd", auto_diff_pct: "canali.manint.h.autoDiff", auto_state: "canali.manint.h.autoState",
  ri: "canali.manint.h.ri", snr: "canali.manint.h.snr", baseline: "canali.manint.h.base", below: "canali.manint.h.below", correction: "canali.manint.h.corr" };
const TIP = { ri: "canali.manint.h.ri.tip", auto_area: "canali.manint.h.autoArea.tip", auto_diff_pct: "canali.manint.h.autoDiff.tip", area: "canali.manint.h.area.tip", below: "canali.manint.h.below.tip", sn_zone: "int.tbl.sn.title", gaussian: "int.tbl.gauss.h", asymmetry: "int.tbl.asym.h", noise_score: "int.tbl.nscore.h" };
const sci = v => /^-?\d(\.\d+)?E[+-]\d+$/.test(v) ? G.I18N.sciE(Number(v)) : v;
const BASES = () => ({ zero: t("int.base.zero"), edges: t("int.base.edges"), line: t("int.base.line") });
/** One cell as shown; apex, area and height copy their full-precision CSV value. */
function cell(r, c, col, sample) {
  if (col === "sn_zone" && r[c(col)] === "") { const rec = recOf(r, c); if (rec && (rec.it.nz || noiseOf(rec.p, rec.it).noise)) return h`<span class="manint-na" title="${t("noise.undef.title")}">${t("noise.na")}</span> <button type="button" class="manint-nz" data-xnz title="${t("int.tbl.pickNoise.title")}">${t("int.tbl.pickNoise")}</button>`; }
  if (col === "sn_zone" && r[c(col)] === "") return h`<button type="button" class="manint-nz" data-xnz title="${t("int.tbl.pickNoise.title")}">${t("int.tbl.pickNoise")}</button>`;
  const v = col === "sample" ? sample : col === "channel" ? r[0] : col === "conc" ? (r[c("conc")] !== "" ? `${r[c("conc")]} ${r[c("conc_unit")]}`.trim() : "") : col === "correction" ? (r[c("correction")] || t("ibk.no")) : r[c(col)];
  const shown = col === "time_min" ? G.timeTag(v === "" ? null : +v) : col === "baseline" ? BASES()[v] || v : col === "area" || col === "height" || col === "below" || col === "auto_area" ? sci(v) : v;
  const copy = ["apex_rt_min", "area", "height"].includes(col) && v !== "";
  return copy ? h`<span class="manint-cp" role="button" tabindex="0" data-cp="${v}" aria-label="${t("canali.manint.cp.aria", { c: t(HEAD[col]), v: shown })}" title="${t("canali.manint.cp")}">${shown}</span>` : h`${shown}`;
}
/** The table of these rows (empty text without any). */
function html() {
  if (!st.csv) return "";
  const { head, body, c } = parsed(); if (!body.length) return "";
  const units = [...new Set(body.map(r => (r[c("area_unit")] || "").replace(/·s$/, "").replace(/^counts?\b.*$/, "") || "counts"))].sort((a, b) => +(b === "counts") - +(a === "counts"));
  const area = units.join() === "counts" ? t("canali.manint.h.area") : units.join() === "mAU" ? t("canali.manint.h.areaUv") : t("canali.manint.h.areaMix", { u: units.join(" or ") });
  const shown = cols(), ths = shown.map(k => h`<th scope="col"${raw(clsAttr(k))}${raw(TIP[k] ? h` title="${t(TIP[k])}"` : "")}>${k === "area" ? area : t(HEAD[k])}</th>`).join("");
  const trs = body.map((r, i) => {
    const rec = recOf(r, c), who = { ch: r[0], s: G.MANINT.shownSample(r[c("sample")], r[c("file")]) };
    const tds = shown.map(k => h`<td${raw(clsAttr(k))}>${raw(cell(r, c, k, who.s))}</td>`).join("");
    const act = rec ? h`<button type="button" class="manint-x" data-xdel="${i}" aria-label="${t("canali.manint.del.aria", who)}" title="${t("canali.manint.del")}">×</button>` : "";
    return h`<tr class="manint-go" data-xgo="${i}" tabindex="0" aria-label="${t("canali.manint.show.aria", who)}">${raw(tds)}<td>${raw(act)}</td></tr>`;
  }).join("");
  return h`<table class="qq-tab" id="manint-x"><thead><tr>${raw(ths)}<th scope="col"><span class="sr-only">${t("canali.manint.h.act")}</span></th></tr></thead><tbody>${raw(trs)}</tbody></table>`;
}
/** Wires the rows of the table inside `el`: a click shows the integration on its chart, the X deletes it. */
function bind(el) {
  if (!st.csv) return;
  // An undo or redo rebuilds p.ints from JSON, so the records kept by the last sync can name integrations that are no longer in the panel (delInts matches by identity):
  // they are taken again from the live panels at every click, not at the next sync.
  const { body, c } = parsed(), recAt = b => { st.recs = build().recs; return recOf(body[Number(b.dataset.xgo ?? b.dataset.xdel)], c); };
  const show = b => { const rec = recAt(b); if (rec) { G.reveal(rec.p); G.draw(rec.p); } };
  el.querySelectorAll("tr[data-xgo]").forEach(b => {
    b.addEventListener("click", e => { if (!e.target.closest("button, [data-cp]")) show(b); });
    b.addEventListener("keydown", e => { if (e.target === b && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); show(b); } });
  });
  el.querySelectorAll("tr[data-xgo] [data-xnz]").forEach(b => b.addEventListener("click", e => {
    e.stopPropagation(); const rec = recAt(b.closest("tr")); if (!rec) return;
    if (rec.fol) { nearMsg(t("noise.follow.none")); return; }
    rec.p._pickNoise = rec.it; G.reveal(rec.p); G.stepMsg(rec.p, t("int.pickNoise.msg"), true);
  }));
  el.querySelectorAll("[data-xdel]").forEach(b => b.addEventListener("click", () => { const rec = recAt(b); if (rec) G.delInts(rec.p, [rec.it]); }));
}
/** The labels of the columns, for the sheet of the Excel file. */
const labels = () => Object.fromEntries(Object.entries(HEAD).map(([k, v]) => [k, t(v)]));
/** The rows of a table of this card with their records, for the noise readout (integrazioni-manuali.js `noiseFacts`). */
const factRows = all => all.slice(1).map(row => ({ row, rec: recOf(row, n => all[0].indexOf(n)) }));
G.MANTR = { sync, html, bind, count, labels, factRows, csv: () => st.csv, ks: () => st.ks, state: () => ({ csv: st.csv }) };
