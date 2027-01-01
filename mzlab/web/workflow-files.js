// @ts-strict
// The files of WORKFLOW (workflow.js), read on the first export or opening: writing and applying a .mzflow, the spectra of a panel or of a whole file as
// MGF, MSP, MassBank or SIRIUS text (the engine writes it), and the scans a drawn spectrum was made of.
/** WORKFLOW as workflow.js put it on the page: the log and the calls that answer at once. @type {any} */
const WF = /** @type {any} */ (window).WORKFLOW;
const { FORMAT, logOp, buildWorkflow, splitOps, extractSpecData } = WF;
/** The precursor window (Da) of a request: unit resolution, or a high-resolution file; a value written with one decimal stands for every precursor that rounds to it (`hrroutes::precursor_tol`). */
const precTol = (lr, q) => (lr ? 0.6 : q != null && Math.abs(q * 10 - Math.round(q * 10)) < 1e-6 ? 0.0501 : 0.02);
/** The scans a drawn spectrum was made of: the scan list `t` of its level and filter, and the rows `on` of it. */
async function windowScans(p, item, isLr) {
  const d = item.d, lv = p.level || 1, ask = item.prec ?? p.prec, want = ask == null || ask === "" ? null : +ask, tol = precTol(isLr, want), lo = Math.min(p.r0, p.r1), hi = Math.max(p.r0, p.r1);
  const url = `api/scanlist?k=${item.f?.k ?? p.k}&level=${lv}${p.filt ? "&filt=" + encodeURIComponent(p.filt) : ""}`, t = await (typeof memo === "function" ? memo(url, () => J(url)) : J(url));
  const ids = d.scan?.sids ?? (d.sid != null ? [d.sid] : null);          // `sids`: a mean of chosen scans (DDA)
  const on = ids ? ids.map(s => t.sid.indexOf(s)).filter(j => j >= 0) : t.rt.flatMap((r, j) => (r >= lo - 5e-5 && r <= hi + 5e-5 && (want == null || lv < 2 || Math.abs(t.prec[j] - want) <= tol) ? [j] : []));
  return !on.length || d.sid == null && on.length !== (ids ? ids.length : d.scans) ? null : { t, on, lv };          // null: another file of the overlay gave its nearest scan
}
/** The precursor the scans of a window share, as the file writes it (not the rounded one of the menu); null when they state none or several. */
const shared = ({ t, on, lv }, isLr) => { const q = lv > 1 ? t.prec[on[0]] : null; return q != null && on.every(j => Math.abs(t.prec[j] - q) <= precTol(isLr)) ? q : null; };
const sharedPrecursor = async (p, item, isLr) => { const w = await windowScans(p, item, isLr); return w && shared(w, isLr); };
/** The record of a drawn spectrum with what the scan table says of it: the scan number (`first-last` for the mean of a window), its time and the precursor its scans share, as `spectrum export --rt A,B` does. */
async function scanRecord(p, item, data) {
  const d = item && item.d;
  if (!data || d.scan || (d.prec ?? d.ion) != null || d.sid == null && (!(d.scans > 0) || p.r0 == null)) return data;
  const w = await windowScans(p, item, data.isLr);
  if (!w) return data;
  const { t, on, lv } = w;
  const a = on[0], b = on[on.length - 1], q = shared(w, data.isLr);
  data.sid = data.spec.sid = a === b ? t.no[a] : `${t.no[a]}-${t.no[b]}`; data.spec.rt = t.rt[a] == null ? null : (t.rt[a] + t.rt[b]) / 2;
  if (q != null) data.spec.prec = q;
  if (lv > 1 && !data.isLr) {          // the charge they share, as the CLI writes it
    const D = await J(`api/dda?k=${item.f?.k ?? p.k}`).catch(() => null), z = D && D.sid ? on.map(j => D.z[D.sid.indexOf(t.sid[j])]) : [];
    if (z.length && z[0] && z.every(c => c === z[0])) data.spec.charge = z[0];
  }
  return data;
}

// the operation `samples` (schema samples/1, the canonical entries and their SHA-256, both from the Rust of mzlab-core): the roles and times of this moment
async function samplesOp() {
  if (!window.SAMPLES || !window.SAMPLES_DOC) return null;
  try {
    await loadScript("samples-io.js");
    const c = await SAMPLES_DOC.canonical(/** @type {any} */ (window).SAMPLE_IO.doc(SAMPLES.files())), d = JSON.parse(c.json);
    return { op: "samples", t: new Date().toISOString(), actor: "auto", source: "data", schema: d.schema, ...(d.columns ? { columns: d.columns } : {}), samples: d.samples, sha256: c.sha256 };
  } catch (_) { return null; }
}
async function exportWorkflow() {
  if (typeof E === "undefined" || !E.files || !E.files.filter(f => !f.gone).length) {
    info(I18N.t("err.workflow.noFiles"));
    return;
  }
  const wf = buildWorkflow();
  const co = await samplesOp();
  if (co) wf.operations = wf.operations.filter((/** @type {any} */ o) => !(o && o.op === "samples" && o.source === "data")).concat([co]);
  const text = JSON.stringify(wf, null, 2);
  const first = E.files.find(f => !f.gone);
  const base = first ? (first.label || first.file).replace(/[^\w.-]+/g, "_") : "session";
  const filename = `${base}_${new Date().toISOString().slice(0, 10)}.mzflow`;
  dl(filename, text, "application/json");
  logOp("export_workflow", { filename });
}

// ---------------------------------------------------------------- .mzflow open & apply
// roles, subtypes, times and their confirmation: from the last operation `samples` (samples/1); a file without one keeps the roles of its own entries below
async function restoreSamples(/** @type {any} */ wf, /** @type {any[]} */ needed, /** @type {any} */ p) {
  if (!window.SAMPLES || !window.SAMPLES_DOC) return;
  try {
    const ops = (Array.isArray(wf.operations) ? wf.operations : []).filter((/** @type {any} */ o) => o && o.op === "samples" && o.schema === "samples/1" && Array.isArray(o.samples));
    if (ops.length) {
      const saved = ops[ops.length - 1];
      SAMPLES.importDoc({ samples: saved.samples });
      // the columns of the loading table and what they hold
      await loadScript("samples-io.js");
      const io = /** @type {any} */ (window).SAMPLE_IO, open = SAMPLES.files();
      io.apply(io.changes(await io.current(open), saved, open));
    }
  } catch (_) { /* the roles of the old shape below still apply */ }
  SAMPLES.importState(needed.map(nf => ({ name: nf.name, role: nf.role || (p.qaqc && p.qaqc.roles && p.qaqc.roles[nf.name]), concentration: nf.concentration, conc_unit: nf.conc_unit, replicate: nf.replicate })).filter(x => x.role || x.replicate || x.concentration != null));
}

async function applyWorkflow(wf, wfFileName = "") {
  if (!wf || wf.format !== FORMAT) {
    info(I18N.t("workflow.err.invalidFormat"));
    return false;
  }

  const neededFiles = (Array.isArray(wf.files) ? wf.files : []).filter(nf => nf && typeof nf.name === "string").slice(0, 2000);
  const openFiles = (typeof E !== "undefined" && E.files ? E.files : []).filter(f => !f.gone);
  const openByName = new Map();
  openFiles.forEach(f => {
    openByName.set(f.file, f);
    if (f.label) openByName.set(f.label, f);
  });

  // Check for missing files
  const missing = neededFiles.filter(nf => !openByName.has(nf.name));
  if (missing.length && !openFiles.length) {
    // Prompt user to load files first
    info(I18N.t("workflow.needFiles") + "<br>" + missing.map(m => "• " + EH(m.name)).join("<br>"));
  }

  // Check SHA-256 for open matching files. Up to 1.2 a maker's file had the hash of its conversion, or of a folder in the order of the disk: it cannot be compared (SAVEDNAMES, file-index.js)
  const oldIds = /^(0|1\.[0-2])\./.test(String(wf.program?.version || "")), maker = f => oldIds && !!window.MZLAB_LR?.sourceOf?.(f.file);
  for (const nf of neededFiles) {
    const of = openByName.get(nf.name);
    if (of && of.sha256 && nf.sha256 && !maker(of)) {
      const act = of.sha256.trim().toLowerCase();
      const exp = nf.sha256.trim().toLowerCase();
      if (act !== exp) {
        const warnHtml = I18N.t("workflow.warn.shaMismatch", {
          file: EH(of.file),
          expected: exp.slice(0, 10),
          actual: act.slice(0, 10),
        });
        if (typeof yesno === "function") {
          const proceed = await yesno(warnHtml);
          if (!proceed) return false;
        }
      }
    }
  }

  // Apply parameters
  const p = wf.parameters || {};
  if (p.peaks && typeof PK !== "undefined") {
    FILESICURI.assignKnown(PK, p.peaks);
    if (typeof pkSave === "function") pkSave();
  }
  if (p.library_thresholds && window.LIVELLI) LIVELLI.importState(p.library_thresholds);
  if (typeof UIP !== "undefined") {
    const ppm = FILESICURI.num(p.ppm, 0, 1e4), dec = FILESICURI.num(p.dec, 0, 10);
    if (ppm != null) UIP.hrPpm = ppm; if (dec != null) UIP.hrDec = dec;
    if (["auto", "light", "dark"].includes(p.theme)) UIP.theme = p.theme;
    if (typeof PALS !== "undefined" && typeof p.palette === "string" && Object.hasOwn(PALS, p.palette)) { UIP.pal = p.palette; UIP.palAuto = false; }
    if (typeof uipSave === "function") uipSave();
    if (typeof uipApply === "function") uipApply();
  }
  if (p.excluded_contaminants && window.LISTE && typeof LISTE.exclImport === "function") {
    LISTE.exclImport(p.excluded_contaminants);
  }
  if (p.qaqc && window.QAQC) QAQC.importState(p.qaqc);
  await restoreSamples(wf, neededFiles, p);
  if (window.RAPPORTO && Array.isArray(wf.candidates)) RAPPORTO.setCandidates(wf.candidates);
  if (Array.isArray(wf.operations) && typeof NB !== "undefined") {
    const { keep, unknown } = splitOps(wf.operations.slice(0, 500));
    NB.ops = keep;
    if (unknown.length) {
      const msg = I18N.t("workflow.warn.unknownOps", { ops: EH(unknown.map(String).join(", ")) });
      if (typeof info === "function") info(msg);
    }
  }

  logOp("workflow_applied", { workflow: wfFileName });
  if (typeof nearMsg === "function") nearMsg(I18N.t("workflow.loaded.success"));
  else if (typeof info === "function") info(I18N.t("workflow.loaded.success"));
  return true;
}

// ---------------------------------------------------------------- spectrum files: written by the engine
/** The `spectrum-export/1` document of one spectrum or a list ({mz, it} or {peaks}, prec, rt, sid, file, polarity, ...): the `specexport` op of the app, the library .wasm on the site.
 * The page keeps no format: MGF, MSP, MassBank and SIRIUS text is the engine's, the same as `mzlab-cli spectrum export`. Throws the engine's error; the notices stay in `errors` and `warnings`. */
async function engineExport(format, params, spectra) {
  const p = JSON.stringify(params), s = JSON.stringify(Array.isArray(spectra) ? { spectra } : spectra);
  return engineCall("export", "specexport", { format, params: p, spectra: s });
}
/** `spectrum-export-options/1` for the analyzers of a file: the formats, the adducts a file can name and the MassBank instrument type they suggest (the dialog offers them). */
const engineExportOptions = analyzers => engineCall("exportOptions", "specexportoptions", { analyzers: JSON.stringify(analyzers || []) });
async function engineCall(cmd, op, msg) {
  if (!window.MZLAB_DESKTOP) return JSON.parse((await window.LIB.call(cmd, msg)).text);
  const r = await fetch((/Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/") + "rpc", { method: "POST", body: JSON.stringify({ op, ...msg }) }), x = await r.text();
  if (r.status !== 200) { let j = null; try { j = JSON.parse(x); } catch (_) { /* plain text */ } throw j ? I18N.err(j) : new Error(x); }
  return JSON.parse(x);
}
// the pieces of the file of many spectra (a long list is never one string): the engine writes each chunk, which ends with a newline; the next one starts with the empty line between blocks
async function* piecesOf(format, params, spectra) {
  const CHUNK = 500;
  for (let i = 0; i < spectra.length; i += CHUNK) {
    const d = await engineExport(format, params, spectra.slice(i, i + CHUNK));
    if (!i) for (const w of d.warnings) say(I18N.t(w.key, w.params));
    yield (i ? "\n" : "") + d.text;
  }
}
function say(m) { if (typeof nearMsg === "function") nearMsg(m); else if (typeof info === "function") info(m); }

const windowSpecData = (p, i = 0) => scanRecord(p, p?._a?.data?.[i], extractSpecData(p, i));

/** Whether the file is electron ionisation (`EI_FILES.ask`, amdis-azione.js): its MSP assumes no protonated molecule. */
async function isEi(f) {
  try { return !!(f && f.k != null && await /** @type {any} */ (window).EI_FILES?.ask(f.k)); } catch (_) { return false; }
}
/** Writes the spectra drawn in the panel (one for each precursor of a low-resolution file, one for each file of an overlay) as one file: a block each, those without peaks left out. */
async function exportSpectra(p, format) {
  const all = (await Promise.all(((p && p._a && p._a.data) || []).map(async (item, i) => {
    const x = await windowSpecData(p, i);
    if (x && await isEi(item.f || E.files[p.k])) x.spec.ei = true;
    return x;
  }))).filter(Boolean), drawn = all.filter(x => x.spec.peaks.length), out = drawn.length ? drawn : all.slice(0, 1);
  if (!out.length) return;
  const texts = [];
  for (const lr of [true, false]) {          // low and high resolution are written with different fields
    const part = out.filter(x => x.isLr === lr); if (!part.length) continue;
    const d = await engineExport(format, { lr }, part.map(x => x.spec));
    for (const w of d.warnings) say(I18N.t(w.key, w.params));
    texts.push(d.text);
  }
  const safeName = (out[0].fn || "spettro").replace(/[^\w.-]+/g, "_");
  dl(`${safeName}_${out.length > 1 ? `${out.length}_spectra` : `scan_${out[0].sid}`}.${format}`, texts.join("\n"), "text/plain");
  logOp(`export_${format}_spectrum`, { file: out[0].fn, sid: out[0].sid, n: out.length });
}
const exportSpectrumMgf = p => exportSpectra(p, "mgf");
const exportSpectrumMsp = p => exportSpectra(p, "msp");

function exportQueriesMgf(queries, f) {
  if (!queries || !queries.length) return;
  const isHr = f && typeof HR !== "undefined" ? HR.isHr(f, 2) : true;
  const isLr = !isHr;
  const fn = f ? (f.label || f.file || "file") : "file";
  const spectra = queries.map(q => ({
    sid: q.no ?? q.key + 1,
    rt: q.rt,
    prec: q.prec,
    charge: q.z || 1,
    polarity: q.pol || (f && f.polarity === "negative" ? -1 : 1),
    file: fn,
    peaks: q.peaks || [],
  }));
  const text = piecesOf("mgf", { lr: isLr }, spectra);
  const safeName = fn.replace(/[^\w.-]+/g, "_");
  dl(`${safeName}_all_ms2.mgf`, text, "text/plain");
  logOp("export_all_ms2_mgf", { file: fn, n: spectra.length });
}

async function exportQueriesMsp(queries, f) {
  if (!queries || !queries.length) return;
  const isHr = f && typeof HR !== "undefined" ? HR.isHr(f, 2) : true;
  const isLr = !isHr;
  const fn = f ? (f.label || f.file || "file") : "file";
  const ei = await isEi(f);
  const spectra = queries.map(q => ({
    sid: q.no ?? q.key + 1,
    rt: q.rt,
    prec: q.prec,
    charge: q.z || 1,
    polarity: q.pol || (f && f.polarity === "negative" ? -1 : 1),
    file: fn,
    peaks: q.peaks || [],
    ei,
  }));
  const text = piecesOf("msp", { lr: isLr }, spectra);
  const safeName = fn.replace(/[^\w.-]+/g, "_");
  dl(`${safeName}_all_ms2.msp`, text, "text/plain");
  logOp("export_all_ms2_msp", { file: fn, n: spectra.length });
}
export { exportWorkflow, applyWorkflow, engineExport, engineExportOptions, engineCall, exportSpectrumMgf, exportSpectrumMsp, exportQueriesMgf, exportQueriesMsp, windowSpecData, windowScans, sharedPrecursor };
