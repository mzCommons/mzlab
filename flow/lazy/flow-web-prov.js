// @ts-check
// Flow: the record of a run of «This browser». The facts the record asks of what each job made (size and SHA-256 of its files, the source of each index, the estimates and the memory of a job: worker-flow-web.js, the
// texts and warnings the executors keep in `x.files`) go to the engine (api/flow/sched/record_prov, record_run_report, record_plan), which writes `prov/1`, `run-report/2` and the plan with the same Rust as `flow run`.
// It covers the steps of the presets of `flow auto` (the TP steps too); a plan with another step has no record. The texts are kept in OPFS (mzlab/flow/prov.json, report.json) and in `F.webProv.last`.
// Used by flow-live.js at the end of a run and by flow-web-batch.js for the run folder of a group.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  const STEPS = ["spectra.centroid", "index.mzidx", "features.estimate", "features.detect", "features.align", "features.gapfill", "features.mrm", "features.group", "features.ms2_link", "table.match", "spectra.match", "annot.level", "spectra.ms2", "formula.ms1", "formula.ms2", "formula.classes", "screen.suspects", "annot.regulatory", "table.halogen", "table.background", "export.annotations", "export.table_csv",
    "table.filter", "tp.generate", "tp.link", "tp.filter", "tp.network", "tp.scheme", "tp.chains", "tp.position", "tp.suspects", "tp.dig_lr", "features.union", "quant.targets", "quant.kinetics", "quant.competition",
    "table.kinetic_class", "tp.pillars", "table.trend", "table.conditions", "table.covariate", "table.removal", "table.plausible"];
  const OUT = "mzlab/flow/";
  // the states of a job in a run that has ended: what did not run after a failure (blocked, skipped) has no report; a stopped run has no record
  const ENDED = ["done", "reused", "error", "refused", "blocked", "skipped"];
  const WARN_ION = "warn.flow.formula.ion";      // the name `flow run` gives it (flow_formula_ms1.rs)
  const base = (/** @type {any} */ inst) => String(inst.step).split("@")[0];

  /** a POST to the scheduler routes; the answer is the text of the record @param {string} op @param {any} body */
  const post = async (op, body) => {
    const t = await (await fetch("api/flow/sched/" + op, { method: "POST", body: JSON.stringify(body) })).text();
    let v = null; try { v = JSON.parse(t); } catch (_) { /* not JSON */ }
    if (v && !Array.isArray(v) && v.error_key) throw Object.assign(new Error(v.error_key), { key: v.error_key, params: v.params || {} });
    return t;
  };

  const enc = (/** @type {string} */ t) => new TextEncoder().encode(t);
  const hex = async (/** @type {Uint8Array} */ b) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", /** @type {any} */ (b)))].map(v => v.toString(16).padStart(2, "0")).join("");
  const last = (/** @type {string} */ name) => String(name).split(".").pop() || "";

  /** SHA-256 and size of an input that is no scan file (samples, parent, library): the text (or "b64:" bytes) the session holds, or the installed library it names; null when the page does not hold it @param {any} x @param {any} f */
  const heldInput = async (x, f) => {
    const t = (x.S.samplesJson || {})[f.name] ?? (F.parentText ? F.parentText(x.S, f.name) || null : null);
    if (typeof t !== "string") return null;
    if (!t.startsWith("installed:")) { const b = t.startsWith("b64:") ? F.webSuspects.bytesOf(t) : enc(t); return { sha256: await hex(b), size: b.length }; }
    if (f.sha256 && f.bytes) return { sha256: f.sha256, size: f.bytes };
    const b = new Uint8Array((await G.LIB.call("flow", { what: "bytes", id: t.slice(10) })).bytes);
    return { sha256: await hex(b), size: b.length };
  };

  /** why a job that waits did not run: its file is missing, or this browser does not do the step (the key and the parameters of the check of a plan). A job that waits for a failed one is not started: the engine leaves it out
   * @param {any} x @param {any} j @param {any} inst */
  const held = (x, j, inst) => [x.waitingInput, x.waitingSource, x.waitingProfile].some(w => w && w.has(x.jk(j)))
    ? { error_key: "err.flow.input.missing", params: { input: j.item || "" } } : { error_key: "err.flow.unavailable", params: { step: base(inst), platform: "wasm" } };

  /** the plan as `flow run` writes it (hashes, sizes and facets of its inputs) and what the index of each scan file says of its source; null when an input has no hash here @param {any} x @param {any} p @param {(q: any) => Promise<any>} read */
  const planOf = async (x, p, read) => {
    const doc = JSON.parse(JSON.stringify(F.exportPlan(x.plan))), sources = new Map();
    if (x.items.some((/** @type {any} */ it) => !it.idx)) return null;
    const found = await Promise.all(x.items.map((/** @type {any} */ it) => read({ op: "source", paths: [it.idx.path] })));
    if (found.some(s => !s.sha256)) return null;
    x.items.forEach((/** @type {any} */ it, /** @type {number} */ k) => sources.set(it.input, found[k]));
    for (const f of doc.inputs || []) { const s = sources.get(f.name) || await heldInput(x, f); if (!s) return null; f.sha256 = s.sha256; f.bytes = s.size; }
    // the facets of each scan input as `flow run` writes them into plan.json (`fill_facets`): the engine's rule on the index of the file; what the plan writes is kept
    await Promise.all((doc.inputs || []).map(async (/** @type {any} */ f) => {
      const it = x.items.find((/** @type {any} */ i) => i.input === f.name);
      if (!it || !["raw", "mzml", "mzidx"].includes(f.type)) return;
      const got = JSON.parse(await p.ident("proofs", "series_facets", { paths: [it.idx.path] }));
      f.facets = { ...got, ...(f.facets || {}) };
    }));
    return { text: JSON.stringify(doc), sources };
  };

  /** the question the facts worker is asked about a job (`meta`): the same text for the record and for `warm`, which asks it early @param {any} x @param {any} p @param {string} text the plan @param {any} inst @param {string[]} paths @param {string[]} [stored] */
  const metaMsg = (x, p, text, inst, paths, stored) => ({ op: "meta", rotte: p.rotteWasm, paths, ...(stored ? { stored } : {}), plan: text, registry: JSON.stringify(x.registry), instance: inst.id, budgetMb: F.runners.web.kit.safeMb() });
  /** an answer of the facts worker, asked once for the same question: what `warm` asked while the run went is what the record finds @param {any} x @param {(q: any) => Promise<any>} read @param {any} msg */
  const askMeta = (x, read, msg) => { const k = JSON.stringify(msg), m = x.metas ||= new Map(); if (!m.has(k)) m.set(k, read(msg)); return /** @type {Promise<any>} */ (m.get(k)); };

  /** what reads the facts of the jobs of a run: `c` is the run (session `x`, pool `p`, plan text, `read` the facts worker, `told` the documents the report reads, `keep`) @param {any} c */
  const readers = c => {
    const { x, p, read, keep, told } = c, reg = x.S.reg, first = x.source(x.items[0]).path;
    /** the facts of a job from the indexes and the stored files it read @param {any} inst @param {string[]} paths @param {string[]} [stored] */
    const metaOf = (inst, paths, stored) => askMeta(x, read, metaMsg(x, p, c.text, inst, paths, stored));
    /** SHA-256 and size of a file of OPFS, read once: the centroids and the index of a file are the same .mzidx; `warm` read the ones of the jobs that ended before the run did @param {string} path */
    const shaOf = path => { const shas = x.shas ||= new Map(); if (!shas.has(path)) shas.set(path, read({ op: "sha", paths: [path] })); return /** @type {Promise<any>} */ (shas.get(path)); };
    /** what the centroids of a profile file were made with: the index keeps it (a maker's file, made in one decoding), or the key of the copy of a profile mzML (rust-flow-centroid.js); null for an index of an earlier version @param {string} path */
    const noteOf = async path => {
      const kept = (await read({ op: "source", paths: [path] })).centroids, mark = path.replace(/\.cen\.mzidx$/, ".cen.key");
      if (kept || mark === path || !await F.liveJobs.has(p, mark)) return kept || null;
      const text = new TextDecoder().decode(await p.fs.read(mark)).split("\n")[1];
      return text ? JSON.parse(text) : null;
    };
    const portsOf = (/** @type {any} */ inst) => Object.entries(F.stepOf(reg, inst).out).map(([port, o]) => ({ port, type: /** @type {any} */ (o).type }));
    const fileOut = async (/** @type {any} */ inst, /** @type {string} */ path, /** @type {string} */ ext) => {
      const s = await shaOf(path);
      if (keep && ext === "mzfeat") await keep(inst.id + "." + ext, { path });
      return { ...portsOf(inst)[0], sha256: s.sha256, bytes: s.bytes, ext };
    };
    /** the texts the executor of a job kept: the first port under the id of the step (and its file), another one under `<id>.<port>`; the first is named `<id>[-<root>].<ext>`, as `flow run` names it; null when the first is not there
     * @param {any} inst @param {any} j @param {number} [from] the first port whose output is a text */
    const textOuts = async (inst, j, from = 0) => {
      const out = [];
      for (const [n, o] of portsOf(inst).entries()) {
        if (n < from) continue;
        const f = x.files.get(n ? inst.id + "." + o.port : j.item ? x.jk(j) : inst.id);
        // a workbook is kept as its bytes, every other output as its text
        if (!f || typeof f.text !== "string" && !(f.text instanceof Uint8Array)) { if (n) continue; return null; }
        const b = typeof f.text === "string" ? enc(f.text) : f.text, name = f.name;
        if (keep) await keep(name, { text: f.text });
        if (last(name) === "json") told.push({ at: c.order.get(j), name, text: f.text });
        out.push({ ...o, sha256: await hex(b), bytes: b.length, label: name });
      }
      return out;
    };
    return { first, noteOf, metaOf, portsOf, fileOut, textOuts };
  };

  /** the table of an alignment or a gap filling @param {any} c @param {any} j @param {any} inst */
  const tableOf = async (c, j, inst) => {
    const { x, p } = c, { first, metaOf, fileOut } = c.of, D = F.liveJobs.DIR;
    const al = x.alignOf(inst), alKey = x.onlyFilled(inst) ? x.keys.get(x.jk(j)) : x.tableKey(inst), up = x.upstream(al);
    if (!alKey) return null;
    // `x.facts`: the batch reads the memory of the alignment from here (flow-web-batch.js)
    const asked = metaOf(inst, [first, first, ...up.map((/** @type {any} */ u) => u.path)], up.map((/** @type {any} */ u) => D + u.key + ".mzfeatf"));
    asked.catch(() => {});      // awaited below, after the table
    let path = D + alKey + ".mzfeat";
    if (x.onlyFilled(inst)) {
      // an alignment only gap fillings read keeps no table: the table of the alignment alone is made again without the gap filling
      const recipe = JSON.parse(await F.runners.web.kit.recipeOf(x.plan, x.registry, al, false));
      const stored = await F.liveJobs.detections(p, up.map((/** @type {any} */ u) => u.key));
      const table = await F.runners.web.kit.inTurn(null, () => p.align(stored, up.map((/** @type {any} */ u) => u.path), JSON.stringify(recipe), x.jk(j), true));
      c.alone = path = OUT + "alone.mzfeat";
      await p.fs.write(path, table.slice());
    }
    const meta = await asked;
    (x.facts ||= new Map()).set(inst.id, meta);
    return { outputs: [await fileOut(inst, path, "mzfeat")], ...meta };
  };

  /** what `flow run` records of the ion of formula.ms1: the ones the files gave when the plan names none, and a warning for an ion of the other polarity @param {any} inst @param {string} text formulas/1 */
  const ionsOf = (inst, text) => {
    const all = JSON.parse(text).features || [], ions = [...new Set(all.map((/** @type {any} */ f) => f.ion).filter(Boolean))].sort();
    return {
      estimates: (inst.params || {}).ion == null && ions.length ? [{ name: "ion", value: ions.join(", "), proof: "scan polarity of the files" }] : [],
      warnings: all.some((/** @type {any} */ f) => f.warning === WARN_ION) ? [WARN_ION] : [],
    };
  };

  /** the outputs, estimates, memory and warnings of a job that ended well, as `record_prov` reads them; null when this browser does not hold them @param {any} c @param {any} j */
  const resultOf = async (c, j) => {
    const { x, p, sources } = c, { noteOf, metaOf, portsOf, fileOut, textOuts } = c.of, D = F.liveJobs.DIR;
    const inst = x.inst(j.instance), id = base(inst), key = x.keys.get(x.jk(j)), it = j.item ? x.item(j.item) : null;
    const own = (/** @type {any} */ i) => [x.source(i).path, x.source(i).path];      // a step on one file reads no other one: the first index of the series is for the alignment
    if (id === "spectra.centroid") {
      if (!it || !x.source(it)) return null;
      const s = sources.get(it.input), { path } = x.source(it);
      // a file of centroids is copied as it is by `flow run`
      if (await F.webIdent.passes(x, it)) return { outputs: [{ ...portsOf(inst)[0], sha256: s.sha256, bytes: s.size, ext: "mzML" }], file: { via: "passthrough" } };
      // the mzML `flow run` writes of a profile file, or of a file a reader opens, is kept here as its index only: the record names what is kept
      const note = x.profile(it) ? await noteOf(path) : { file: { via: "passthrough" }, estimates: [], warnings: [] };
      if (!note) return null;
      if (s.lost) { note.warnings.push(s.lost.cause); note.file.lost = s.lost; }
      return { outputs: [await fileOut(inst, path, "mzidx")], ...note };
    }
    if (id === "index.mzidx") {
      if (!it) return null;
      // a partial read the index says (`source.lost`): the record reads it as `flow run` records it (`run_web.rs`)
      const s = sources.get(it.input) || {};
      return { outputs: [await fileOut(inst, x.source(it).path, "mzidx")], ...(s.lost && !F.findStep(x.plan, "spectra.centroid") ? { lost: s.lost } : {}) };      // after spectra.centroid the loss is said there: the index reads its mzML
    }
    if (id === "features.detect") {
      if (!it || !key) return null;
      return { outputs: [await fileOut(inst, D + key + ".mzfeatf", "mzfeatf")], ...(await metaOf(inst, own(it))) };
    }
    if (id === "features.mrm" || id === "tp.suspects") {
      const own = id === "features.mrm" ? key : (x.files.get(inst.id) || {}).key, said = id === "features.mrm" && key ? await F.liveJobs.recall(p, await F.liveJobs.sha(key)) : null;
      if (!own) return null;
      return { outputs: [await fileOut(inst, D + own + ".mzfeat", "mzfeat")], warnings: said && said.warnings || [] };
    }
    if (id === "tp.link") {
      const notes = await textOuts(inst, j, 1), sref = String(F.refs(inst, "samples")[0] || "").replace(/^file:/, "");
      if (!key || !notes || !notes.length || (inst.params || {}).polarity == null) return null;
      const said = JSON.parse(await post("record_link_warnings", { samples: x.S.samplesJson[sref], names: x.items.map((/** @type {any} */ i) => i.input) }));
      // several comparable rows of the parent mass: the pairing document says which was taken (`parent_choice`), as `flow run` records it
      const doc = x.files.get(inst.id + "." + (portsOf(inst)[1] || {}).port), pick = (() => { try { return JSON.parse(doc.text).parent_choice; } catch { return null; } })();
      if (pick?.raw_rt != null) said.push("warn.flow.link.parentRaw");
      if (pick?.alternatives?.length) said.push(pick.differs ? "warn.flow.link.parentChosenDiffers" : "warn.flow.link.parentChosen");
      return { outputs: [await fileOut(inst, D + key + ".tp.mzfeat", "mzfeat"), ...notes], warnings: said };
    }
    if (!["features.align", "features.gapfill"].includes(id)) {
      const outputs = await textOuts(inst, j);
      if (!outputs) return null;
      if (id === "formula.ms1") return { outputs, ...ionsOf(inst, x.files.get(inst.id).text) };
      const est = id === "features.estimate" ? (await metaOf(inst, own(it))).estimates : id === "tp.generate" ? await F.webTp.estimates(p, inst, F.webTp.indexPaths(x)) : [];
      return { outputs, estimates: est, warnings: (x.files.get(inst.id) || {}).warnings || [] };
    }
    return tableOf(c, j, inst);
  };

  /** a document can change `run-report/2` only if it holds one of the members or formats the report reads (`OUTPUT_KEYS` and the formats of `run_report.rs`); the others (a group table of 60 MB) are not sent to the engine, which would parse them to find nothing */
  const READ_BY_REPORT = /"(?:roles|regulatory|suspect_files)"|(?:annot|screen|report)\/[12]/;
  /** the record of the run of the live session `x`, or null when the plan has a step the record does not cover, a job has not finished or a file has no hash here (the centroid mzML of a profile or vendor file is not kept in
   * the browser). A job that failed is recorded with its error and parameters (the steps after it are not started), as `flow run` records it.
   * Resolves with { prov, run_report, plan }, the texts of prov.json, report.json and plan.json
   * @param {any} x @param {any[]} jobs the jobs the scheduler reports (`jobs`)
   * @param {(name: string, from: { text?: string, path?: string }) => Promise<void>} [keep] is given every output of a step a saved run holds, as it is read: its text or its path in OPFS, `name` as the record labels it */
  const record = async (x, jobs, keep) => {
    if (!x.plan.steps.every((/** @type {any} */ i) => STEPS.includes(base(i))) || !x.items.length || !x.registry) return null;
    if (!jobs.length || jobs.some(j => !ENDED.includes(j.state))) return null;
    const p = await F.runners.web.kit.getPool(), read = F.runners.web.kit.ask;
    /** @type {any} */ const c = { x, p, read, keep, told: [], alone: "", order: new Map(jobs.map((j, k) => [j, k])) };
    p.free();      // the memory of the detections goes back before the files are read again
    try {
      const made = await planOf(x, p, read);
      if (!made) return null;
      Object.assign(c, made); c.of = readers(c);
      // the jobs are read together (the files in parallel, `kit.ask`) and told in their order
      const got = await Promise.allSettled(jobs.map(async j => {
        const at = { instance: j.instance, ...(j.item ? { item: j.item } : {}) }, cached = j.state === "reused";
        // the pool renames the refusal of the engine: the record keeps the name of `flow run`
        if (j.state === "error" || j.state === "refused") return { ...at, error_key: j.error_key === "error.featMemory" ? "error.memoryBudget" : j.error_key, params: j.params || {} };
        if (j.state === "blocked") return { ...at, ...held(x, j, x.inst(j.instance)) };
        if (j.state !== "done" && !cached) return undefined;
        const r = await resultOf(c, j);
        return r && { ...at, ms: 0, cached, ...r };
      }));
      const bad = got.find(r => r.status === "rejected");
      if (bad) throw /** @type {PromiseRejectedResult} */ (bad).reason;
      const all = got.map(r => /** @type {PromiseFulfilledResult<any>} */ (r).value), reports = all.filter(r => r !== undefined);
      if (reports.includes(null)) return null;
      c.told.sort((/** @type {any} */ a, /** @type {any} */ b) => a.at - b.at);
      const prov = await post("record_prov", { plan: c.text, registry: x.registry, jobs: reports, commit: G.MZLAB_COMMIT });
      const runReport = await post("record_run_report", { prov, outputs: c.told.filter((/** @type {any} */ t) => READ_BY_REPORT.test(t.text)).map((/** @type {any} */ t) => ({ name: t.name, text: t.text })) }), written = await post("record_plan", { plan: c.text });
      await p.fs.write(OUT + "prov.json", enc(prov));
      await p.fs.write(OUT + "report.json", enc(runReport));
      F.webProv.last = { prov, run_report: runReport, plan: written };
      return F.webProv.last;
    } finally { x.shas = x.metas = x.planMade = null; if (c.alone) await p.fs.remove(c.alone).catch(() => {}); }
  };

  /** the facts of a detection (`meta`), asked when the job ends: they need the plan with the hashes of every index, so they wait until the indexes are there (the plan is made once, from the first job that finds them) @param {any} x @param {any} inst @param {any} it */
  const warmMeta = async (x, inst, it) => {
    const p = await F.runners.web.kit.getPool(), read = F.runners.web.kit.ask;
    let made = x.planMade; if (!made) x.planMade = made = planOf(x, p, read);
    const done = await made;
    if (!done) { if (x.planMade === made) x.planMade = null; return; }
    const own = x.source(it).path;
    askMeta(x, read, metaMsg(x, p, done.text, inst, [own, own])).catch(() => {});
  };

  /** a job of the run ended: the SHA-256 of the file it made is read now, by the workers of the facts, while the pool still works, and not after the last step (the record asks for it then). The path is the one `resultOf` reads;
   * a job that writes the same path later asks again, so the last answer is of the file as it ended. Nothing here may fail the run @param {any} x @param {any} e the event of the job (instance, item, key) */
  const warm = (x, e) => {
    if (x.stopped) return;      // a cancelled run keeps no record: nothing more is read for it
    try {
      const inst = x.inst(e.instance), id = base(inst), it = e.item ? x.item(e.item) : null, key = x.keys.get(x.jk(e)), D = F.liveJobs.DIR;
      const path = id === "index.mzidx" || id === "spectra.centroid" ? it && x.source(it) && x.source(it).path
        : id === "features.detect" ? key && D + key + ".mzfeatf" : id === "tp.link" ? key && D + key + ".tp.mzfeat" : null;
      if (it && (id === "features.detect" || id === "features.estimate") && F.runners.web.kit.ask) warmMeta(x, inst, it).catch(() => {});      // the facts of the file, asked once for the same question
      if (!path || !F.runners.web.kit.ask || (key && (x.shas || new Map()).has(path))) return;      // a path named by the key of the job holds the same bytes whenever it is asked
      const asked = F.runners.web.kit.ask({ op: "sha", paths: [path] });
      asked.catch(() => {});
      (x.shas ||= new Map()).set(path, asked);
    } catch (_) { /* the record reads it then */ }
  };

  /** @typedef {{ prov: string, run_report: string, plan: string }} Record */
  /** @type {{ last: Record | null, record: (x: any, jobs: any[], keep?: (name: string, from: { text?: string, path?: string }) => Promise<void>) => Promise<Record | null>, warm: (x: any, e: any) => void }} */
  F.webProv = { last: null, record, warm };
})();
