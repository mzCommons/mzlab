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
// The two exports, the files of the engine and the opening of a .mzflow are in workflow-files.js, read on first use.
// In LR, only spectra with precursor, charge, RT, file name (no candidate annotations or names: principle 1).
const WORKFLOW = (() => {
  const FORMAT = "mzflow/1";
  const KNOWN_OPS = ["feature_pipeline", "samples", "export_all_ms2_mgf", "export_all_ms2_msp", "export_massbank_record", "export_sirius_ms", "send_sirius", "export_mgf_spectrum", "export_msp_spectrum", "export_report", "export_workflow", "qaqc_measure", "qaqc_ratio", "stat_profile", "stat_blank", "stat_reference", "stat_pca", "attributio", "workflow_applied", "flow_edit", "flow_undo", "session_snapshot"];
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
        await WORKFLOW.applyWorkflow(wf, file.name);
      } catch (err_) { const err = /** @type {Lanciato} */ (err_);
        // a size or depth limit names itself (the file was not read, so it is not «invalid»); any other error is an unreadable format
        if (err && err.key && /^workflow\.err\.too/.test(err.key)) info(EH(I18N.t(err.key, err.params)));
        else info(EH(I18N.t("workflow.err.invalidFormat")) + " " + EH(err && err.message || ""));
      }
    };
    inp.click();
  }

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
    const asked = [item.prec, p.prec].find(x => x != null && x !== ""), prec = d.ion ?? sc.ion ?? d.prec ?? sc.prec ?? item.ion ?? (asked == null ? null : +asked);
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

  // the calls answered by workflow-files.js: each reads it once and hands its arguments over
  /** @param {string} name */
  const later = name => (/** @type {any[]} */ ...a) => {
    const job = import("./workflow-files.js");
    if (/^(export|apply)/.test(name)) window.sayLoading?.(job);          // asked with a click: «Loading…» when the download is slow
    return job.then(m => /** @type {any} */ (m)[name](...a));
  };
  return {
    FORMAT,
    logOp,
    buildWorkflow,
    export: later("exportWorkflow"),
    open: openWorkflow,
    applyWorkflow: later("applyWorkflow"),
    splitOps,
    checkFeatureOp,
    engineExport: later("engineExport"),
    engineExportOptions: later("engineExportOptions"),
    engineCall: later("engineCall"),
    exportSpectrumMgf: later("exportSpectrumMgf"),
    exportSpectrumMsp: later("exportSpectrumMsp"),
    exportQueriesMgf: later("exportQueriesMgf"),
    exportQueriesMsp: later("exportQueriesMsp"),
    extractSpecData,
    windowSpecData: later("windowSpecData"),
    windowScans: later("windowScans"),
  };
})();
window.WORKFLOW = WORKFLOW;
// the actions of the spectrum menu (registry actions/1): an MS2 spectrum as MGF or MSP
if (typeof AZIONI !== "undefined") {
  /** @param {any} c */
  const ms2 = c => c.p.level === 2;
  AZIONI.register({ id: "spec.exportMgf", group: "lib", order: 2, views: ["spec"], menu: false, download: true, visible: ms2, name: () => I18N.t("ctx.spec.exportMgf"), run: /** @param {any} c */ c => WORKFLOW.exportSpectrumMgf(c.p) });
  AZIONI.register({ id: "spec.exportMsp", group: "lib", order: 2, views: ["spec"], menu: false, download: true, visible: ms2, name: () => I18N.t("ctx.spec.exportMsp"), run: /** @param {any} c */ c => WORKFLOW.exportSpectrumMsp(c.p) });
}
