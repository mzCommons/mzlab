// @ts-check
// Flow (administrator mode): features.union in this browser. The feature tables of the series (one alignment of the same plan per series, kept in OPFS, or the table a `table.filter` view of it
// stands for: `F.liveJobs.tableOf`) are written as CSV by `flow_series_csv` of the `flowtab` .wasm (`mzlab_feat::union::series_csv`, with a `polarity` column only when the tables' polarities differ) and joined by `union_tables` of the `rotte` .wasm (the rust worker op `lr_union`:
// `series_union::run`, the function `flow run` calls), so the bytes are the same and flowtab does not carry the join. Both are kept like the two outputs of quant.targets: `<id>.csv` and, under `<id>.union`,
// `<id>.union.json`; a series can also be a CSV target list of the plan (`file:marked.csv`). The job cache holds one {name, text} per key, so the document is a second entry, `<key>-union`, and a hit needs both. With `blanks` and `samples` wired
// the list gains the contaminant columns: `flow_union_flag` of the `interp` .wasm (`mzlab_feat::contaminant::flag_list`, same bytes as `flow run`). English only.
(() => {
  "use strict";
  const G = /** @type {any} */ (globalThis), F = G.FLOW;
  const STEPS = ["features.union"];
  const J = () => F.liveJobs, kit = () => F.runners.web.kit;
  const enc = (/** @type {string} */ s) => new TextEncoder().encode(s);
  /** the text of the samples file of the plan (null when the browser does not hold it) @param {any} x @param {any} inst */
  const samplesText = (x, inst) => {
    const ref = String(F.refs(inst, "samples")[0] || "");
    const t = ref.startsWith("file:") && x.S.samplesJson && x.S.samplesJson[ref.slice(5)];
    return typeof t === "string" ? t : null;
  };
  /** an error of a .wasm ({error_key, params} as text) as the page's {key, params} @param {any} e */
  const asError = e => { let j = null; try { j = JSON.parse(String(e)); } catch (_) { /* not JSON */ } return j && j.error_key ? Object.assign(new Error(j.error_key), { key: j.error_key, params: j.params || {} }) : e; };

  /** a series that is a CSV target list of the plan (`file:marked.csv`, the points marked on the map: `union::plain_csv`), from the texts the page holds, else null @param {any} x @param {any} inst @param {number} k */
  const listOf = async (x, inst, k) => {
    const ref = String(F.refs(inst, "table")[k] || ""), t = ref.startsWith("file:") && x.S.samplesJson && x.S.samplesJson[ref.slice(5)];
    return typeof t === "string" ? { key: await J().sha(ref.slice(5) + "\n" + t), read: async () => enc(t), name: ref.slice(5) } : null;
  };
  /** features.union @param {any} x @param {any} spec @param {any} inst */
  const run = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), n = F.refs(inst, "table").length, tabs = [], rb = await G.MZLAB_RUST_READY;
    if (!rb || rb.disabled || !rb.rpc) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    for (let k = 0; k < n; k++) { const t = await J().tableOf(x, p, inst, "table", k) || await listOf(x, inst, k); if (!t) { await x.call("block", { job: j, by: "platform.computer" }); return {}; } tabs.push(t); }
    if (!tabs.length) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    // the contaminant columns need the blanks and their samples together: one without the other blocks, never a silent plain list
    const check = F.refs(inst, "blanks").length > 0 || F.refs(inst, "samples").length > 0, samples = check ? samplesText(x, inst) : "";
    const blanks = check && samples !== null ? await J().tableOf(x, p, inst, "blanks", 0) : null;
    if (check && !blanks) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const salt = blanks ? "\n" + await J().sha(String(samples)) + "\n" + blanks.key : "";
    const key = await J().sha(spec.key + "\n" + tabs.map(t => t.key).join("\n") + salt), hit = await J().recall(p, key, inst.id), hitDoc = hit && await J().recall(p, key + "-union", inst.id + ".union");
    const keepBoth = async (/** @type {any} */ r) => {
      await F.webMsn.keep(r.name, r.text); await F.webMsn.keep(r.docName, r.doc);
      x.files.set(inst.id, { id: inst.id, name: r.name, text: r.text }); x.files.set(inst.id + ".union", { id: inst.id, name: r.docName, text: r.doc });
    };
    if (hit && hitDoc) { await keepBoth({ ...hit, docName: hitDoc.name, doc: hitDoc.text }); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), all = { ...F.defaults(inst, F.stepOf(x.S.reg, inst), true), ...(inst.params || {}) };
    // blank_fold and blank_tol are the contaminant columns', not the join's (`mzlab_feat::union::join_params`)
    const { blank_fold, blank_tol, ...params } = all;
    return J().detached(x, spec, inst, async () => {
      let made;
      try {
        // the polarity of each table, then its CSV and the document: flowtab decides whether a `polarity` column is written (`union::series_signs`)
        const pols = (await Promise.all(tabs.map(async t => Number(await p.ident("flowtab", "flow_table_polarity", { table: await t.read() }))))).join(",");
        const texts = await Promise.all(tabs.map(async (t, k) => p.ident("flowtab", "flow_series_csv", { table: await t.read(), aligned: !!params.states, pols, k })));
        const got = await rb.rpc({ op: "lr_union", body: JSON.stringify({ tables: tabs.map((t, k) => ({ name: t.name, text: texts[k] })), params }) });
        if (got.dead || got.error) throw got.error || "error.featFailed";
        const doc = await p.ident("flowtab", "flow_union_log", { doc: got.info, names: tabs.map(t => t.name).join("\n"), pols });
        made = { doc, csv: JSON.parse(doc).csv };
        if (blanks) made.csv = await p.ident("interp", "flow_union_flag", { params: JSON.stringify({ blank_fold, blank_tol }), csv: made.csv, table: await blanks.read(), samples: enc(String(samples)) });
      } catch (e) { throw asError(e); }
      const r = { name: inst.id + ".csv", text: made.csv, docName: inst.id + ".union.json", doc: made.doc };
      await keepBoth(r);
      await J().remember(p, key, { name: r.name, text: r.text }); await J().remember(p, key + "-union", { name: r.docName, text: r.doc });
      await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
    });
  };

  F.webUnion = { run, STEPS };
})();
