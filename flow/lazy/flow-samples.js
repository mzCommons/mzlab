// @ts-check
// Flow (administrator mode): the sample list of a plan (input type `samples`, a samples/1 document) kept in memory (S.samples[input name]) with its SHA-256 (the canonical form of the Rust of mzlab-core),
// which the plan records; the editor is the metadata grid (flow-meta-grid.js). Also the plan to run from the files open in Data.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  const TIMED = ["sample", "dark"];

  /** the files open in the Data tab, each once under its own name: Data lists a file with full scan and MS2 as parts ("name#MS1", "name#MS2"), while a table and a plan know the file.
   * "sample" is what Data gives by itself, so a part with another role speaks for the file; ranges and scans cover all the parts @returns {any[]} */
  F.openFiles = () => {
    const by = /** @type {Map<string, any[]>} */ (new Map());
    for (const f of typeof E !== "undefined" && Array.isArray(E.files) ? E.files : []) if (f && !f.gone && !f._pre && f.file) {
      const name = F.fileOf(f); by.set(name, [...(by.get(name) || []), f]);
    }
    return [...by].map(([file, parts]) => {
      const out = { ...(parts.find(p => p.role && p.role !== "sample") || parts[0]), file };
      if (parts.length < 2) return out;
      for (const [k, pick] of /** @type {[string, (...v: number[]) => number][]} */ ([["rt_min", Math.min], ["mz_min", Math.min], ["rt_max", Math.max], ["mz_max", Math.max]])) {
        const v = parts.map(p => p[k]).filter(x => x != null); if (v.length) out[k] = pick(...v);
      }
      for (const k of ["ms1", "ms2"]) out[k] = parts.reduce((n, p) => n + (p[k] || 0), 0);
      if (parts.some(p => p.polarity !== parts[0].polarity)) out.polarity = "mixed";
      return out;
    });
  };

  /** the document of the files open in the Data tab, or null when none is open. The order of the list is not the one of the injections: 0 = not known (`F.samplesSet` asks the files) */
  F.samplesFromData = () => {
    const files = F.openFiles(), doc = files.length && G.SAMPLES_DOC ? G.SAMPLES_DOC.doc(files) : null;
    for (const s of doc?.samples || []) s.injection_order = 0;
    return doc;
  };

  /** when the run of a file open in Data started (ISO 8601), null when nobody says it @param {string} name @returns {Promise<string | null>} */
  F.startOf = async name => {
    if (!G.COLS) await G.loadScript("columns-samples.js");
    return G.COLS.started(name);
  };

  /** what the files open in Data say of themselves: the polarity of all of them (±1, null for a mix or none) and the resolution of their MS1 scans ("hr", "lr", null for a mix or when unknown)
   * @returns {{polarity: number | null, resolution: string | null}} */
  F.fileNature = () => {
    const open = typeof E !== "undefined" && Array.isArray(E.files) ? E.files.filter((/** @type {any} */ f) => f && !f.gone && !f._pre && f.file && f.kind !== "infusion") : [];
    const one = (/** @type {any[]} */ a) => (a.length && a.every(x => x === a[0]) ? a[0] : null);
    const pols = open.map((/** @type {any} */ f) => (f.polarity === "negative" ? -1 : f.polarity === "positive" ? 1 : 0)).filter(Boolean);
    const res = open.map((/** @type {any} */ f) => (f.prof1 ? (f.prof1.hr ? "hr" : "lr") : null)).filter(Boolean);
    return { polarity: open.length && pols.length === open.length ? one(pols) : null, resolution: open.length && res.length === open.length ? one(res) : null };
  };

  /** the parameters of a step that the open files decide: `polarity` when they agree (and the step offers it), `nominal` for unit-resolution files @param {any} step @returns {Record<string, any>} */
  F.fromFiles = step => {
    const n = F.fileNature(), props = (step.params && step.params.properties) || {}, out = /** @type {Record<string, any>} */ ({});
    if (n.polarity != null && props.polarity && (props.polarity.enum || []).includes(n.polarity)) out.polarity = n.polarity;
    if (n.resolution === "lr" && props.nominal) out.nominal = true;
    return out;
  };

  /** a node made with files open starts with the preset that fits their resolution (written, so the form shows it and the user changes it) @param {any} inst @param {any} step */
  F.inheritPreset = (inst, step) => {
    const res = F.fileNature().resolution;
    if (!res || inst.preset != null) return;
    const fit = F.presetList(step).find((/** @type {any} */ p) => p.when && (p.when.resolution || []).includes(res));
    if (fit && fit.id !== step.default_preset) F.setPreset(inst, fit.id);
  };

  /** the instance of a plan to run: the preset of the files and the parameters they decide, written where the plan has not chosen and the descriptor default differs @param {any} inst @param {any} step */
  F.inheritNature = (inst, step) => {
    F.inheritPreset(inst, step);
    const plain = F.defaults(inst, step, true);
    for (const [name, v] of Object.entries(F.fromFiles(step))) if (!(inst.params && name in inst.params) && v !== plain[name]) { inst.params = inst.params || {}; inst.params[name] = v; }
  };

  const READS = ["index.mzidx", "spectra.centroid", "convert.mzml"];
  /** The readings of Waters functions the user set in Data (`2=ms2`, docs/agenti/functions.md), written in the index step of a plan that names none, so the plan records them and the app and the
   * command line read the files the same way @param {any} plan @returns {any} the same plan */
  F.withReadings = plan => {
    const open = typeof E !== "undefined" && Array.isArray(E.files) ? E.files.filter((/** @type {any} */ f) => f && !f.gone && !f._pre && f.functions) : [];
    const list = [...new Set(open.flatMap((/** @type {any} */ f) => String(f.functions).split(",").map(r => `${F.fileOf(f)}:${r}`)))].join(",");
    if (list) for (const s of plan.steps) if (String(s.step).split("@")[0] === "index.mzidx" && !(s.params && s.params.functions)) { (s.params ||= {}).functions = list; F.byUser(s, "functions"); }
    // the lock mass correction left out in Data (`lock_mass`): every step that reads the files of the makers says it, as `flow auto` writes it
    const all = typeof E !== "undefined" && Array.isArray(E.files) ? E.files.filter((/** @type {any} */ f) => f && !f.gone && !f._pre) : [], off = [...new Set(all.filter((/** @type {any} */ f) => f.lock_mass === "off").map(F.fileOf))];
    if (off.length) for (const s of plan.steps) if (READS.includes(String(s.step).split("@")[0]) && !(s.params && s.params.lock_mass)) { (s.params ||= {}).lock_mass = off.map(n => n + ":off").join(","); F.byUser(s, "lock_mass"); }
    return plan;
  };
  /** what a step says of the lock mass correction of one file: "off", "on", or "" when it says nothing @param {string} text `[FILE:]off|on`, comma separated (`mzlab_core::lock_mass`) @param {string} name */
  F.lockMassOf = (text, name) => {
    const all = [...String(text || "").matchAll(/(?:^|,)\s*(?:(.+?):)?\s*(off|on)\s*(?=,|$)/g)];
    return (all.find(m => m[1] === name) || all.find(m => !m[1]))?.[2] || "";
  };
  /** the readings a step gives for one file: the ones with its name first @param {string} text `[FILE:]N=lock|ms1|ms2`, comma separated @param {string} name */
  F.readingsOf = (text, name) => {
    const all = [...String(text || "").matchAll(/(?:^|,)\s*(?:(.+?):)?\s*(\d+)\s*=\s*(lock|ms1|ms2)\s*(?=,|$)/g)], out = /** @type {Map<string, string>} */ (new Map());
    for (const own of [true, false]) for (const [, file, n, r] of all) if ((own ? file === name : !file) && !out.has(n)) out.set(n, r);
    return [...out].map(([n, r]) => `${n}=${r}`).join(",");
  };

  /** the plan to run in the app and what the page tells about it: the files open in the Data tab become its scan inputs (the first placeholder input of a scan type is replaced by one input per file,
   * wired where it was; a plan that already names a Data file keeps it), `warns` lists the profile files met by a step whose chosen algorithm needs centroids. Never changes S.plan
   * @param {any} S @returns {{plan: any, names: string[], warns: string[]}} */
  F.runPlanFromData = S => {
    const plan = JSON.parse(JSON.stringify(S.plan)), warns = /** @type {string[]} */ ([]);
    for (const inst of plan.steps) { const step = F.stepOf(S.reg, inst); if (step) F.inheritNature(inst, step); }
    const open = typeof E !== "undefined" && Array.isArray(E.files) ? E.files.filter((/** @type {any} */ f) => f && !f.gone && !f._pre && f.file) : [];
    const left = F.leftOut(S), held = [...new Set(open.map(F.fileOf))].filter(n => !left.includes(n));
    const scan = plan.inputs.filter((/** @type {any} */ i) => i.type === "raw" || i.type === "mzml");
    const holders = scan.filter((/** @type {any} */ i) => held.includes(F.diskOf(i.name))), spare = scan.filter((/** @type {any} */ i) => !held.includes(F.diskOf(i.name)));
    /** @type {string[]} */ let names = holders.map((/** @type {any} */ i) => i.name);
    const add = held.filter(n => !names.some(m => F.diskOf(m) === n));
    if (held.length && (spare.length || (F.pageGroup(S) && holders.length && add.length))) {
      const first = spare[0] || holders[0], mine = spare.length ? [] : ["file:" + first.name];
      for (const n of add) plan.inputs.push({ name: n, sha256: "", type: first.type });
      for (const s of plan.steps) for (const [port, v] of Object.entries(s.in || {})) {
        const refs = [].concat(/** @type {any} */ (v)), at = refs.indexOf("file:" + first.name);
        if (at < 0) continue;
        const many = (F.stepOf(S.reg, s) || { in: {} }).in[port]?.many, all = [...mine, ...add.map(n => "file:" + n)];
        const out = [...refs.slice(0, at), ...(many ? all : all.slice(0, 1)), ...refs.slice(at + 1)];
        if (!many && all.length > 1) warns.push(`${s.id}: input ${port} takes one file, so only ${all[0].slice(5)} goes in.`);
        s.in[port] = many ? out : out[0];
      }
      names = names.concat(add);
      for (const i of spare) F.removeInput(plan, i.name);
    }
    const prof = (typeof ST !== "undefined" && Array.isArray(ST.files) ? ST.files : []).filter((/** @type {any} */ f) => names.some(n => F.inData(n) === f.name) && f.spectrum_mode === "profile");
    if (prof.length) for (const s of plan.steps) {
      const step = F.stepOf(S.reg, s), alg = step && F.effective(s, step).algorithm, mode = alg && alg.applicability?.spectrum_mode;
      if (Array.isArray(mode) && !mode.includes("profile")) warns.push(`${prof.length} profile file${prof.length > 1 ? "s" : ""} (${prof.map((/** @type {any} */ f) => F.diskOf(f.name)).slice(0, 3).join(", ")}${prof.length > 3 ? "…" : ""}) reach ${s.id} with ${alg.id}, which needs centroided data. Add a spectra.centroid step before index.mzidx, or pick an algorithm that takes profile data.`);
    }
    return { plan: F.withReadings(plan), names, warns };
  };

  /** keeps `doc` as the content of the sample list `input` and its SHA-256 on the input; resolves when the hash is set @param {any} S @param {any} input @param {any} doc */
  F.samplesSet = async (S, input, doc) => {
    S.samples = S.samples || {}; S.samples[input.name] = doc;
    // no file has a place in the run: the Rust numbers them by the start times
    const rows = doc.samples || [];
    if (rows.every((/** @type {any} */ s) => !s.injection_order)) await Promise.all(rows.map(async (/** @type {any} */ s) => { if (!s.acquired && s.file) s.acquired = await F.startOf(F.inData(s.file)); }));
    const c = G.SAMPLES_DOC ? await G.SAMPLES_DOC.canonical(doc) : null;
    if (c && /^[0-9a-f]{64}$/.test(c.sha256)) { input.sha256 = c.sha256; S.samplesJson = S.samplesJson || {}; S.samplesJson[input.name] = c.json; }
    else input.sha256 = "";
  };

  /** an empty entry of the table */
  const blank = F.sampleBlank = () => ({ compound: "", concentration: null, file: "", istd: false, note: "", injection_order: 0, replicate: 1, series: "", sha256: "", time: null, time_confirmed: false, time_min: null, kind: "sample", blank_kind: null, concentration_unit: null, time_unit: "min" });

  /** the pairing that tp.dig_lr, tp.link and tp.network make of a sample list with the scan files of the plan to run, shown before the run: the op `pair` (the Rust of
   * `mzlab-cli sample pair --json`, sample-pair/1; on the site the lazy .wasm `search`). No role words, as the steps use none @param {any} S @param {any} doc @returns {Promise<HTMLElement>} */
  F.samplesPair = async (S, doc) => {
    const I = G.I18N, t = (/** @type {string} */ k, /** @type {any} */ p) => I.t(k, p), { el } = F, note = (/** @type {string} */ text) => el("p", { class: "fl-note", role: "status", text });
    const files = F.runPlanFromData(S).plan.inputs.filter((/** @type {any} */ i) => i.type === "raw" || i.type === "mzml").map((/** @type {any} */ i) => i.name);
    if (!files.length) return note(t("flow.samplepair.noFiles"));
    /** @type {any} */ let r = null;
    try { const c = await G.SAMPLES_DOC.canonical(doc); r = await G.SAMPLES_DOC.post("pair", { samples: c.json, files }); } catch (_) { /* no answer: said below */ }
    if (!r || r.error_key || r.schema !== "sample-pair/1") return note(r && r.error_key ? I.err(r).message : t("flow.samplepair.fail"));
    const cell = (/** @type {string} */ text) => el("td", { text });
    const choices = r.pairing.map((/** @type {any} */ n) => el("tr", {}, cell(n.file), cell(t(`flow.samplepair.${n.action}`)), cell(n.role), cell(n.evidence)));
    const marks = r.short_tokens.map((/** @type {any} */ m) => el("li", { text: t("flow.samplepair.short", { file: m.file, token: m.token, role: m.role }) }));
    return el("div", { class: "mg-panel" }, note(r.status === "complete" ? t("flow.samplepair.complete", { n: files.length }) : t("flow.samplepair.adjusted", { n: r.pairing.length, files: files.length })),
      choices.length ? el("table", {}, el("caption", { text: t("flow.samplepair.caption") }), el("tr", {}, ...["file", "action", "role", "evidence"].map(h => el("th", { text: t(`flow.samplepair.h.${h}`) }))), ...choices) : null,
      marks.length ? el("ul", { class: "fl-note" }, ...marks) : null);
  };

  /** the editor of one sample list: the metadata grid of flow-meta-grid.js @param {any} S @param {any} input the input of the plan */
  F.samplesEditor = (S, input) => (F.metaGrid ? F.metaGrid(S, input) : F.el("p", { class: "fl-note", text: "Loading the sample table…" }));
})();
