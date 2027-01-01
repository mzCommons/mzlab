// @ts-check
// The card «Integrations» of the Data view (#manint, under the panels): every window drawn by hand on an ion or transition trace (the `p.ints`
// of the transition panels, kept in the session), measured again by the engine (`api/manint`, mzlab_core::manint) as one row per window grouped by
// channel, with the name the user gives it; the CSV export uses the original file names for split samples (one joined table when both are there). Loaded by grafici.js on the first integration.
import { batchJson } from "./integra-batch-export.js";
import { irHeads, irTips, IR_COLS, irVerdict, kindsOf } from "./integrazioni-ir.js";
import { edited } from "./integra-originale.js";
import { colorOfSample, concKey, concOfSample, joined, provOf, renameInCal, rows, sampleOf, shownCsv, shownRows, shownSample } from "./integrazioni-campione.js";
const G = /** @type {any} */ (window);
const t = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => G.I18N.t(k, p);

/** The columns of the engine (manint::HEAD) with their labels (literal keys: tools/controlla_i18n.py reads them). */
const HEADS = () => /** @type {Record<string, string>} */ ({ channel: t("canali.manint.h.channel"), sample: t("canali.manint.h.sample"), time_min: t("canali.manint.h.time"), conc: t("canali.manint.h.conc"),
  start_min: t("canali.manint.h.start"), end_min: t("canali.manint.h.end"), apex_rt_min: t("canali.manint.h.apex"), area: t("canali.manint.h.area"),
  height: t("canali.manint.h.height"), snr: t("canali.manint.h.snr"), baseline: t("canali.manint.h.base"), overlap: t("canali.manint.h.overlap"),
  pv: t("canali.manint.h.pv"), shift_min: t("canali.manint.h.shift"), cut_pct: t("canali.manint.h.cut"), shape: t("canali.manint.h.shape"), shape_points: t("canali.manint.h.shapePts"), label: t("canali.manint.h.label"), origin: t("canali.manint.h.origin"),
  sn_zone: t("canali.manint.h.snz"), w_half_min: t("canali.manint.h.w50"), plates: t("int.tbl.plates"), tailing: t("int.tbl.tail"),
  gaussian: t("int.tbl.gauss"), asymmetry: t("int.tbl.asym"), noise_score: t("int.tbl.nscore"), noise_scans: t("noise.h.scans"), noise_sd: t("noise.h.sd"), noise_flag: t("noise.h.flag"), auto_area: t("canali.manint.h.autoArea"), auto_start_min: t("canali.manint.h.autoStart"),
  auto_end_min: t("canali.manint.h.autoEnd"), auto_diff_pct: t("canali.manint.h.autoDiff"), auto_state: t("canali.manint.h.autoState"), ri: t("canali.manint.h.ri"), ...irHeads(t) });
/** The tooltips of the columns of a split window. */
const TIPS = () => /** @type {Record<string, string>} */ ({ cut_pct: t("canali.manint.h.cut.tip"), shape: t("canali.manint.h.shape.tip"), shape_points: t("canali.manint.h.shapePts.tip"), overlap: t("canali.manint.h.overlap.tip"), pv: t("canali.manint.h.pv.tip"), label: t("canali.manint.nm.tip"),
  area: t("canali.manint.h.area.tip"), below: t("canali.manint.h.below.tip"), sn_zone: t("int.tbl.sn.title"), gaussian: t("canali.manint.h.gauss.tip"), asymmetry: t("canali.manint.h.asym.tip"), noise_score: t("canali.manint.h.nscore.tip"), auto_area: t("canali.manint.h.autoArea.tip"), auto_diff_pct: t("canali.manint.h.autoDiff.tip"), ri: t("canali.manint.h.ri.tip"), ...irTips(t) });
/** The optional column groups the user switched on (INTOPT of picchi.js, one undoable setting), as the engine names them. */
/** Any window of any panel names a noise region (the engine then says what it holds: `noise` column group). */
const hasZones = () => typeof E !== "undefined" && E.panels.some((/** @type {any} */ p) => p.ints && p.ints.some((/** @type {any} */ it) => it.nz || (typeof noiseZone === "function" && noiseZone(p, it))));
const optCols = () => typeof INTOPT === "undefined" ? [] : [INTOPT.sn && "sn", INTOPT.par && "fig", INTOPT.q && "quality", INTOPT.au && "auto", INTOPT.ir && "ionratio", INTOPT.sn && hasZones() && "noise"].filter(Boolean);
/** The numbers of the peaks window (PK of picchi.js) as `peak table` reads them, for the automatic columns (the keys of `--params`). */
const autoParams = () => ({ half: PK.lrSmooth ? (PK.lrSmooth - 1) / 2 : 0, valley: PK.lrValley, sn: PK.lrSn, split: PK.lrSplit ? "valley" : "drop" });
/** The windows document the engine reads: the windows alone, or with the optional columns asked for. @param {string} w */
const withCols = w => optCols().length ? `{"windows":${w},"columns":${JSON.stringify(optCols())}${INTOPT.au ? `,"auto_params":${JSON.stringify(autoParams())}` : ""}}` : w;
/** The stretch a window's noise is measured on (the user's pick, picchi.js `noiseZone`), as the engine's `noise` field. @param {any} p @param {any} it */
const noiseOf = (p, it) => { const z = it.nz && it.nz.z ? it.nz.z : typeof noiseZone === "function" ? noiseZone(p, it) : null; return z ? { noise: [Math.min(z[0], z[1]), Math.max(z[0], z[1])] } : {}; };
/** How a row came to be (manint.rs, column `origin`), as shown. */
const ORIGINS = () => /** @type {Record<string, string>} */ ({ manual: t("canali.manint.org.manual"), applied: t("canali.manint.org.applied"), shifted: t("canali.manint.org.shifted"), no_peak: t("canali.manint.org.nopeak"), too_far: t("canali.manint.org.toofar"), auto: t("canali.manint.org.auto"), unmatched: t("canali.manint.org.unmatched") });
const BASES = () => /** @type {Record<string, string>} */ ({ zero: t("int.base.zero"), edges: t("int.base.edges"), line: t("int.base.line") });
/** The longest name of an integration (manint::LABEL_MAX). */
const NM_MAX = 40;
/** The place of a column in the engine's header (the columns are shown in the engine's order: channel, sample, time, name, apex RT, area, ...). @param {string[]} head @param {string} c */
const col = (head, c) => head.indexOf(c);
const ICON = {
  dl: '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><path d="M8 2.5v7.5M4.8 7L8 10.2 11.2 7M3 12.5v1h10v-1"/></svg>',
  carry: '<svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true" focusable="false"><rect x="2" y="3" width="3" height="10" rx="1"/><rect x="6.5" y="8" width="3" height="5" rx="1"/><rect x="11" y="11" width="3" height="2" rx="1"/></svg>',
  copy: '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><rect x="5.5" y="5.5" width="8" height="8" rx="1.3"/><path d="M10.5 5.5V3.8a1.3 1.3 0 0 0-1.3-1.3H3.8a1.3 1.3 0 0 0-1.3 1.3v5.4a1.3 1.3 0 0 0 1.3 1.3h1.7"/></svg>',
};

/** @typedef {{ p: any, it: any, k: number, file: string, tr: number, rt?: ArrayLike<number>, label: string, fol?: boolean, src?: boolean }} Rec */
/** `had`: rows at the last draw (null before the first), so an integration after none opens the card; `say`: the text for the live status at the next draw; `log`: the
 * per-file lines of the last automatic integration (this session only). */
/** @type {{ sig: string, recs: Rec[], ks: number[], windows: string, times: string, csv: string, busy: number, focus: any, had: number | null, reach: number, say: string, log: string[], sums: any[], byShape: boolean, conc: string }} */
const st = { sig: "", recs: [], ks: [], windows: "[]", times: "[]", csv: "", busy: 0, focus: null, had: null, reach: 0, say: "", log: [], sums: [], byShape: false, conc: "" };
/** The rows as shown: by the shape of a followed window, lowest first (empty last), when the user sorted by it (`st.byShape`). @param {string[][]} body @param {string[]} head */
const ordered = (body, head) => { const i = head.indexOf("shape"), v = (/** @type {string[]} */ r) => r[i] === "" ? 2 : +r[i]; return st.byShape && i >= 0 ? [...body].sort((x, y) => v(x) - v(y)) : body; };

/** A row for the clipboard, with that `'` again: a spreadsheet runs the pasted cells. @param {string[]} r */ const tsvLine = r => r.map(v => /^[=+\-@\r]/.test(v) && v.length > 1 && !Number.isFinite(+v) ? "'" + v : v).join("\t");
const card = () => /** @type {HTMLElement | null} */ (document.getElementById("manint"));
/** The channel as the engine names it (manint::label_of), to find the record of a row. @param {any} tr @param {number} i */
const labelOf = (tr, i) => tr.q1 != null && tr.q3 != null ? `${tr.q1}>${tr.q3}` : tr.q1 != null ? `${tr.q1}` : `ion ${i + 1}`;
/** The window of a record as the engine reads it; null for a record drawn with the older window baseline (no `bm`). @param {any} it */
const baseOf = it => it.bm === "line" && it.bl ? { baseline: "line", line: it.bl } : it.bm === "edges" && it.base ? { baseline: "line", line: it.base }
  : it.bm === "zero" || it.bm === "edges" ? { baseline: it.bm } : null;

/** One record per transition window, then the windows following the shown sample. */
async function records() {
  /** @type {Rec[]} */ const out = [], fols = []; const seen = new Set();
  for (const p of (typeof E !== "undefined" ? E.panels : [])) {
    if (!p || !ESP.mrm(p) || !p.ints || !p.ints.length) continue;
    const src = G.SEGUE ? new Set(G.SEGUE.sources(p)) : new Set();
    for (const it of p.ints) {
      const m = /^m\|(\d+)\|(.+)$/.exec(it.key || ""), sig = `${it.key}|${it.a}|${it.b}`, f = m && E.files[+m[1]];
      if (!m || !f || f.gone || !baseOf(it) || seen.has(sig)) continue;
      const list = await getMrm(+m[1]), tr = list.findIndex((/** @type {any} */ x) => String(x.id) === m[2]);
      if (tr < 0) continue;
      seen.add(sig); out.push({ p, it, k: +m[1], file: f.file, tr, rt: list[tr].rt, label: labelOf(list[tr], tr), ...(src.has(it) ? { src: true } : {}) });
    }
    if (G.SEGUE && p._a && p._a.sr) for (const it of G.SEGUE.all(p, p._a.sr)) {
      if (!it.fol || !baseOf(it)) continue;
      const list = await getMrm(it.k), tr = list.findIndex((/** @type {any} */ x) => String(x.id) === it.key.split("|")[2]);
      if (tr >= 0) fols.push({ p, it, k: it.k, file: E.files[it.k]?.file || "", tr, rt: list[tr].rt, label: labelOf(list[tr], tr), fol: true });
    }
  }
  return out.concat(fols);
}

/** The window of a record as `api/manint` reads it: a name only when the user gave one, the drop lines of a split one. @param {any} it @param {number} file @param {number} tr */
const windowOf = (p, it, file, tr, ks, follow) => ({ file, tr, a: Math.min(it.a, it.b), b: Math.max(it.a, it.b), ...baseOf(it), ...noiseOf(p, it), ...(it.nz && it.nz.scope === "file" ? { noise_scope: "file" } : {}), ...(it.nm ? { label: it.nm } : {}), ...(it.splits && it.splits.length ? { splits: it.splits } : {}),
  ...(it.org ? { ...(edited(it) ? {} : { origin: it.org }), grp: it.grp } : {}), ...(follow ? { follow: true } : {}), ...(follow && it.fn ? { names: Object.fromEntries(Object.entries(it.fn).map(([key, n]) => [ks.indexOf(+String(key).split("|")[1]), n]).filter(([i]) => i >= 0)) } : {}) });
/** The windows JSON of the records (the followers are the engine's: only the windows drawn), files numbered in the order of `ks`. @param {Rec[]} recs @param {number[]} ks */
const windowsOf = (recs, ks) => JSON.stringify(recs.filter(r => !r.fol).map(r => windowOf(r.p, r.it, ks.indexOf(r.k), r.tr, ks, !!r.src)));
/** Snap both edges on this transition, exactly as manint::measure does. @param {Rec} r */
function bounds(r) {
  const { rt, it } = r, a = Math.min(it.a, it.b), b = Math.max(it.a, it.b);
  return rt?.length ? [rt[nearIdx(rt, a)], rt[nearIdx(rt, b)]] : [a, b];
}
/** Split rows lie within the snapped parent. The sample is the one of the record: after a switch of resolution `k` is a place in another list of files. @param {string[]} row @param {string[]} head */
function recOf(row, head) {
  const iS = col(head, "sample"), iA = col(head, "start_min"), iB = col(head, "end_min");
  const mine = st.recs.filter(r => sampleOf(r.file) === row[iS] && r.label === row[0]);
  return live(mine.find(r => !r.fol && bounds(r)[0] <= +row[iA] && +row[iB] <= bounds(r)[1])
    || mine.filter(r => r.fol).sort((x, y) => Math.abs(x.it.a - +row[iA]) - Math.abs(y.it.a - +row[iA]))[0] || null);   // a window applied from another sample: the nearest one of the channel
}
/** The same window of two copies of a record: an undo or redo rebuilds p.ints from JSON, so the objects differ but the id stays. @param {any} a @param {any} b */
const sameInt = (a, b) => a === b || (a.id != null && a.id === b.id);
/** The record with the integration the panel holds now (delInts, noise picks and renames act by identity): the records of the last sync name the objects an undo replaced;
 * null when the window is gone. A window that follows the sample shown is not in p.ints, and stays as it is. @param {Rec | null} rec */
function live(rec) {
  if (!rec || rec.fol) return rec;
  const it = rec.p.ints.find((/** @type {any} */ i) => sameInt(i, rec.it));
  return !it ? null : it === rec.it ? rec : { ...rec, it };
}

/** An area or height of the CSV (7.84077E+04) in the one form of the page; a baseline by its name; the time of a sample (minutes) as its tag («3h»). @param {string} v @param {string} col */
const fmt = (v, col) => col === "time_min" ? G.timeTag(v === "" ? null : +v) : col === "origin" ? ORIGINS()[v] || v : col === "ion_ratio_eu" || col === "ion_ratio_40" ? irVerdict(t, v) : col === "baseline" ? BASES()[v] || v : col === "overlap" ? (v === "drop" ? t("canali.manint.drop") : v) : /^-?\d(\.\d+)?E[+-]\d+$/.test(v) ? G.I18N.sciE(Number(v)) : v;
/** A channel as shown: the m/z, «q1 > q3», or «ione N». @param {string} c */
const chShown = c => c.replace(/^ion (\d+)$/, (_, n) => t("canali.sim.ion", { n: +n })).replaceAll(">", " > ");
const COPY = ["apex_rt_min", "area", "height"];
/** The two columns the eye looks for (the apex RT and the area): semi-bold on a light tint, header included (app.css `.manint-key`). */
const KEY = ["apex_rt_min", "area"];
document.addEventListener("filelist", () => { if (st.csv && st.conc !== concKey()) draw(); });      // a concentration corrected in the sample table: the card follows
/** A noise zone is set but the engine gives no S/N (fewer than 5 scans, constant, non-finite): «n/a», never 0 or infinity. @param {number} i */
const zoneMemo = { key: /** @type {string | null} */ (null), flags: /** @type {boolean[]} */ ([]) };
const hasZone = (/** @type {number} */ i) => {
  if (zoneMemo.key !== st.sig + st.csv + "|" + (st.byShape ? 1 : 0)) {      // once per table, not once per cell
    const head = rows(st.csv)[0] || [];
    zoneMemo.flags = rowsOf().map(r => { const rec = recOf(r, head); return !!rec && !!noiseOf(rec.p, rec.it).noise; });
    zoneMemo.key = st.sig + st.csv + "|" + (st.byShape ? 1 : 0);
  }
  return !!zoneMemo.flags[i];
};
/** A cell: its value as shown; apex, area and height are buttons that copy the CSV value (full precision); the name is an input. @param {string} v @param {string} col @param {number} i */
const cell = (v, col, i, sample = v) => col === "sn_zone" && v === "" && hasZone(i)
  ? h`<span class="manint-na" title="${t("noise.undef.title")}">${t("noise.na")}</span> <button type="button" class="manint-nz" data-nz="${i}" title="${t("int.tbl.pickNoise.title")}">${t("int.tbl.pickNoise")}</button>`
  : col === "sn_zone" && v === ""
  ? h`<button type="button" class="manint-nz" data-nz="${i}" title="${t("int.tbl.pickNoise.title")}">${t("int.tbl.pickNoise")}</button>`
  : col === "sample" ? colorOfSample(v)
    ? h`<span class="manint-sw" aria-hidden="true" style="background:${colorOfSample(v)}"></span>${sample}` : h`${sample}`
  : col === "label"
  ? h`<input type="text" class="manint-nm" maxlength="${NM_MAX}" data-nm="${i}" value="${v}" aria-label="${t("canali.manint.nm.aria")}" autocomplete="off" spellcheck="false">`
  : COPY.includes(col) && v !== ""
    ? h`<span class="manint-cp" role="button" tabindex="0" data-cp="${v}" aria-label="${t("canali.manint.cp.aria", { c: HEADS()[col] || col, v: fmt(v, col) })}" title="${t("canali.manint.cp")}">${fmt(v, col)}</span>`
    : h`${fmt(v, col)}`;

/** Open or closed as the user left it (NOMI key, this browser only). */
const OPEN = () => NOMI.KEY("manint.open");
const isOpen = () => { try { return localStorage.getItem(OPEN()) !== "0"; } catch (_) { return true; } };
/** @param {boolean} v */
const setOpen = v => { try { localStorage.setItem(OPEN(), v ? "1" : "0"); } catch (_) { /* this session only */ } };

/** The analyte a row names now: the user's name, else its channel (null = the window is gone). @param {Rec} r */
const nameNow = r => { const src = r.fol ? r.p.ints.find((/** @type {any} */ i) => i.id === r.it.srcId) : live(r)?.it; return src ? (r.fol ? G.SEGUE.name(src, r.it.key) : src.nm) || r.label : null; };
/** A name typed in a row. By default it names the whole group (the window drawn and what follows it in the other samples), kept on the window drawn
 * (undoable, saved with the session); a peak of "Integrate all files" names the same peak of the other samples (same transition, same `grp`).
 * `only` (Alt+Enter) gives it to this sample alone (`fn` of the window drawn). @param {Rec} rec @param {string} v @param {boolean} [only] */
function rename(rec, v, only = false) {
  const nm = v.trim().slice(0, NM_MAX), p = rec.p, tgt = rec.fol ? p.ints.find((/** @type {any} */ i) => i.id === rec.it.srcId) : rec.it;
  if (!tgt) return false;
  const now = rec.fol ? G.SEGUE.name(tgt, rec.it.key) : rec.it.nm || "";
  if (nm === now) return false;
  G.pushIh(p);
  if (rec.fol && only) { tgt.fn = { ...(tgt.fn || {}) }; if (nm) tgt.fn[rec.it.key] = nm; else delete tgt.fn[rec.it.key]; if (!Object.keys(tgt.fn).length) delete tgt.fn; }
  else {
    const same = !only && !rec.fol && tgt.grp != null && tgt.org === "auto" ? p.ints.filter((/** @type {any} */ i) => i.org === "auto" && i.ion === tgt.ion && i.grp === tgt.grp) : [tgt];
    for (const i of same) if (nm) i.nm = nm; else delete i.nm;
    if (rec.fol && tgt.fn) { delete tgt.fn[rec.it.key]; if (!Object.keys(tgt.fn).length) delete tgt.fn; }
  }
  renameInCal(now || rec.label, nm || rec.label, st.recs.map(nameNow));
  G.draw(p); G.uiSave(); return true;
}

/** The switches of the optional columns (S/N, chromatographic parameters, quality): INTOPT of picchi.js, one undoable setting. */
const optsHtml = () => typeof INTOPT === "undefined" ? "" : h`<span class="manint-opt" role="group" aria-label="${t("canali.manint.opt")}">${raw([["sn", "S/N", "int.tbl.sn.title"], ["par", t("int.tbl.par"), "int.tbl.par.title"], ["q", t("int.tbl.q"), "int.tbl.q.title"], ["au", t("canali.manint.au"), "canali.manint.au.title"], ["ir", t("canali.manint.ir"), "canali.manint.ir.title"]]
  .map(([k, l, tip]) => h`<label title="${t(tip)}"><input type="checkbox" data-opt="${k}"${raw(INTOPT[k] ? " checked" : "")}> ${l}</label>`).join(""))}</span>`;
/** The role of a sample's file (sample, blank, standard...) as the sheets of the Excel file write it. @param {string} name */
const roleOf = name => { const f = (typeof E !== "undefined" ? E.files : []).find((/** @type {any} */ x) => x && !x.gone && sampleOf(x.file || "") === name), k = f ? SAMPLES.kindOf(f) : "sample";
  return t(`export.int.role.${k === "calibration" ? "std" : ["sample", "blank", "dark", "infusion", "std", "qc"].includes(k) ? k : "sample"}`); };
/** The CSV of every row of the card: the transitions or the traces, one table when there are both. */
const cardCsv = () => { const X = G.MANTR, x = X && X.count() ? X.csv() : ""; return shownCsv(st.csv && x ? joined(st.csv, x, st.ks, X.ks()) : st.csv || x); };
const TEXT_COLS = ["channel", "sample", "label", "baseline", "origin", "overlap", "panel", "correction", "conc_unit", "area_unit"];
/** One sheet of the Excel file from a table of the engine: its header as shown, the numbers as numbers, the role of the file last. @param {string} text @param {string} name @param {Record<string, string>} labels */
function sheetOf(text, name, labels) {
  const all = rows(text), head = all[0] || [], iS = col(head, "sample"), iA = col(head, "start_min"), body = all.slice(1).filter(r => r[iS] !== "sum" || r[iA] !== "");
  const conc = !head.includes("conc") && body.some(r => concOfSample(r[iS]));      // the traces of the page carry their own
  return { name, head: [...head.map(c => labels[c] || HEADS()[c] || c), t("export.int.role"), ...(conc ? [HEADS().conc] : [])],
    rows: body.map(r => [...r.map((v, i) => i === iS ? shownSample(v, r[head.indexOf("file")]) : v !== "" && !TEXT_COLS.includes(head[i]) && Number.isFinite(+v) ? +v : v), roleOf(r[iS]), ...(conc ? [concOfSample(r[iS])] : [])]), widths: [...head.map(c => TEXT_COLS.includes(c) ? 20 : 14), 12, ...(conc ? [12] : [])] };
}
/** The Excel file of the card: one sheet per table (the files' transitions, the traces the page makes), the engine's numbers. */
function xlsx() {
  const X = G.MANTR, sheets = [];
  if (st.csv) sheets.push(sheetOf(st.csv, t("int.xlsx.sheet"), {}));
  if (X && X.count()) sheets.push(sheetOf(X.csv(), sheets.length ? t("canali.manint.xlsx.traces") : t("int.xlsx.sheet"), X.labels()));
  if (sheets.length) G.dlx(t("int.xlsx.file"), sheets, { table: "integration", ...provOf(st.ks, G.MANTR) });
}
/** The Calibration view (quancurve.js, loaded on the first click) on the tables of the card. */
const qcalOpen = () => loadScript("m:quancurve.js").then(async () => openReport(G.QUANCURVE, "qcal.fail"));
/** The Calibration button: grey with its reason while fewer than two open files are standards with a concentration in the sample table. */
function qcalBtn() {
  const n = SAMPLES_DOC.doc(E.files.filter(f => f && !f.gone)).samples.filter((/** @type {any} */ s) => (s.kind === "std" || s.kind === "calibration") && s.concentration != null).length;
  return h`<button type="button" class="manint-ic manint-xl" data-qcal title="${n < 2 ? t("qcal.need") : t("qcal.open")}"${raw(n < 2 ? " disabled" : "")}><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true" focusable="false"><path d="M2.5 13.5l11-10"/><circle cx="4.5" cy="10.5" r="1.2" fill="currentColor"/><circle cx="8" cy="8.2" r="1.2" fill="currentColor"/><circle cx="11.5" cy="4.6" r="1.2" fill="currentColor"/></svg><span>${t("qcal.title")}</span></button>`;
}
/** Puts the Calibration button after the Excel one, wired (each draw and each change of the sample table). @param {Element | null} el */
const qcalPut = el => { const x = el && el.querySelector(".manint-head [data-xlsx]"); if (!x) return; el.querySelector("[data-qcal]")?.remove(); x.insertAdjacentHTML("afterend", qcalBtn()); el.querySelector("[data-qcal]")?.addEventListener("click", qcalOpen); };
document.addEventListener("filelist", () => qcalPut(document.getElementById("manint")));
/** The switches: each one is an undoable setting (`peaks.settings`), then the table is asked again with the columns. @param {HTMLElement} el */
function wireOpts(el) {
  el.querySelectorAll("input[data-opt]").forEach(i => i.addEventListener("change", () => {
    const k = /** @type {HTMLInputElement} */ (i).dataset.opt || "";
    COMMANDS.run("peaks.settings", COMMANDS.GLOBAL, () => { INTOPT[k] = /** @type {HTMLInputElement} */ (i).checked; }); st.sig = ""; soon(); uiSave();
  }));
  el.querySelectorAll("button[data-nz]").forEach(b => b.addEventListener("click", e => {
    e.stopPropagation();
    const rec = recOf(rowsOf()[Number(/** @type {HTMLElement} */ (b).dataset.nz)], rows(st.csv)[0] || []); if (!rec) return;
    if (rec.fol) { nearMsg(t("noise.follow.none")); return; }      // a follower is a view of another sample's window: its region is chosen on that window
    rec.p._pickNoise = rec.it; G.reveal(rec.p); G.stepMsg(rec.p, t("int.pickNoise.msg"), true);
  }));
}
const rowsOf = () => { const all = rows(st.csv), head = all[0] || [], iS = col(head, "sample"), iA = col(head, "start_min"); return ordered(all.slice(1).filter(r => r[iS] !== "sum" || r[iA] !== ""), head); };

/** Opens the carry-over dialog on the tables of the card (transitions, traces). */
const carryOpen = () => loadScript("m:carryover.js").then(async () => openReport(G.CARRYOVER, "carry.fail"));
/** The carry-over button: grey with its reason until a blank and another file are open (carryover.js, loaded on the first click, finds their order). */
function carryBtn() {
  const kinds = E.files.filter(f => f && !f.gone).map(f => SAMPLES_DOC.kindOf(f));
  const why = !kinds.includes("blank") ? t("carry.need.blank") : kinds.some(k => k !== "blank") ? "" : t("carry.need.after");
  return h`<button type="button" class="manint-ic manint-xl" data-carry aria-label="${t("carry.open")}" title="${why || t("carry.open")}"${raw(why ? " disabled" : "")}>${raw(ICON.carry)}</button>`;
}
// a role changed in the sample table: only the carry-over button follows (its state and reason)
document.addEventListener("filelist", () => { const b = document.querySelector("#manint [data-carry]"); if (b) b.outerHTML = carryBtn(); const n = document.querySelector("#manint [data-carry]"); if (n && n !== b) n.addEventListener("click", carryOpen); });
/** Unique drawn source, never nearest time. @param {string[]} row @param {string[]} head */
function batchSource(row, head) {
  const id = row[col(head, "sample_id")], k = id ? st.ks[Number(id)] : undefined;
  if (k == null || row[col(head, "origin")] !== "manual") return null;
  const matches = st.recs.filter(r => !r.fol && r.k === k && r.label === row[0] && !r.it.splits?.length &&
    bounds(r)[0] === +row[col(head, "start_min")] && bounds(r)[1] === +row[col(head, "end_min")]);
  return matches.length === 1 ? live(matches[0]) : null;
}
const batchTargets = () => E.panels.filter(p => p && ESP.mrm(p)).flatMap(p => G.INTCMP?.committed(p) ?? p.ints ?? []).filter(i => i.batch && !i.fol);
function downloadBatch() {
  const json = batchJson(batchTargets(), E.files, baseOf);
  if (!json) return G.toast(t("canali.manint.batchUnavailable"));
  G.dl("integration-batch.json", json, "application/json");
}
/** The first integration (just made by hand, not one that a reload brings back) opens the card under the panels, often below the window: the page moves up just enough to show its first rows, and never so far that more than half of the integrated chart goes under the bar. @param {HTMLElement} el */
function bringUp(el) {
  const p = E.active?.el, bar = document.getElementById("pbar"), need = el.getBoundingClientRect().top + Math.min(el.offsetHeight, 150) - innerHeight, room = p?.isConnected ? p.getBoundingClientRect().top + p.offsetHeight / 2 - Math.max(0, bar?.getBoundingClientRect().bottom || 0) : need;
  if (need > 0 && room > 0) window.scrollBy({ top: Math.min(need, room) });
}
function draw() {
  const el = card(); if (!el) return;
  const all = rows(st.csv), head = all[0] || [], iS = col(head, "sample"), iA = col(head, "start_min"), iO = col(head, "origin"), body = ordered(all.slice(1).filter(r => r[iS] !== "sum" || r[iA] !== ""), head);
  st.conc = concKey(); const iC = body.some(r => concOfSample(r[iS])) ? head.length : -1; if (iC > 0) { head.push("conc"); body.forEach(r => r.push(concOfSample(r[iS]))); }
  const X = G.MANTR, xn = X ? X.count() : 0, total = body.length + xn;      // + the windows on the traces the page makes itself (integrazioni-tracce.js)
  const had = st.had; st.had = total;
  if (!total) { el.hidden = true; el.innerHTML = ""; return; }
  const csv = cardCsv();      // what the buttons give is what this draw shows
  if (had === 0) setOpen(true);      // an integration after none opens the card; otherwise it stays as the user left it (a reload included)
  const H = HEADS(), tips = TIPS(), cols = head.map((_, i) => i).filter(c => head[c] === "origin" ? body.some(r => r[c] !== "manual") : !["sample_id", "file"].includes(head[c]) && (!["overlap", "pv", "shift_min", "cut_pct", "shape", "shape_points", ...IR_COLS].includes(head[c]) || body.some(r => r[c] !== ""))), open = isOpen(), plain = ["channel", "sample", "time_min", "baseline", "overlap", "label", "origin", "auto_state", "ion_ratio_eu", "ion_ratio_40"];
  if (iC > 0) { cols.pop(); cols.splice(cols.indexOf(col(head, "time_min")) + 1, 0, iC); }      // after the time, as in the table of the traces
  const cls = (/** @type {string} */ c) => [plain.includes(c) ? "" : "num", KEY.includes(c) ? "manint-key" : ""].filter(Boolean).join(" "), clsAttr = (/** @type {string} */ c) => cls(c) ? ` class="${cls(c)}"` : "";
  // the shape column sorts (a native button in its header, the order in aria-sort): the samples where an interference changed the peak come first
  const ths = cols.map(c => head[c] === "shape" ? h`<th scope="col" class="num" aria-sort="${st.byShape ? "ascending" : "none"}"><button type="button" class="manint-sort" data-shsort title="${tips.shape}">${H.shape}</button></th>`
    : h`<th scope="col"${raw(clsAttr(head[c]))}${raw(tips[head[c]] ? h` title="${tips[head[c]]}"` : "")}>${H[head[c]] || head[c]}</th>`).join("");
  const trs = body.map((r, i) => {
    const rec = recOf(r, head), src = batchSource(r, head), who = { ch: chShown(r[0]), s: shownSample(r[iS], r[head.indexOf("file")]) };
    const preview = src && src.p._a?.sr?.some(s => s.k !== src.k) ? h`<button type="button" data-batch="${i}" aria-haspopup="dialog" aria-label="${t("canali.batch.aria", who)}">${t("canali.batch.open")}</button>` : "";
    const act = rec && !rec.fol ? h`<button type="button" class="manint-x" data-del="${i}" aria-label="${t("canali.manint.del.aria", who)}" title="${t("canali.manint.del")}">×</button>` : "";
    const gate = rec && rec.it && rec.it.gate;      // a peak a shape gate forced (integra-tutti.js): «forced» after its origin, the failed checks as its tip
    const tds = cols.slice(1).map(c => h`<td${raw(clsAttr(head[c]))}${raw(head[c] === "origin" && !gate && rec?.it?.auto?.tail ? h` title="${t("int.tail.tip")}"` : head[c] === "origin" && gate ? h` title="${gate.why}"` : head[c] === "origin" && r[c] === "unmatched" ? h` title="${t("canali.manint.unmatched.tip")}"` : "")}>${raw(head[c] === "label" && !rec ? h`${r[c]}` : cell(r[c], head[c], i, who.s))}${head[c] === "origin" && gate ? " · " + t("int.gate.tag") : ""}</td>`).join("");
    return h`<tr data-org="${r[iO]}"${raw(gate ? ' data-gate="forced"' : "")}${raw(rec?.it?.auto?.tail ? ' data-tail="1"' : "")}${raw(rec ? h` class="manint-go" data-go="${i}" tabindex="0" aria-label="${t("canali.manint.show.aria", who)}"` : "")}><th scope="row">${chShown(r[cols[0]])}</th>${raw(tds)}<td>${raw(preview)}${raw(act)}</td></tr>`;
  }).join("");
  el.innerHTML = h`<div class="manint-head"><h3><button type="button" class="manint-tg" id="manint-h" aria-expanded="${open ? "true" : "false"}" aria-controls="manint-b" aria-describedby="manint-d" title="${t("canali.manint.note")}"><svg class="manint-chev" width="12" height="12" viewBox="0 0 10 10" fill="currentColor" aria-hidden="true" focusable="false"><path d="M1.5 3.5h7L5 7.5z"/></svg>${t("canali.manint.title", { n: total })}</button></h3>
<button type="button" class="manint-ic" data-dl aria-label="${t("canali.manint.csv")}" title="${t("canali.manint.csv")}">${raw(ICON.dl)}</button><button type="button" class="manint-ic" data-copy aria-label="${t("canali.manint.copy")}" title="${t("canali.manint.copy")}">${raw(ICON.copy)}</button><button type="button" class="manint-ic manint-xl" data-xlsx aria-label="${t("canali.manint.xlsx")}" title="${t("canali.manint.xlsx")}">${raw(ICON.dl)}<span aria-hidden="true">xlsx</span></button>${raw(batchTargets().length ? h`<button type="button" class="manint-tg" data-batch-json title="${t("canali.manint.batchTip")}" aria-label="${t("canali.manint.batchTip")}">${raw(ICON.dl)}${t("canali.manint.batchJson")}</button>` : "")}${raw(carryBtn())}${raw(optsHtml())}<span id="manint-d" class="sr-only">${t("canali.manint.note")}</span><span id="manint-live" class="sr-only" role="status" aria-live="polite"></span></div>
<div id="manint-b" class="manint-wrap" tabindex="0" role="region" aria-labelledby="manint-h" aria-describedby="manint-d"${raw(open ? "" : " hidden")}>${raw(body.length ? h`<table class="qq-tab">
<thead><tr>${raw(ths)}<th scope="col"><span class="sr-only">${t("canali.manint.h.act")}</span></th></tr></thead><tbody>${raw(trs)}</tbody></table>` : "")}${raw(X ? X.html() : "")}${raw(sumHtml())}</div>${raw(st.log.length && body.some(r => r[iO] === "auto" || r[iO] === "unmatched") ? h`<details class="manint-log"><summary>${t("canali.manint.log.h")}</summary><ul>${raw(st.log.map(l => h`<li>${l}</li>`).join(""))}</ul></details>` : "")}`;
  const ws = document.getElementById("v-workspace");
  el.hidden = !(ws && ws.dataset.work === "panels");
  // told when integrations reach more samples than before (the rows of another sample that the engine applied)
  const reach = new Set(body.filter(r => r[col(head, "origin")] !== "manual").map(r => r[iS])).size, lv = el.querySelector("#manint-live");
  if (lv && reach > st.reach) lv.textContent = t("canali.manint.applied", { n: reach });
  st.reach = reach;
  if ((had === 0 || (had === null && navigator.userActivation?.isActive)) && !el.hidden) FRAME.next(() => bringUp(el));
  if (lv && st.say) { lv.textContent = st.say; st.say = ""; }
  const tg = /** @type {HTMLElement} */ (el.querySelector(".manint-tg")), bx = /** @type {HTMLElement} */ (el.querySelector("#manint-b"));
  qcalPut(el);
  tg.addEventListener("click", () => { const v = bx.hidden; bx.hidden = !v; tg.setAttribute("aria-expanded", String(v)); setOpen(v); });
  wireOpts(el);
  el.querySelector("[data-xlsx]")?.addEventListener("click", xlsx);
  el.querySelector("[data-shsort]")?.addEventListener("click", () => { st.byShape = !st.byShape; draw(); /** @type {HTMLElement | null} */ (el.querySelector("[data-shsort]"))?.focus(); });
  el.querySelector("[data-carry]")?.addEventListener("click", carryOpen);
  el.querySelector("[data-batch-json]")?.addEventListener("click", downloadBatch);
  el.querySelector("[data-dl]")?.addEventListener("click", () => G.dl("manual-integrations.csv", csv, "text/csv", { table: "manint", ...provOf(st.ks, G.MANTR) }));
  el.querySelector("[data-copy]")?.addEventListener("click", e => copy(xn ? rows(csv) : all, /** @type {HTMLElement} */ (e.currentTarget)));
  /** A row shows its integration on the chart (click, Enter or Space); its X deletes it. @param {Element} b */
  const show = b => { const rec = recOf(body[Number(/** @type {HTMLElement} */ (b).dataset.go)], head); if (rec) { G.reveal(rec.p); G.draw(rec.p); } };
  el.querySelectorAll("tr[data-go]").forEach(b => {
    b.addEventListener("click", e => { if (!/** @type {Element} */ (e.target).closest("button, input")) show(b); });
    b.addEventListener("keydown", e => { const k = /** @type {KeyboardEvent} */ (e); if (k.target === b && (k.key === "Enter" || k.key === " ")) { k.preventDefault(); show(b); } });
  });
  // a copyable cell: click (by the pointer), Enter or Space (by the cell); never shows the row's integration
  el.querySelectorAll("[data-cp]").forEach(c => {
    const go = (/** @type {number} */ x, /** @type {number} */ y) => G.AREACOPY && G.AREACOPY.put(/** @type {HTMLElement} */ (c).dataset.cp || "", x, y);
    c.addEventListener("click", e => { e.stopPropagation(); const m = /** @type {MouseEvent} */ (e); go(m.clientX, m.clientY); });
    c.addEventListener("keydown", e => {
      const k = /** @type {KeyboardEvent} */ (e); if (k.key !== "Enter" && k.key !== " ") return;
      k.preventDefault(); k.stopPropagation(); const b = c.getBoundingClientRect(); go(b.left + b.width / 2, b.bottom);
    });
  });
  // the name of a row: kept on blur or Enter, Esc gives back the name it had
  el.querySelectorAll("input[data-nm]").forEach(n => {
    const inp = /** @type {HTMLInputElement} */ (n), at = () => recOf(body[Number(inp.dataset.nm)], head), first = at(); let was = inp.value;      // `at` at the event: an undo in between replaces the integration
    if (first && st.focus === first.it) { st.focus = null; inp.focus(); }
    inp.addEventListener("keydown", e => {
      e.stopPropagation();
      if (e.key === "Escape") { e.preventDefault(); inp.value = was; inp.blur(); }
      else if (e.key === "Enter") { e.preventDefault(); const rec = at(); was = inp.value; if (rec && rename(rec, inp.value, e.altKey)) st.focus = rec.it; }
    });
    inp.addEventListener("blur", () => { const rec = at(); if (rec && inp.value !== was) rename(rec, inp.value); });      // only what the user typed: the redraw after an undo blurs the field too
  });
  if (X) X.bind(el);
  el.querySelectorAll("[data-batch]").forEach(b => b.addEventListener("click", () => {
    const src = batchSource(body[Number(b.getAttribute("data-batch"))], head);
    if (src) void import("./integra-batch-entry.js").then(m => m.openBatch(src, followKey, baseOf, chShown(src.label)))
      .catch(() => G.toast(t("canali.batch.error")));
  }));
  el.querySelectorAll("[data-del]").forEach(b => b.addEventListener("click", () => {
    const rec = recOf(body[Number(/** @type {HTMLElement} */ (b).dataset.del)], head); if (rec) G.delInts(rec.p, [rec.it]);
  }));
}

/** The engine rows as TSV (raw numbers, so a spreadsheet reads them) after the provenance line; «Copiato!» or the failure by the button. @param {string[][]} all @param {HTMLElement} b */
async function copy(all, b) {
  let ok = true;
  try { await G.clipboardCopy({ "text/plain": await PROV.tsv(shownRows(all).map(tsvLine).join("\n") + "\n", { table: "manint", ...provOf(st.ks, G.MANTR) }) }); } catch (_) { ok = false; }
  const r = b.getBoundingClientRect(); if (G.AREACOPY) G.AREACOPY.say(r.left + r.width / 2, r.bottom, ok);
}

/** The summary of manual against automatic areas of each table with the `auto` columns (api/mansummary, manint::auto_summary), in the order of the tables. */
async function summaries() {
  const out = [];
  for (const csv of [st.csv, G.MANTR ? G.MANTR.csv() : ""]) {
    if (!csv || !(rows(csv)[0] || []).includes("auto_state")) continue;
    try { const r = await fetch("api/mansummary", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ csv }) }); const v = r.ok ? JSON.parse(await r.text()) : null; if (v) out.push(v); } catch (_) { /* no line */ }
  }
  return out;
}
/** One line per summary: median and largest difference, rows compared of rows. */
const sumHtml = () => st.sums.map((/** @type {any} */ v) => h`<p class="manint-sum muted sm" data-autosum>${t("canali.manint.auto.sum", { m: v.median_abs_diff_pct?.toFixed(1) ?? "–", x: v.max_abs_diff_pct?.toFixed(1) ?? "–", c: v.compared, n: v.rows })}</p>`).join("");
/** Asks the engine for the table of the records; false when it refused or is missing. */
async function ask() {
  const n = ++st.busy; if (!st.recs.length) { st.csv = ""; return true; }
  try {
    const r = await fetch(`api/manint?k=${st.ks.join(",")}&sums=0&tm=${encodeURIComponent(st.times)}&kd=${encodeURIComponent(kindsOf(st.ks))}&w=${encodeURIComponent(withCols(st.windows))}${alkanes() ? `&alkanes=${encodeURIComponent(alkanes())}` : ""}`);
    const text = r.ok ? await r.text() : "";
    if (n === st.busy) st.csv = text;
    return r.ok;
  } catch (_) { if (n === st.busy) st.csv = ""; return false; }
}

const alkanes = () => { const a = G.MZLAB_ALKANES; return a && !a.f.gone && E.files.includes(a.f) ? JSON.stringify(a.doc) : ""; };      // the series picked in ident-ei.js while its file is open; "" = no column RI
/** The table follows the integrations (asked again only when a window, a baseline or a file changes) and the work area. */
async function sync() {
  if (!G.MANTR && E.panels.some(p => p && p.ints && p.ints.length && !ESP.mrm(p))) await loadScript("m:integrazioni-tracce.js");
  const xch = G.MANTR ? await G.MANTR.sync() : false;
  const recs = await records(), ks = [...new Set(recs.map(r => r.k))].sort((a, b) => a - b), windows = windowsOf(recs, ks);
  const times = JSON.stringify(ks.map(k => E.files[k].time ?? null)), colors = JSON.stringify(ks.map(k => E.files[k].color || "")), sig = ks.join(",") + times + kindsOf(ks) + colors + windows + optCols() + alkanes() + recs.some(r => !r.fol && r.it.batch);   // the time points of the samples as the table of the files has them
  if (sig !== st.sig || xch !== false) {
    st.sig = sig; st.recs = recs; st.ks = ks; st.windows = windows; st.times = times;
    if (!await ask()) {
      st.sig = ""; st.sums = []; draw();   // drop the stale rows and their Copy handler, retry on the next refresh
      return false;
    }
    st.sums = optCols().includes("auto") ? await summaries() : [];
    noiseFacts();
    if (sig === st.sig) {
      draw();
      // Redrawing split labels schedules another refresh. Never loop on a failed trace request.
      if (xch !== null) for (const r of recs) if (r.it.splits) G.draw(r.p);
    }
  } else {
    st.recs = recs;
    const el = card(), ws = document.getElementById("v-workspace");
    if (el && (st.csv || (G.MANTR && G.MANTR.count()))) el.hidden = !(ws && ws.dataset.work === "panels");
  }
  return xch !== null;
}

/** The facts the engine wrote for each noise region (`noise_scans`, `noise_sd`, `noise_flag`) go to the chart (noise-info.js); a panel is drawn again when they changed. */
function noiseFacts() {
  const nf = G.NOISEINFO;
  if (!nf) { if (typeof G.loadScript === "function") G.loadScript("noise-info.js").then(() => noiseFacts()).catch(() => { /* the readout stays without numbers */ }); return; }
  const redraw = new Set(), seen = new Map();   // panel → ids that have a fact now
  const tables = [{ csv: st.csv, of: recOf }];
  if (G.MANTR && G.MANTR.factRows) tables.push({ csv: G.MANTR.csv(), of: null });
  for (const t of tables) {
    const all = t.csv ? rows(t.csv) : [], head = all[0] || [], iN = col(head, "noise_scans"), iS = col(head, "noise_sd"), iF = col(head, "noise_flag");
    if (iN < 0) continue;
    const list = t.of ? all.slice(1).map(row => ({ row, rec: recOf(row, head) })) : G.MANTR.factRows(all);
    for (const { row, rec } of list) {
      if (!rec || rec.fol || row[iN] === "") continue;
      const f = { n: +row[iN], sd: row[iS] === "" ? null : +row[iS], flags: row[iF] ? row[iF].split(";") : [] };
      if (!seen.has(rec.p)) seen.set(rec.p, new Set());
      seen.get(rec.p).add(rec.it.id);
      if (nf.setFact(rec.p, rec.it, f)) redraw.add(rec.p);
    }
  }
  E.panels.forEach(p => { if (p && nf.keepFacts(p, seen.get(p) || new Set())) redraw.add(p); });
  redraw.forEach(p => G.draw(p));
}

/** Where a record splits at `depth` (0..1): the times of the engine (`api/manvalley`, manint::valleys_text), null when it refused. @param {any} it @param {number} depth */
async function valleys(it, depth) {
  const m = /^m\|(\d+)\|(.+)$/.exec(it.key || ""), b = baseOf(it); if (!m || !b) return null;
  try {
    const list = await getMrm(+m[1]), tr = list.findIndex((/** @type {any} */ x) => String(x.id) === m[2]); if (tr < 0) return null;
    const w = JSON.stringify({ file: 0, tr, a: Math.min(it.a, it.b), b: Math.max(it.a, it.b), ...b });
    const r = await fetch(`api/manvalley?k=${m[1]}&depth=${depth}&w=${encodeURIComponent(w)}`);
    return r.ok ? JSON.parse(await r.text()).splits : null;
  } catch (_) { return null; }
}

/** The parts of a split record as the engine measured them (the rows of the table: apex, area, height), left to right; null when the record is not split or the
 * table does not have its parts yet. Drawn as one label each (grafici.js). @param {any} it */
function parts(it) {
  const rec = st.recs.find(r => sameInt(r.it, it)); if (!rec || !it.splits || !it.splits.length) return null;
  const all = rows(st.csv), head = all[0] || [], c = (/** @type {string} */ n) => head.indexOf(n), f = E.files[rec.k], [lo, hi] = bounds(rec);
  const mine = all.slice(1).filter(r => r[c("sample")] === sampleOf(f && f.file || "") && r[0] === rec.label && +r[c("start_min")] >= lo && +r[c("end_min")] <= hi);
  const cuts = new Set(it.splits.filter((/** @type {number} */ x) => x > lo && x < hi)).size;
  return mine.length > 1 && mine.length === cuts + 1 ? mine.map(r => ({ rt: +r[c("apex_rt_min")], area: +r[c("area")], height: +r[c("height")], wait: false })) : null;
}

/** @type {WeakMap<any, { sig: string, source: MzFile, by: WeakMap<MzFile, { a: number, b: number, origin: string, shift: number, line?: number[] }>, ask: WeakSet<MzFile> }>} */ const FW = new WeakMap();
const followKey = (/** @type {any} */ src) => JSON.stringify([src.key, Math.min(src.a, src.b), Math.max(src.a, src.b), baseOf(src)]);
/** Where a window drawn on one sample lands on sample `k` (api/manfollow, manint::follow_text: the apex searched within the window's width on each side),
 * undefined until the engine answers (the panel is then drawn again); asked for the samples shown, and again only for one that comes later.
 * @param {any} p @param {any} src @param {number} k @param {any[]} sr */
function follow(p, src, k, sr) {
  const source = E.files[src.k], target = E.files[k];
  if (!source || source.gone || !target || target.gone) return undefined;
  const a = Math.min(src.a, src.b), b = Math.max(src.a, src.b), sig = followKey(src);
  let c = FW.get(src);
  if (!c || c.sig !== sig || c.source !== source) {
    c = { sig, source, by: new WeakMap(), ask: new WeakSet() };
    FW.set(src, c);
  }
  const got = c.by.get(target); if (got) return got;
  const want = [...new Set(sr.map(s => s.k))].filter(x => {
    const f = E.files[x];
    return f && !f.gone && f !== source && !c.by.has(f) && !c.ask.has(f);
  });
  if (want.length) { want.forEach(x => c.ask.add(E.files[x])); askFollow(p, src, a, b, want, c); }
  return undefined;
}
/** @param {any} p @param {any} src @param {number} a @param {number} b @param {number[]} ks @param {any} c */
async function askFollow(p, src, a, b, ks, c) {
  const all = [src.k, ...ks], files = all.map(k => E.files[k]);
  const current = () => FW.get(src) === c && E.files[src.k] === c.source && !c.source.gone && followKey(src) === c.sig;
  let settled = false;
  try {
    const m = /^m\|(\d+)\|(.+)$/.exec(src.key || ""); if (!m || +m[1] !== src.k) return;
    const list = await getMrm(src.k), tr = list.findIndex((/** @type {any} */ x) => String(x.id) === m[2]);
    if (tr < 0 || !current()) return;
    const r = await fetch(`api/manfollow?k=${all.join(",")}&w=${encodeURIComponent(JSON.stringify({ file: 0, tr, a, b, ...baseOf(src) }))}`);
    if (!r.ok) return;
    const rows = JSON.parse(await r.text());
    if (!current()) return;
    let changed = false;
    for (const e of rows) {
      const f = files[e.file];
      if (!Number.isInteger(e.file) || e.file <= 0 || !f || f.gone || E.files[all[e.file]] !== f) continue;
      c.by.set(f, { a: e.a, b: e.b, origin: e.origin, shift: e.shift, ...(e.line ? { line: e.line } : {}) });
      changed = true;
    }
    settled = true;
    if (changed) G.draw(p);
  } catch (_) { /* the window stays where the source put it */ }
  finally {
    // Undo can restore the same object. Retry discarded requests, but keep
    // valid no-match results and never clear a replacement's pending request.
    for (let i = 1; i < files.length; i++) {
      const f = files[i];
      if (!settled || f.gone || E.files[all[i]] !== f) c.ask.delete(f);
    }
  }
}

let timer = /** @type {ReturnType<typeof setTimeout> | undefined} */ (undefined);
// Both tables cache their signature before the response arrives. Serialize refreshes so a
// matching signature cannot make a report read the previous CSV while that request is in flight.
let pending = Promise.resolve(true);
const refresh = () => {
  clearTimeout(timer); timer = undefined;
  pending = pending.then(sync, sync);
  return pending;
};
async function openReport(/** @type {any} */ report, /** @type {string} */ failure) {
  const tables = await reportTables().catch(() => null);
  if (!tables) { G.toast(t(failure)); return; }
  return report.open(tables);
}
async function reportTables() {
  let job = refresh();
  for (;;) {
    const ok = await job;
    if (timer !== undefined) job = refresh();
    else if (pending !== job) job = pending;
    else if (!ok) return null;
    else return [st.csv, G.MANTR && G.MANTR.count() ? G.MANTR.csv() : ""];
  }
}
/** Every redraw of a panel calls this: one sync after the last of a burst (a dragged edge redraws at every move). */
const soon = () => { clearTimeout(timer); timer = setTimeout(refresh, 150); };

/** The notice and the per-file log of an automatic integration, shown at the next draw of the card. @param {string} say @param {string[]} log */
const report = (say, log) => { st.say = say; st.log = log; st.sig = ""; };

/** «Copy peak list» of the chart menu: the same TSV as the table button, after the latest sync. @param {number} x @param {number} y */
async function copyList(x, y) {
  const job = await refresh(), csv = job ? cardCsv() : ""; if (!csv) return false;
  let ok = true;
  try { await G.clipboardCopy({ "text/plain": await PROV.tsv(rows(csv).map(tsvLine).join("\n") + "\n", { table: "manint", ...provOf(st.ks, G.MANTR) }) }); } catch (_) { ok = false; }
  if (G.AREACOPY) G.AREACOPY.say(x, y, ok);
  return ok;
}
G.MANINT = { copyList, rows, shownSample, report, opts: optCols, wrap: withCols, alkanes, sync: soon, now: refresh, valleys, parts, follow, state: () => ({ ks: [...st.ks], windows: st.windows, csv: st.csv, names: st.ks.map(k => E.files[k]?.file || ""), times: Object.fromEntries(st.ks.flatMap(k => E.files[k] ? [[E.files[k].label, E.files[k].time ?? null]] : [])) }) };
for (const e of ["samples", "mzlab-alkanes"]) document.addEventListener(e, soon);      // a time point typed in the sample table, an alkane run picked: a column changes
soon();
