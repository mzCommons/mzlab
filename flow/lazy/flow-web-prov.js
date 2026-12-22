// @ts-check
// Flow: the record of a run of «This browser». The facts the record asks of what each job made (size and SHA-256 of its files, the source of each index, the estimates and the memory of a job: worker-flow-web.js, the
// texts and warnings the executors keep in `x.files`) go to the engine (api/flow/sched/record_prov, record_run_report, record_plan), which writes `prov/1`, `run-report/2` and the plan with the same Rust as `flow run`.
// It covers the steps of the presets of `flow auto` (the TP steps too); a plan with another step has no record. The texts are kept in OPFS (mzlab/flow/prov.json, report.json) and in `F.webProv.last`.
// Used by flow-live.js at the end of a run and by flow-web-batch.js for the run folder of a group.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  const STEPS = ["spectra.centroid", "index.mzidx", "features.estimate", "features.detect", "features.align", "features.gapfill", "features.mrm", "features.group", "features.ms2_link", "table.match", "spectra.ms2", "export.table_csv",
    "tp.generate", "tp.link", "tp.filter", "tp.suspects", "tp.dig_lr", "features.union", "quant.targets", "quant.kinetics"];
  const OUT = "mzlab/flow/";
  // the states of a job in a run that has ended: what did not run after a failure (blocked, skipped) has no report; a stopped run has no record
  const ENDED = ["done", "reused", "error", "refused", "blocked", "skipped"];
  const base = (/** @type {any} */ inst) => String(inst.step).split("@")[0];

  /** one request to the facts worker @param {Worker} w @param {any} wasm @param {any} m */
  const ask = (w, wasm, m) => new Promise((resolve, reject) => {
    const id = Math.random();
    const done = (/** @type {MessageEvent} */ ev) => {
      if (ev.data.id !== id) return;
      w.removeEventListener("message", done);
      if (ev.data.error) { reject(Object.assign(new Error(ev.data.error.text), ev.data.error)); return; }
      try { resolve(JSON.parse(ev.data.json)); } catch (e) { reject(e); }
    };
    w.addEventListener("message", done);
    w.postMessage({ id, wasm, ...m });
  });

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

  /** SHA-256 and size of an input that is no scan file (samples, parent, library): the text the session holds, or the installed library it names; null when the page does not hold it @param {any} x @param {any} f */
  const heldInput = async (x, f) => {
    const t = (x.S.samplesJson || {})[f.name] ?? (F.parentText ? F.parentText(x.S, f.name) || null : null);
    if (typeof t !== "string") return null;
    if (!t.startsWith("installed:")) { const b = enc(t); return { sha256: await hex(b), size: b.length }; }
    if (f.sha256 && f.bytes) return { sha256: f.sha256, size: f.bytes };
    const b = new Uint8Array((await G.LIB.call("flow", { what: "bytes", id: t.slice(10) })).bytes);
    return { sha256: await hex(b), size: b.length };
  };

  /** why a job that waits did not run: its file is missing, or this browser does not do the step (the key and the parameters of the check of a plan). A job that waits for a failed one is not started: the engine leaves it out
   * @param {any} x @param {any} j @param {any} inst */
  const held = (x, j, inst) => [x.waitingInput, x.waitingSource, x.waitingProfile].some(w => w && w.has(x.jk(j)))
    ? { error_key: "err.flow.input.missing", params: { input: j.item || "" } } : { error_key: "err.flow.unavailable", params: { step: base(inst), platform: "wasm" } };

  /** the record of the run of the live session `x`, or null when the plan has a step the record does not cover, a job has not finished or a file has no hash here (the centroid mzML of a profile or vendor file is not kept in
   * the browser). A job that failed is recorded with its error and parameters (the steps after it are not started), as `flow run` records it.
   * Resolves with { prov, run_report, plan }, the texts of prov.json, report.json and plan.json
   * @param {any} x @param {any[]} jobs the jobs the scheduler reports (`jobs`)
   * @param {(name: string, from: { text?: string, path?: string }) => Promise<void>} [keep] is given every output of a step a saved run holds, as it is read: its text or its path in OPFS, `name` as the record labels it */
  const record = async (x, jobs, keep) => {
    const plan = x.plan;
    if (!plan.steps.every((/** @type {any} */ i) => STEPS.includes(base(i))) || !x.items.length || !x.registry) return null;
    if (!jobs.length || jobs.some(j => !ENDED.includes(j.state))) return null;
    const k = F.runners.web.kit, p = await k.getPool(), D = F.liveJobs.DIR, reg = x.S.reg;
    let alone = "";
    const w = new Worker(new URL("mzfinder/lazy/worker-flow-web.js", G.QTOOLS.ctx.base), { type: "module" });
    try {
      const wasm = p.featWasm, text0 = JSON.stringify(F.exportPlan(plan)), doc = JSON.parse(text0);
      const sources = new Map();
      for (const it of x.items) {
        if (!it.idx) return null;
        const s = await ask(w, wasm, { op: "source", paths: [it.idx.path] });
        if (!s.sha256) return null;
        sources.set(it.input, s);
      }
      for (const f of doc.inputs || []) { const s = sources.get(f.name) || await heldInput(x, f); if (!s) return null; f.sha256 = s.sha256; f.bytes = s.size; }
      // the facets of each scan input as `flow run` writes them into plan.json (`fill_facets`, one file at a time): the engine's rule on the index of the file; what the plan writes is kept
      for (const f of doc.inputs || []) {
        const it = x.items.find((/** @type {any} */ i) => i.input === f.name);
        if (!it || !["raw", "mzml", "mzidx"].includes(f.type)) continue;
        const got = JSON.parse(await p.ident("proofs", "series_facets", { paths: [it.idx.path] }));
        f.facets = { ...got, ...(f.facets || {}) };
      }
      const planText = JSON.stringify(doc), first = x.source(x.items[0]).path;
      const budgetMb = Number(G.MZLAB_RUST && G.MZLAB_RUST.budgetMb) || 0, registry = JSON.stringify(x.registry);
      /** the facts of a job from the indexes and the stored files it read @param {any} inst @param {string[]} paths @param {string[]} [stored] */
      const metaOf = (inst, paths, stored) => ask(w, wasm, { op: "meta", rotte: p.rotteWasm, paths, ...(stored ? { stored } : {}), plan: planText, registry, instance: inst.id, budgetMb });
      const portsOf = (/** @type {any} */ inst) => Object.entries(F.stepOf(reg, inst).out).map(([port, o]) => ({ port, type: /** @type {any} */ (o).type }));
      const fileOut = async (/** @type {any} */ inst, /** @type {string} */ path, /** @type {string} */ ext) => {
        const s = await ask(w, wasm, { op: "sha", paths: [path] });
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
          if (!f || typeof f.text !== "string") { if (n) continue; return null; }
          const b = enc(f.text), name = n || j.item ? f.name : inst.id + "." + last(f.name);
          if (keep) await keep(name, { text: f.text });
          if (last(name) === "json") told.push({ name, text: f.text });
          out.push({ ...o, sha256: await hex(b), bytes: b.length, label: name });
        }
        return out;
      };
      /** @type {{ name: string, text: string }[]} the documents the report reads */ const told = [];
      const reports = [];
      for (const j of jobs) {
        const inst = x.inst(j.instance), id = base(inst), key = x.keys.get(x.jk(j)), it = j.item ? x.item(j.item) : null, cached = j.state === "reused";
        const at = { instance: j.instance, ...(j.item ? { item: j.item } : {}) };
        // the pool renames the refusal of the engine: the record keeps the name of `flow run`
        if (j.state === "error" || j.state === "refused") { reports.push({ ...at, error_key: j.error_key === "error.featMemory" ? "error.memoryBudget" : j.error_key, params: j.params || {} }); continue; }
        if (j.state === "blocked") { reports.push({ ...at, ...held(x, j, inst) }); continue; }
        if (j.state !== "done" && !cached) continue;
        let r;
        if (id === "spectra.centroid") {
          // a file of centroids is copied as it is by `flow run`; the centroids of a profile file, or the mzML of a file a reader opens, are kept here as an index only
          const rb = await G.MZLAB_RUST_READY;
          if (!it || x.profile(it) || !/\.mzml$/i.test(it.input) || (rb && rb.isNative && rb.isNative(it.input))) return null;
          const s = sources.get(it.input);
          r = { outputs: [{ ...portsOf(inst)[0], sha256: s.sha256, bytes: s.size, ext: "mzML" }], file: { via: "passthrough" } };
        } else if (id === "index.mzidx") {
          if (!it) return null;
          // a partial read the index says (`source.lost`): the record reads it as `flow run` records it (`run_web.rs`)
          const s = sources.get(it.input) || {};
          r = { outputs: [await fileOut(inst, it.idx.path, "mzidx")], ...(s.lost ? { lost: s.lost } : {}) };
        } else if (id === "features.detect") {
          if (!it || !key) return null;
          r = { outputs: [await fileOut(inst, D + key + ".mzfeatf", "mzfeatf")], ...(await metaOf(inst, [first, x.source(it).path])) };
        } else if (id === "features.mrm" || id === "tp.suspects") {
          const own = id === "features.mrm" ? key : (x.files.get(inst.id) || {}).key, said = id === "features.mrm" && key ? await F.liveJobs.recall(p, await F.liveJobs.sha(key)) : null;
          if (!own) return null;
          r = { outputs: [await fileOut(inst, D + own + ".mzfeat", "mzfeat")], warnings: said && said.warnings || [] };
        } else if (id === "tp.link") {
          const notes = await textOuts(inst, j, 1), sref = String(F.refs(inst, "samples")[0] || "").replace(/^file:/, "");
          if (!key || !notes || !notes.length || (inst.params || {}).polarity == null) return null;
          r = { outputs: [await fileOut(inst, D + key + ".tp.mzfeat", "mzfeat"), ...notes], warnings: JSON.parse(await post("record_link_warnings", { samples: x.S.samplesJson[sref], names: x.items.map((/** @type {any} */ i) => i.input) })) };
        } else if (!["features.align", "features.gapfill"].includes(id)) {
          const outputs = await textOuts(inst, j);
          if (!outputs) return null;
          const est = id === "features.estimate" ? (await metaOf(inst, [first, x.source(it).path])).estimates : id === "tp.generate" ? await F.webTp.estimates(p, inst, F.webTp.indexPaths(x)) : [];
          r = { outputs, estimates: est, warnings: (x.files.get(inst.id) || {}).warnings || [] };
        } else {
          const al = x.alignOf(inst), alKey = x.onlyFilled(inst) ? x.keys.get(x.jk(j)) : x.tableKey(inst), up = x.upstream(al);
          if (!alKey) return null;
          const meta = await metaOf(inst, [first, first, ...up.map((/** @type {any} */ u) => u.path)], up.map((/** @type {any} */ u) => D + u.key + ".mzfeatf"));
          let path = D + alKey + ".mzfeat";
          if (x.onlyFilled(inst)) {
            // an alignment only gap fillings read keeps no table: the table of the alignment alone is made again without the gap filling
            const recipe = JSON.parse(await k.recipeOf(plan, x.registry, al, false));
            const stored = await Promise.all(up.map((/** @type {any} */ u) => p.fs.read(D + u.key + ".mzfeatf")));
            const table = await p.align(stored, up.map((/** @type {any} */ u) => u.path), JSON.stringify(recipe), x.jk(j), !!meta.mem && meta.mem.via === "slabs");
            alone = path = OUT + "alone.mzfeat";
            await p.fs.write(path, table.slice());
          }
          r = { outputs: [await fileOut(inst, path, "mzfeat")], ...meta };
        }
        reports.push({ ...at, ms: 0, cached, ...r });
      }
      const prov = await post("record_prov", { plan: planText, registry: x.registry, jobs: reports });
      const runReport = await post("record_run_report", { prov, outputs: told }), written = await post("record_plan", { plan: planText });
      await p.fs.write(OUT + "prov.json", new TextEncoder().encode(prov));
      await p.fs.write(OUT + "report.json", new TextEncoder().encode(runReport));
      F.webProv.last = { prov, run_report: runReport, plan: written };
      return F.webProv.last;
    } finally { w.terminate(); if (alone) await p.fs.remove(alone).catch(() => {}); }
  };

  /** @typedef {{ prov: string, run_report: string, plan: string }} Record */
  /** @type {{ last: Record | null, record: (x: any, jobs: any[], keep?: (name: string, from: { text?: string, path?: string }) => Promise<void>) => Promise<Record | null> }} */
  F.webProv = { last: null, record };
})();
