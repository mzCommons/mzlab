// @ts-check
// @ts-strict
"use strict";
// The `samples/1` document of the open files (roles, subtypes, times and their confirmation): this file packs E.files into the entries of the notebook
// (NB.session) and of the .mzflow, and reads them back; the Rust of mzlab-core (`api/samples/<op>`) canonicalises and hashes.
// The only writer of the fields is SAMPLES.apply (samples.js); an entry of E.files keeps `role` (samples/1 `kind`), `tconf`
// (the time is confirmed: undefined = yes, it was written by the user) and `cx` (the fields the table does not edit: istd, note, compound, series, matrix, written replicate and original time).
const SAMPLES_DOC = /** @type {any} */ ((() => {
  const BASE = /** @type {Record<string, string>} */ ({ sample: "sample", blank: "blank", dark: "sample", infusion: "sample", std: "standard", calibration: "standard", qc: "sample" });
  // QA/QC vocabulary -> samples/1
  const QROLE = /** @type {Record<string, string>} */ ({ sample: "sample", blank: "blank", qc: "qc", standard: "std", dark: "dark" });
  // the roles the Data view writes; `t0` (a sample at 0 minutes) is also a role of samples/1 (the engine proposes it, a Flow table can say it), read as a sample at 0; the Data view keeps `blank_kind` and does not edit it
  const KINDS = ["sample", "blank", "dark", "infusion", "std", "calibration", "qc"];
  const known = (/** @type {string} */ k) => k === "t0" || KINDS.includes(k);
  const TIMED = new Set(["sample", "dark"]);
  const raw = (/** @type {string} */ op, /** @type {any} */ body) => fetch("api/samples/" + op, { method: "POST", body: JSON.stringify(body) }).then(r => r.text());
  const post = (/** @type {string} */ op, /** @type {any} */ body) => raw(op, body).then(t => JSON.parse(t));

  // Carry only identity fields supplied by samples/1. Never infer an ID from the file or its position.
  function identity(/** @type {any} */ e) {
    const /** @type {Record<string, unknown>} */ ids = {};
    for (const key of ["sample_id", "experiment_id", "condition_id", "reactor_id", "phase_id", "injection_id", "channel_id", "sub_sample", "polarity", "group", "missing", "provenance"]) {
      if (e[key] != null) ids[key] = e[key];
    }
    if (e.reinjection) ids.reinjection = true;
    return ids;
  }
  /** what the statistics need to tell a re-injection from a replicate, one entry per file; nothing when no file is a re-injection */
  const injections = (/** @type {any[]} */ files) => files.some(f => f.cx?.reinjection)
    ? files.map(f => ({ reinjection: !!f.cx?.reinjection, sample: f.cx?.sample_id || "", series: f.cx?.series || "" })) : undefined;
  /** the samples/1 role of a file: the one set, else the one the name suggests (QC, dark), else the base type */
  function kindOf(/** @type {any} */ f) {
    if (f.role) return f.role === "calibration" ? "std" : f.role === "t0" ? "sample" : f.role;
    const q = window.QAQC ? QAQC.guessRole(f) : f.type === "blank" ? "blank" : f.type === "standard" ? "standard" : "sample";
    return QROLE[q] || "sample";
  }
  /** the entry of a file; `rep` (the replicate as typed), `nrep` (the one written in the name) and `oldId` (SAVEDNAMES.markOld) are outside the schema, the Rust ignores them */
  function entry(/** @type {any} */ f, /** @type {number} */ i) {
    const k = kindOf(f), x = f.cx || {};
    const t = TIMED.has(k) && f.time != null ? (k === "dark" ? darkTime(+f.time) : +f.time) : null;
    // Keep a saved measurement only while it still describes the exact minutes used by the engine.
    const original = t != null && x.sourceTime != null && x.sourceTime * TIME_UNITS[/** @type {keyof typeof TIME_UNITS} */ (x.sourceUnit)] === t;
    return { ...identity(x), compound: x.compound || "", concentration: f.conc ?? null, file: f.file, istd: !!x.istd, note: x.note || "", injection_order: i + 1, matrix: x.matrix || "", replicate: 1, series: x.series || "", sha256: f.sha256 || "",
      time: original ? x.sourceTime : t, time_confirmed: t != null && f.tconf !== false, time_min: t, kind: k, blank_kind: k === "blank" ? x.blank_kind || null : null,
      concentration_unit: f.conc != null ? f.cunit || "mg/L" : null, time_unit: original ? x.sourceUnit : "min", rep: f.rep || undefined, nrep: x.nrep, oldId: f.oldId, ...x.phaseInfo };
  }
  /** the replicates numbered as the Rust does (`number_replicates_keeping`): a number written in the name (`nrep`, read by `propose_explained`) stays, and the other files
   *  of its set (one experiment with the same series, role — a sample at 0 min is a t0 —, minutes, concentration and unit, polarity and matrix) take the lowest numbers
   *  no file of the set writes or has */
  function number(/** @type {any[]} */ es) {
    const sets = /** @type {Map<string, Set<number>>} */ (new Map());
    const keys = es.map(e => {
      const role = e.kind === "sample" && e.time_min === 0 ? "t0" : e.kind, key = JSON.stringify([e.series, e.experiment_id || "", e.polarity ?? null, e.matrix, role, e.time_min, e.concentration, e.concentration_unit]);
      if (!sets.has(key)) sets.set(key, new Set());
      if (e.nrep) sets.get(key)?.add(e.nrep);
      return key;
    });
    es.forEach((e, i) => {
      const used = /** @type {Set<number>} */ (sets.get(keys[i]));
      let n = 1;
      while (used.has(n)) n++;
      e.replicate = e.nrep || n;
      used.add(e.replicate);
    });
    return es;
  }
  /** the entries (NB.session) of the files */
  const session = (/** @type {any[]} */ files) => number(files.map(entry));
  /** the document sent to the Rust (the keys outside the schema are left out) */
  const doc = (/** @type {any[]} */ files) => ({ schema: "samples/1", samples: session(files).map(({ rep, nrep, oldId, ...e }) => e) });
  /** the fields of E.files an entry gives */
  function fields(/** @type {any} */ e) {
    // `t0` = a sample at 0 minutes; a blank subtype (wash, solvent) is kept only when a table stated the role: an older project drops it
    const k = e.kind === "calibration" ? "std" : e.kind === "t0" ? "sample" : e.kind;
    const tm = e.kind === "t0" ? 0 : TIMED.has(k) ? e.time_min ?? null : null;
    const c = concRead(e.concentration, e.concentration_unit);
    // A legacy dark time does not tell us which phase was measured.
    const phaseInfo = typeof e.phase === "string" && e.phase ? {
      phase: e.phase, phase_confirmed: e.phase_confirmed === true, phase_id: e.phase_id,
      reactor_id: e.reactor_id, injection_id: e.injection_id,
      adsorption_time: e.adsorption_time, adsorption_time_unit: e.adsorption_time_unit,
      irradiation_time: e.irradiation_time, irradiation_time_unit: e.irradiation_time_unit,
    } : undefined;
    const source = tm != null && typeof e.time === "number" && e.time_unit !== "min" && Object.hasOwn(TIME_UNITS, e.time_unit)
      ? { sourceTime: k === "dark" ? darkTime(e.time) : e.time, sourceUnit: e.time_unit, phaseInfo } : { phaseInfo };
    return { role: k, type: BASE[k] || "sample", time: k === "dark" ? darkTime(tm) : tm, tconf: tm == null || e.kind === "t0" || e.time_confirmed !== false,
      conc: c.conc, cunit: c.cunit, rep: e.rep || undefined, cx: { ...identity(e), blank_kind: e.provenance?.kind ? e.blank_kind || undefined : undefined, istd: e.istd, note: e.note, compound: e.compound, series: e.series, matrix: e.matrix, nrep: e.nrep, ...source } };
  }
  /** the canonical JSON and its SHA-256 (the Rust of mzlab-core) */
  async function canonical(/** @type {any} */ d) { return { json: await raw("canonical", d), sha256: (await raw("digest", d)).trim() }; }
  return { KINDS, known, BASE, QROLE, TIMED, post, kindOf, entry, number, session, doc, fields, canonical, injections };
})());
window.SAMPLES_DOC = SAMPLES_DOC;
