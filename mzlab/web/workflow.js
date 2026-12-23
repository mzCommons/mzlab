// @ts-strict
"use strict";
// Reproducibility (.mzflow) and MGF / MSP spectral export.
//
// .mzflow (JSON, format "mzflow/1"):
//   - SHA-256 of each loaded file
//   - program version and commit
//   - interface language
//   - all parameters: ppm, decimals, peak detection, corrections, filters, library thresholds, contaminant exclusions
//   - operations sequence with UTC timestamp
// MGF and MSP exports:
//   - from spectrum context menu (MS2)
//   - from «Identifica all le MS2» (HR)
// In LR, only spectra with precursor, charge, RT, file name (no candidate annotations or names: principle 1).
/** The precursor window (Da) of a request: unit resolution, or a high-resolution file; a value written with one decimal stands for every precursor that rounds to it (`hrroutes::precursor_tol`). */
const precTol = (lr, q) => (lr ? 0.6 : q != null && Math.abs(q * 10 - Math.round(q * 10)) < 1e-6 ? 0.0501 : 0.02);
/** The scans a drawn spectrum was made of: the scan list `t` of its level and filter, and the rows `on` of it. */
async function windowScans(p, item, isLr) {
  const d = item.d, lv = p.level || 1, ask = item.prec ?? p.prec, want = ask == null || ask === "" ? null : +ask, tol = precTol(isLr, want), lo = Math.min(p.r0, p.r1), hi = Math.max(p.r0, p.r1);
  const t = await J(`api/scanlist?k=${item.f?.k ?? p.k}&level=${lv}${p.filt ? "&filt=" + encodeURIComponent(p.filt) : ""}`);
  const on = d.sid != null ? [t.sid.indexOf(d.sid)].filter(j => j >= 0) : t.rt.flatMap((r, j) => (r >= lo - 5e-5 && r <= hi + 5e-5 && (want == null || lv < 2 || Math.abs(t.prec[j] - want) <= tol) ? [j] : []));
  return !on.length || d.sid == null && on.length !== d.scans ? null : { t, on, lv };          // null: another file of the overlay gave its nearest scan
}
/** The record of a drawn spectrum with what the scan table says of it: the scan number (`first-last` for the mean of a window), its time and the precursor its scans share, as `spectrum export --rt A,B` does. */
async function scanRecord(p, item, data) {
  const d = item && item.d;
  if (!data || d.scan || (d.prec ?? d.ion) != null || d.sid == null && (!(d.scans > 0) || p.r0 == null)) return data;
  const w = await windowScans(p, item, data.isLr);
  if (!w) return data;
  const { t, on, lv } = w;
  const a = on[0], b = on[on.length - 1], q = lv > 1 ? t.prec[a] : null;
  data.sid = data.spec.sid = a === b ? t.no[a] : `${t.no[a]}-${t.no[b]}`; data.spec.rt = t.rt[a] == null ? null : (t.rt[a] + t.rt[b]) / 2;
  if (q != null && on.every(j => Math.abs(t.prec[j] - q) <= precTol(data.isLr))) data.spec.prec = q;          // the mass the scans state, not the rounded one of the menu
  if (lv > 1 && !data.isLr) {          // the charge they share, as the CLI writes it
    const D = await J(`api/dda?k=${item.f?.k ?? p.k}`).catch(() => null), z = D && D.sid ? on.map(j => D.z[D.sid.indexOf(t.sid[j])]) : [];
    if (z.length && z[0] && z.every(c => c === z[0])) data.spec.charge = z[0];
  }
  return data;
}

const WORKFLOW = (() => {
  const FORMAT = "mzflow/1";
  const KNOWN_OPS = ["feature_pipeline", "samples", "export_all_ms2_mgf", "export_all_ms2_msp", "export_massbank_record", "export_sirius_ms", "export_mgf_spectrum", "export_msp_spectrum", "export_report", "export_workflow", "qaqc_measure", "qaqc_ratio", "stat_profile", "stat_blank", "stat_reference", "stat_pca", "attributio", "workflow_applied", "flow_edit", "flow_undo"];
  // the operation «feature_pipeline» (schema docs/schemi/feature_pipeline-3.json, written by TP_Mine/js/35_pipeline_recipe.js): the problems of a record, [] when it can be re-applied
  const FEATURE_KEYS = ["schema", "crate_version", "recipe", "params", "inputs", "table_sha256", "rules", "levels", "suspects", "hypotheses", "runs"];
  function checkFeatureOp(o) {
    const bad = [];
    if (!o || o.op !== "feature_pipeline") return ["op"];
    // a record of an old version (Italian keys, the Italian name of the levels profile) is refused as it is, never read as a new one: the only problem it reports is its schema
    if (o.schema === "feature_pipeline/1" || o.schema === "feature_pipeline/2") return ["schema"];
    for (const k of FEATURE_KEYS) if (!(k in o)) bad.push(k);
    if (o.schema !== "feature_pipeline/3") bad.push("schema");
    try { if (typeof o.recipe !== "string" || typeof JSON.parse(o.recipe) !== "object") bad.push("recipe"); } catch (_) { bad.push("recipe"); }
    if (!Array.isArray(o.inputs) || o.inputs.some(i => !i || !i.name || !i.sha256)) bad.push("inputs");
    if (!/^[0-9a-f]{64}$/.test(String(o.table_sha256 || ""))) bad.push("table_sha256");
    return bad.filter((k, i) => bad.indexOf(k) === i);
  }

  // operations a reader of mzflow/1 does not know are ignored (forward compatibility); returns the kept ones and the unknown names
  function splitOps(ops) {
    const keep = [], unknown = [];
    for (const o of Array.isArray(ops) ? ops : []) {
      if (o && KNOWN_OPS.includes(o.op)) keep.push(o);
      else { const n = o && o.op; if (!unknown.includes(n)) unknown.push(n); }
    }
    return { keep, unknown };
  }

  // Operation log (saved in notebook NB.ops with UTC timestamp). Each entry carries its actor (oplog/2, docs/agenti/actor.md): "user" (a click),
  // "auto" (the program chose by itself), "agent" (the assistant); the entry is built by the Rust (`api/oplog`, mzlab_core::actor), the same bytes in the
  // site and the app. Entries of older notebooks have no actor (oplog/1) and are kept as they are.
  /** @param {string} op @param {Record<string, any>} details @param {string} actor @returns {Promise<any>} the entry as the Rust wrote it */
  function logOp(op, details = {}, actor = "user") {
    const t = new Date().toISOString();
    // the line is in the log at once (the order of the calls, readers that look right after the action); the Rust entry replaces it in place
    const line = { ...details, op, t, actor };
    push(line);
    return fetch("api/oplog", { method: "POST", body: JSON.stringify({ op, t, actor, details }) }).then(r => r.text()).then(x => {
      const e = JSON.parse(x), ops = typeof NB !== "undefined" && NB.ops, i = ops ? ops.indexOf(line) : -1;
      if (!e || e.op !== op) throw new Error("oplog");
      if (i >= 0) { ops[i] = e; if (typeof nbSave === "function") nbSave(); }
      return e;
    // the operation log is a convenience: an engine that cannot answer leaves the line as it was pushed, with the same keys
    }).catch(() => line);
  }
  function push(/** @type {any} */ e) {
    try {
      if (typeof NB === "undefined") return;
      NB.ops = NB.ops || [];
      NB.ops.push(e);
      if (NB.ops.length > 500) NB.ops.shift();
      if (typeof nbSave === "function") nbSave();
    } catch (_) { /* the operation log is a convenience: a notebook that cannot be saved must not break the action being logged */ }
  }

  // ---------------------------------------------------------------- .mzflow creation & export
  function buildWorkflow() {
    const size = new Map((typeof ST !== "undefined" && ST.files || []).map(x => [x.name, x.size]));       // the rows of E.files have no size
    const files = (typeof E !== "undefined" && E.files ? E.files : [])
      .filter(f => !f.gone)
      .map(f => ({
        name: f.file || "",
        sha256: f.sha256 || "",
        size: size.get(f.file) || 0,
        type: f.type || "sample",
        role: window.SAMPLES_DOC ? SAMPLES_DOC.kindOf(f) : undefined,           // role of samples/1 (the base type above is kept for the old readers)
        label: f.label || "",
        time: f.time ?? null,
        concentration: f.conc ?? null,
        conc_unit: f.cunit ?? null,
        replicate: f.rep || null,
      }));

    const soglieLib = window.LIVELLI ? LIVELLI.exportState() : null;       // profile and thresholds of the confidence levels (livelli.js)

    const parameters = {
      ppm: typeof UIP !== "undefined" && UIP.hrPpm != null ? UIP.hrPpm : 5,
      dec: typeof UIP !== "undefined" && UIP.hrDec != null ? UIP.hrDec : 4,
      theme: typeof UIP !== "undefined" && UIP.theme ? UIP.theme : "auto",
      palette: typeof UIP !== "undefined" && UIP.pal ? UIP.pal : "time",
      peaks: typeof PK !== "undefined" ? { ...PK } : {},
      library_thresholds: soglieLib,
      excluded_contaminants: window.LISTE ? LISTE.exclExport() : null,
      qaqc: window.QAQC ? QAQC.exportState() : null,
    };

    const panels = (typeof E !== "undefined" && E.panels ? E.panels : []).map(p => ({
      type: p.type,
      tab: p.tab,
      title: p.title,
      kind: p.kind,
      smooth: p.smooth,
      level: p.level,
      prec: p.prec,
      filt: p.filt,
      background: p.fondo && p.fondo.mode !== "none" ? p.fondo : undefined,
    }));

    const ops = (typeof NB !== "undefined" && NB.ops && NB.ops.length)
      ? NB.ops.slice()
      : [{ op: "session_snapshot", t: new Date().toISOString(), actor: "auto" }];

    return {
      format: FORMAT,
      program: {
        name: window.APP_NAME || "",
        version: window.MZLAB_VERSION || "0.1.0",
        commit: window.MZLAB_COMMIT || "dev",
      },
      created: new Date().toISOString(),
      language: (typeof I18N !== "undefined" && I18N.lang) || "en",
      files: files,
      parameters: parameters,
      panels: panels,
      operations: ops,
      candidates: window.RAPPORTO ? RAPPORTO.candidates() : [],
    };
  }

  // the operation `samples` (schema samples/1, the canonical entries and their SHA-256, both from the Rust of mzlab-core): the roles and times of this moment
  async function samplesOp() {
    if (!window.SAMPLES || !window.SAMPLES_DOC) return null;
    try { const c = await SAMPLES_DOC.canonical(SAMPLES.docNow()), d = JSON.parse(c.json); return { op: "samples", t: new Date().toISOString(), actor: "auto", source: "data", schema: d.schema, samples: d.samples, sha256: c.sha256 }; } catch (_) { return null; }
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
      if (ops.length) SAMPLES.importDoc({ samples: ops[ops.length - 1].samples });
    } catch (_) { /* the roles of the old shape below still apply */ }
    SAMPLES.importState(needed.map(nf => ({ name: nf.name, role: nf.role || (p.qaqc && p.qaqc.roles && p.qaqc.roles[nf.name]), concentration: nf.concentration, conc_unit: nf.conc_unit, replicate: nf.replicate })).filter(x => x.role || x.replicate || x.concentration != null));
  }

  function openWorkflow() {
    let inp = /** @type {HTMLInputElement | null} */ (document.getElementById("wf-open-input"));
    if (!inp) {
      inp = document.createElement("input");
      inp.type = "file";
      inp.id = "wf-open-input";
      inp.accept = ".mzflow,.json";
      inp.style.display = "none";
      document.body.appendChild(inp);
    }
    inp.value = "";
    inp.onchange = async () => {
      const file = inp.files && inp.files[0];
      if (!file) return;
      try {
        const wf = await FILESICURI.readJson(file);
        await applyWorkflow(wf, file.name);
      } catch (err_) { const err = /** @type {Lanciato} */ (err_);
        // a size or depth limit names itself (the file was not read, so it is not «invalid»); any other error is an unreadable format
        if (err && err.key && /^workflow\.err\.too/.test(err.key)) info(EH(I18N.t(err.key, err.params)));
        else info(EH(I18N.t("workflow.err.invalidFormat")) + " " + EH(err && err.message || ""));
      }
    };
    inp.click();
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

    // Check SHA-256 for open matching files
    for (const nf of neededFiles) {
      const of = openByName.get(nf.name);
      if (of && of.sha256 && nf.sha256) {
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

  // ---------------------------------------------------------------- Spectrum panel export (MS2)
  /** the spectrum `n` of those drawn in the panel */
  function extractSpecData(p, n = 0) {
    if (!p || !p._a || !p._a.data || !p._a.data[n]) return null;
    const item = p._a.data[n];
    const d = item.d;
    if (!d || !d.mz) return null;
    const f = item.f || (typeof E !== "undefined" && E.files ? E.files[p.k] : null);
    const fn = f ? (f.label || f.file || "") : "";
    const isHr = f && typeof HR !== "undefined" ? HR.isHr(f, 2) : false;
    const isLr = !isHr;

    const peaks = [], y = d.y0 || d.y;      // y0: the intensities of the file, when the axis of the panel is in % of the base peak
    for (let i = 0; i < d.mz.length; i++) {
      if (y[i] > 0) peaks.push([d.mz[i], y[i]]);
    }
    const row = d.sid != null ? d.sid : (p.sid != null ? p.sid : (p.si != null ? p.si : 0));      // the row of the scan table, from 0
    const sc = d.scan || {};          // a DDA panel keeps the scan record (precursor, RT, activation) in d.scan
    const rt = d.rt != null ? d.rt : sc.rt != null ? sc.rt : (p.r0 != null ? (p.r0 + (p.r1 ?? p.r0)) / 2 : 0.0);
    // `ion`: the isolated ion, when the selected ion of the file is a wrong guess (as `mzlab-cli spectrum export`); a low-resolution file: the precursor the panel asked for
    const asked = [item.prec, p.prec].find(x => x != null && x !== ""), prec = d.ion ?? sc.ion ?? d.prec ?? sc.prec ?? (asked == null ? null : +asked);
    const pol = f && f.polarity === "negative" ? -1 : 1;
    const D = typeof DDA !== "undefined" ? DDA.ready(f && f.k != null ? f.k : p.k) : null, charge = (D && D.z && D.z[D.idx.get(row)]) || 1;      // the charge the file states for the precursor
    const sid = d.scans > 1 ? `AVG${d.scans}` : sc.no ?? d.no ?? (D && D.no && D.no[D.idx.get(row)]) ?? row + 1;      // the scan number of the file, as `mzlab-cli spectrum export` writes it; the mean of N scans is AVGN, never a scan

    return {
      spec: { sid, rt, prec, charge, polarity: pol, file: fn, peaks },
      isLr,
      fn,
      sid,
    };
  }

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

  return {
    FORMAT,
    logOp,
    buildWorkflow,
    export: exportWorkflow,
    open: openWorkflow,
    applyWorkflow,
    splitOps,
    checkFeatureOp,
    engineExport,
    engineExportOptions,
    exportSpectrumMgf,
    exportSpectrumMsp,
    exportQueriesMgf,
    exportQueriesMsp,
    extractSpecData,
    windowSpecData,
  };
})();
window.WORKFLOW = Object.assign(WORKFLOW, { windowScans });
// the actions of the spectrum menu (registry actions/1): an MS2 spectrum as MGF or MSP
if (typeof AZIONI !== "undefined") {
  /** @param {any} c */
  const ms2 = c => c.p.level === 2;
  AZIONI.register({ id: "spec.exportMgf", group: "lib", order: 2, views: ["spec"], menu: false, download: true, visible: ms2, name: () => I18N.t("ctx.spec.exportMgf"), run: /** @param {any} c */ c => WORKFLOW.exportSpectrumMgf(c.p) });
  AZIONI.register({ id: "spec.exportMsp", group: "lib", order: 2, views: ["spec"], menu: false, download: true, visible: ms2, name: () => I18N.t("ctx.spec.exportMsp"), run: /** @param {any} c */ c => WORKFLOW.exportSpectrumMsp(c.p) });
}
