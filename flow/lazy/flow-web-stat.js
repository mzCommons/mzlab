// @ts-check
// Flow (administrator mode): table.stats, table.pca, table.kmd, table.halogen, table.background, table.compare, table.trend, table.conditions and table.covariate in this browser. The texts are `flow_stats`, `flow_pca`, `flow_kmd`, `flow_halogen`, `flow_background`, `flow_compare`, `flow_trend` and `flow_kinetic_class` of the `flowtab` .wasm (loaded when one of
// these steps runs): `mzlab_feat::flow_stat`, the functions `flow run` calls, so stat/1, the PCA answer, the Kendrick text and compare/1 are the same bytes (compare/1 names its table: the file name the native run reads, `tab.name`). The table is the alignment (or gap filling)
// of the same plan, kept in OPFS, or the table a `table.filter` view of it stands for (`F.liveJobs.tableOf`); `samples` and `design` are files of the plan (their text in S.samplesJson). The text is kept like the other results, under the key of the job. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  // step -> the .wasm function and the plan files it reads besides the table
  /** @type {Record<string, [string, string[]]>} */
  const OPS = { "table.stats": ["flow_stats", ["samples", "design"]], "table.pca": ["flow_pca", ["samples"]], "table.kmd": ["flow_kmd", []], "table.halogen": ["flow_halogen", []], "table.background": ["flow_background", ["samples", "hits", "keys", "levels", "spectra"]], "table.compare": ["flow_compare", ["samples"]], "table.kinetic_class": ["flow_kinetic_class", ["samples"]], "table.trend": ["flow_trend", ["samples", "levels"]], "table.conditions": ["flow_conditions", ["samples"]], "table.covariate": ["flow_covariate", ["samples"]], "table.removal": ["flow_removal", ["samples"]] };
  // the steps that also write their report as a sheet (port `sheet`), and the .wasm function that does it
  /** @type {Record<string, string>} */
  const SHEETS = { flow_conditions: "flow_conditions_csv", flow_covariate: "flow_covariate_sheet", flow_removal: "flow_removal_sheet" };
  // the plan files a step may leave unwired (an empty text goes to the .wasm)
  /** @type {Record<string, string[]>} */
  const OPTIONAL = { "table.background": ["samples", "hits", "keys", "levels", "spectra"], "table.compare": ["samples"], "table.kinetic_class": ["samples"], "table.trend": ["samples", "levels"], "table.conditions": ["samples"] };
  const STEPS = Object.keys(OPS);
  /** the words of the warnings of the step on its card (`ev.note` of flow-live.js), none when it has none @param {any} x @param {any} inst @param {string[] | undefined} w */
  const note = (x, inst, w) => { if (w && w.length) x.notes.set(inst.id, w.map(k => F.message({ key: k, params: {} })).join(" ")); else x.notes.delete(inst.id); };
  const J = () => F.liveJobs, kit = () => F.runners.web.kit;
  const enc = (/** @type {string} */ s) => new TextEncoder().encode(s);
  const base = (/** @type {any} */ inst) => String(inst.step).split("@")[0];
  /** an error of a .wasm ({error_key, params} as text) as the page's {key, params} @param {any} e */
  const asError = e => { let j = null; try { j = JSON.parse(String(e)); } catch (_) { /* not JSON */ } return j && j.error_key ? Object.assign(new Error(j.error_key), { key: j.error_key, params: j.params || {} }) : e; };

  /** the lab list of background ions, as the site serves it (the same file `flow run` embeds) @type {Promise<Uint8Array> | null} */
  let listP = null;
  const contaminants = () => listP || (listP = fetch(new URL("static/contaminanti.json", document.baseURI)).then(r => (r.ok ? r.arrayBuffer() : Promise.reject(new Error("contaminanti.json")))).then(b => new Uint8Array(b)).catch(e => { listP = null; throw e; }));

  /** the text of a file of the plan on port `port` (null when the port is not wired, or the browser does not hold the file) @param {any} x @param {any} inst @param {string} port */
  const fileText = (x, inst, port) => {
    const ref = String(F.refs(inst, port)[0] || "");
    if (!ref.startsWith("file:")) return null;
    const t = x.S.samplesJson && x.S.samplesJson[ref.slice(5)];
    return typeof t === "string" ? t : null;
  };

  /** the indexes of the `index` port (the .mzidx of the time-0 files, whose noise judges presence), in the order of the items, with the name each is reported under; none when the port is not wired or leads elsewhere @param {any} x @param {any} inst */
  const indexFiles = (x, inst) => {
    const ids = F.refs(inst, "index").map((/** @type {any} */ r) => String(r)).filter((/** @type {string} */ r) => !r.startsWith("file:")).map((/** @type {string} */ r) => r.split(".")[0]);
    if (!ids.length || ids.some((/** @type {string} */ id) => { const up = x.inst(id); return !up || base(up) !== "index.mzidx"; })) return [];
    return x.items.map((/** @type {any} */ it) => ({ name: it.input, src: x.source(it) })).filter((/** @type {any} */ f) => f.src);
  };

  /** the falls behind the half-lives of table.kinetic_class (nearly all its time), each share a job of the pool, joined in order @param {any} x @param {any} job @param {any} p @param {Record<string, any>} m */
  const falls = async (x, job, p, m) => {
    const { points } = await p.ident("flowtab", "flow_kinetic_needed", m, true);
    /** @type {{ falls: Float64Array }[]} */
    const made = await F.webQuant.inShares(x, job, p, points, (/** @type {Float64Array} */ share, /** @type {any} */ step) => p.ident("flowtab", "flow_kinetic_falls", { share }, true, step));
    return Float64Array.from(made.flatMap(r => Array.from(r.falls)));
  };

  /** table.stats | table.pca | table.kmd | table.compare | table.kinetic_class | table.trend @param {any} x @param {any} spec @param {any} inst */
  const run = async (x, spec, inst) => {
    const [fn, ports] = OPS[base(inst)], j = J().job(spec), p = await kit().getPool();
    const optional = OPTIONAL[base(inst)] || [];
    // an optional port that is not wired is an empty text; a wired one the browser does not hold still waits for the computer
    // table.trend and table.background read `levels` (annot/1) from the step of this plan that wrote it (F.webIdent.textOf)
    const texts = await Promise.all(ports.map(async port => (optional.includes(port) && !F.refs(inst, port).length ? "" : port === "levels" || port === "hits" || port === "spectra" ? ((await F.webIdent.textOf(x, p, inst, port)) || { text: null }).text : fileText(x, inst, port))));
    const tab = await J().tableOf(x, p, inst, "table");
    // table.compare and table.kinetic_class: with the index port wired, the noise of each row in the time-0 files judges presence (`flow_row_noise`, the text `row_noise` of the parameters)
    const wired = optional.length > 0 && F.refs(inst, "index").length > 0, idx = wired ? indexFiles(x, inst) : [];
    if (!tab || texts.includes(null) || (wired && !idx.length)) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const shas = await Promise.all(texts.map(t => J().sha(/** @type {string} */ (t))));
    const key = await J().sha([spec.key, ...shas, tab.key, ...idx.map((/** @type {any} */ f) => f.name + "\t" + f.src.path)].join("\n")), hit = await J().recall(p, key, inst.id);
    // table.kinetic_class with columns on also keeps the table with the class columns (OPFS, under the key of the job; the port `features`): a cached report without it runs again
    const cols = fn === "flow_kinetic_class" && ({ ...F.defaults(inst, F.stepOf(x.S.reg, inst), true), ...(inst.params || {}) }).columns === "on", tpath = J().DIR + key + ".features.mzfeat";
    const keepTable = () => x.files.set(inst.id + ".features", { id: inst.id, name: inst.id + ".features.mzfeat", key: key + ".features" });
    // the sheet of table.conditions, table.covariate and table.removal is kept with the report (port `sheet`)
    const both = fn in SHEETS, keepSheet = async (/** @type {any} */ bundle) => { if (bundle) { const s = { id: inst.id, name: inst.id + ".csv", text: bundle.sheet }; x.files.set(inst.id + ".sheet", s); await F.webMsn.keep(s.name, s.text); } };
    if (hit && (!both || hit.bundle) && (!cols || await J().has(p, tpath))) { if (cols) keepTable(); await keepSheet(hit.bundle); x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); note(x, inst, hit.warnings); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = JSON.stringify({ ...F.defaults(inst, F.stepOf(x.S.reg, inst), true), ...(inst.params || {}) });
    return J().detached(x, spec, inst, async () => {
      /** @type {Record<string, any>} */
      const m = { params };
      const own = fn === "flow_compare" || fn === "flow_kinetic_class" || fn === "flow_trend" || fn === "flow_conditions" || fn === "flow_covariate" || fn === "flow_removal";
      if (own) m.name = tab.name;
      m.table = await tab.read();
      ports.forEach((port, i) => { m[port] = enc(/** @type {string} */ (texts[i])); });
      if (fn === "flow_background") m.lists = await contaminants();
      let text;
      try {
        if (idx.length) {
          const noise = await p.ident("proofs", "flow_row_noise", { kind: fn === "flow_kinetic_class" ? "kinetic_class" : "compare", params, name: tab.name, table: m.table, samples: m.samples || new Uint8Array(0), names: JSON.stringify(idx.map((/** @type {any} */ f) => f.name)), paths: idx.map((/** @type {any} */ f) => f.src.path) });
          if (noise) m.params = JSON.stringify({ ...JSON.parse(params), row_noise: noise });
        }
        if (fn === "flow_kinetic_class") m.falls = await falls(x, j, p, m);
        text = await p.ident("flowtab", fn, m);
      } catch (e) { throw asError(e); }
      if (cols) { await p.fs.write(tpath, (await p.ident("flowtab", "flow_table_with_kin", { table: m.table, kin: (await p.ident("flowtab", "flow_kinetic_block", m, true)).bytes }, true)).bytes.slice()); keepTable(); }
      const r = { name: inst.id + ".json", text, ...(both ? { bundle: { sheet: await p.ident("flowtab", SHEETS[fn], { report: text }) } } : {}) };
      // a comparison that compared nothing ends ok with `warn.stats.nothingCompared` (`flow_stats_warnings`, the keys `flow run` records)
      const warnings = fn === "flow_stats" ? JSON.parse(await p.ident("flowtab", "flow_stats_warnings", { text })) : [];
      await F.webMsn.keep(r.name, r.text); await J().remember(p, key, { ...r, warnings }); note(x, inst, warnings);
      x.files.set(inst.id, { id: inst.id, name: r.name, text }); await keepSheet(r.bundle);
      await x.call("finished", { job: j, result: warnings.length ? { ms: performance.now() - t0, warnings } : { ms: performance.now() - t0 } });
    });
  };

  F.webStat = { run, STEPS };
})();
