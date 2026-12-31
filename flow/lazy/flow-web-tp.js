// @ts-check
// Flow (administrator mode): the steps of the transformation products that run in this browser. `tp.generate` calls the `hr` .wasm of the site in the page (the registry `hypotheses/3` of a parent
// is a few milliseconds of work) with the rules of the campaign (regole_tp_3.json) and, for a SMILES, the structure the `molkit` .wasm gives: the same text as the native `flow run`. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  const STEPS = ["tp.generate", "tp.link", "tp.filter", "tp.position", "tp.network", "tp.review", "tp.pillars", "tp.scheme", "tp.chains", "tp.dig_lr"];
  /** @type {Promise<any> | null} */ let loaded = null;
  const fail = (/** @type {string} */ key, /** @type {any} */ params = {}) => Object.assign(new Error(key), { key, params });

  /** a wasm-bindgen module of the manifest `wasm-feat/manifest.json`, checked against its SHA-256 @param {string} base @param {any} m */
  const open = async (base, m) => {
    const u = (/** @type {string} */ p) => new URL("wasm-feat/" + p, base).href, bytes = await (await fetch(u(m.wasm))).arrayBuffer();
    const hex = [...new Uint8Array(await crypto.subtle.digest("SHA-256", bytes))].map(x => x.toString(16).padStart(2, "0")).join("");
    if (m.sha256 && hex !== m.sha256) throw fail("error.featWasmHash");
    const mod = await import(/* webpackIgnore: true */ u(m.js)); await mod.default({ module_or_path: bytes });
    return mod;
  };

  /** the `proofs` and `molkit` modules and the rules, loaded once */
  const engine = async () => {
    if (loaded) return loaded;
    loaded = (async () => {
      const c = await F.tpCtx("regole_tp_3.json"), man = await (await fetch(new URL("wasm-feat/manifest.json", c.base).href)).json();
      const rules = c.files["regole_tp_3.json"];
      if (!rules || !man.proofs) throw fail("error.featFailed");
      return { hr: await open(c.base, man.proofs), molkit: man.molkit ? await open(c.base, man.molkit) : null, rules: typeof rules === "string" ? new TextEncoder().encode(rules) : rules };
    })().catch(e => { loaded = null; throw e; });
    return loaded;
  };

  /** an error of a .wasm ({error_key, params} as text) as the page's {key, params} @param {any} e */
  const asError = e => { let j = null; try { j = JSON.parse(String(e)); } catch (_) { /* not JSON */ } return j && j.error_key ? fail(j.error_key, j.params || {}) : e; };

  /** the parent the plan holds, as the .wasm reads it: its text and the structure text of its SMILES @param {any} S @param {any} inst */
  const parentOf = async (S, inst) => {
    const ref = (F.refs(inst, "parent")[0] || "").replace(/^file:/, ""), text = F.parentText(S, ref);
    if (!text) throw fail("err.flow.tp.parent", { input: ref });
    const e = await engine(), smiles = JSON.parse(e.hr.tp_parent(text)).smiles;
    return { ...e, text, structure: smiles ? (e.molkit ? e.molkit.analyse(smiles) : (() => { throw fail("error.featFailed"); })()) : "" };
  };

  /** the m/z of the parent ion of the parent the plan holds (`tp.fragscan`): its formula (from the structure when the file gives a SMILES) with its adduct, in the Rust the app and the CLI call @param {any} S @param {any} inst */
  const parentIon = async (S, inst) => {
    const { hr, text, structure } = await parentOf(S, inst), pf = JSON.parse(hr.tp_parent(text)), formula = pf.formula || (structure && JSON.parse(structure).formula) || "";
    if (!formula) throw fail("error.hypo.noParent");
    try { return hr.tp_parent_mz(pf.smiles || "", formula, pf.adduct || "[M+H]+"); } catch (e) { throw asError(e); }
  };

  /** the `.mzfeat` the `port` of `inst` takes from a tp.link of the plan, with the key of that job; null when it is another step or the file is not held @param {any} x @param {any} p @param {any} inst @param {string} port */
  const tableOf = async (x, p, inst, port) => {
    const up = x.inst(String(F.refs(inst, port)[0] || "").split(".")[0]), key = up && step(up) === "tp.link" && x.keys.get(x.jk({ instance: up.id, item: null }));
    const bytes = key && await p.fs.exists(F.liveJobs.DIR + key + ".tp.mzfeat") ? (await F.liveJobs.wholeRead(x, F.liveJobs.job({ instance: inst.id }), p, [F.liveJobs.DIR + key + ".tp.mzfeat"], false))[0] : null;
    return bytes ? { bytes, key } : null;
  };

  /** the ions of the MS2 of the parent in the infusion of a table (`parent_ions` of the Rust crate, the list `raw ms2 parent --ions` reads) @param {any} S @param {any} inst @param {Uint8Array} table @param {number} mz */
  const msnIons = async (S, inst, table, mz) => {
    const { hr } = await parentOf(S, inst);
    try { return hr.tp_msn_ions(table, mz); } catch (e) { throw asError(e); }
  };

  /** the SMILES of the parent of `inst` and whether its ion is positive, for the drawing; an empty text when the parent is a formula @param {any} S @param {any} inst @returns {Promise<{ smiles: string, positive: boolean }>} */
  const parentDrawn = async (S, inst) => {
    const { hr, text } = await parentOf(S, inst), pf = JSON.parse(hr.tp_parent(text));
    return { smiles: pf.smiles || "", positive: !/-$/.test(String(pf.adduct || "[M+H]+")) };
  };

  /** the indexes of the series of the live session `x`, in the order of its items (the centroids of a profile file when the plan centroids) @param {any} x @returns {string[]} */
  const indexPaths = x => x.items.map((/** @type {any} */ it) => x.source(it)).filter(Boolean).map((/** @type {any} */ s) => s.path);

  /** the parameters of a tp.generate the plan leaves unwritten that the indexes decide (polarity, unit mass: `series_estimates` of the proofs .wasm, the rule of `flow run`)
   * @param {any} pool @param {any} inst @param {string[]} paths @returns {Promise<{ name: string, value: any, proof: any }[]>} */
  const estimates = async (pool, inst, paths) => (paths.length ? JSON.parse(await pool.ident("proofs", "series_estimates", { written: Object.keys(inst.params || {}), paths })) : []);

  /** tp.generate: the registry of the hypotheses of the parent the plan holds, under the parameters of the step and the ones the files decide (`est`)
   * @param {any} S @param {any} inst @param {{ name: string, value: any }[]} [est] @returns {Promise<{ name: string, text: string }>} */
  const generate = async (S, inst, est = []) => {
    try {
      const { hr, rules: bundled, text, structure } = await parentOf(S, inst), decided = Object.fromEntries(est.map(e => [e.name, e.value]));
      // a rule file wired to the `rules` port replaces the bundled one, as in `flow run`
      const rref = String(F.refs(inst, "rules")[0] || "").replace(/^file:/, ""), own = rref && S.samplesJson && S.samplesJson[rref];
      if (rref && typeof own !== "string") throw fail("err.flow.input.missing", { input: rref });
      const rules = rref ? new TextEncoder().encode(own) : bundled;
      // the lists of the `imported` input (BioTransformer CSV or imported/1): files of the plan, read as text
      const imported = F.refs(inst, "imported").map((/** @type {string} */ r) => String(r).replace(/^file:/, "")).map((/** @type {string} */ n) => {
        const t = S.samplesJson && S.samplesJson[n];
        if (typeof t !== "string") throw fail("err.flow.input.missing", { input: n });
        return t;
      });
      // the `isotopes` input (one raw-isotopes/1 record): the .wasm takes it as a list, none or one
      const isotopes = F.refs(inst, "isotopes").map((/** @type {string} */ r) => String(r).replace(/^file:/, "")).map((/** @type {string} */ n) => {
        const t = S.samplesJson && S.samplesJson[n];
        if (typeof t !== "string") throw fail("err.flow.input.missing", { input: n });
        return t;
      });
      return { name: inst.id + ".json", text: hr.tp_generate(rules, text, structure, JSON.stringify({ ...F.defaults(inst, F.stepOf(S.reg, inst)), ...decided, ...(inst.params || {}) }), imported, isotopes) };
    } catch (e) { throw asError(e); }
  };

  /** the hypotheses of the tp.generate `gen` of the live session `x` as its job made them @param {any} x @param {any} pool @param {any} gen */
  const generateIn = async (x, pool, gen) => generate(x.S, gen, await estimates(pool, gen, indexPaths(x)));

  /** the inputs of tp.link@2 that are text: the parent with its structure, the samples and the hypotheses (made again by the tp.generate step they come from; a file of hypotheses stays with the computer, null)
   * @param {any} x the live session @param {any} pool @param {any} inst */
  const linkInputs = async (x, pool, inst) => {
    const S = x.S, sref = (F.refs(inst, "samples")[0] || "").replace(/^file:/, ""), samples = S.samplesJson && S.samplesJson[sref];
    if (!samples) throw fail("err.flow.input.missing", { input: sref });
    const href = F.refs(inst, "hypotheses")[0] || "", gen = href.startsWith("file:") ? null : x.inst(href.split(".")[0]);
    if (!gen || String(gen.step).split("@")[0] !== "tp.generate") return null;
    // a rule file wired to the `rules` port is the one the hypotheses were made with, as in `flow run`
    const rref = String(F.refs(inst, "rules")[0] || "").replace(/^file:/, ""), own = rref && S.samplesJson && S.samplesJson[rref];
    if (rref && typeof own !== "string") throw fail("err.flow.input.missing", { input: rref });
    try { const base = await parentOf(S, inst); return { ...base, rules: rref ? new TextEncoder().encode(own) : base.rules, samples, hypotheses: (await generateIn(x, pool, gen)).text }; } catch (e) { throw asError(e); }
  };

  /** the inputs of tp.dig_lr that are text: the parent with its structure and the samples (the table, the peaks and the indexes come from the files of the series) @param {any} S @param {any} inst */
  const digInputs = async (S, inst) => {
    const sref = (F.refs(inst, "samples")[0] || "").replace(/^file:/, ""), samples = S.samplesJson && S.samplesJson[sref];
    if (!samples) throw fail("err.flow.input.missing", { input: sref });
    try { return { ...await parentOf(S, inst), samples }; } catch (e) { throw asError(e); }
  };

  const step = (/** @type {any} */ i) => String(i && i.step).split("@")[0];

  /** the `.tp.mzfeat` of the tp.link job an input points to (null when it is not a tp.link of this plan or not made yet) @param {any} c the context of the executor @param {any} inst @param {string} port */
  const tpFile = async (c, inst, port) => {
    const up = c.x.inst(String(F.refs(inst, port)[0] || "").split(".")[0]), key = up && step(up) === "tp.link" && c.x.keys.get(c.x.jk({ instance: up.id, item: null }));
    // read whole only when it fits the step's memory (flow-live-jobs.js `wholeRead`; the job is not started yet)
    return key && await c.p.fs.exists(c.dir + key + ".tp.mzfeat") ? (await F.liveJobs.wholeRead(c.x, F.liveJobs.job({ instance: inst.id }), c.p, [c.dir + key + ".tp.mzfeat"], false))[0] : null;
  };

  /** the text a tp.filter, tp.position, tp.network, tp.review, tp.pillars or tp.scheme job asks of the pool (the same Rust as `flow run`): its name and text (and its sibling reports, `bundle`), or null when an input
   * stays with the computer * @param {{ x: any, p: any, dir: string }} c @param {any} inst */
  const post = async (c, inst) => {
    const S = c.x.S, kind = step(inst);
    if (kind === "tp.chains") return chains(c, inst);
    const tp = await tpFile(c, inst, "tp");
    if (!tp) return null;
    const params = JSON.stringify({ ...F.defaults(inst, F.stepOf(S.reg, inst)), ...(inst.params || {}) }), m = /** @type {any} */ ({ kind: kind.slice(3), tp, params });
    try {
      if (kind === "tp.filter") {
        const href = F.refs(inst, "hypotheses")[0] || "", gen = href.startsWith("file:") ? null : c.x.inst(href.split(".")[0]);
        if (!gen || step(gen) !== "tp.generate") return null;
        m.hypotheses = (await generateIn(c.x, c.p, gen)).text;
      } else if (kind === "tp.review") {
        const dref = (F.refs(inst, "decisions")[0] || "").replace(/^file:/, "");
        m.decisions = S.samplesJson && S.samplesJson[dref];
        if (!m.decisions) throw fail("err.flow.input.missing", { input: dref });
      } else if (kind === "tp.position") {
        const { hr, text, structure } = await parentOf(S, inst), pf = JSON.parse(hr.tp_parent(text));
        m.smiles = pf.smiles; m.formula = pf.formula || (structure && JSON.parse(structure).formula) || "";
      } else if (kind === "tp.pillars") {
        // `flow_tp_pillars` of the `flowtab` .wasm; the name is the one `flow run` reads: the file tp.link wrote
        const sref = (F.refs(inst, "samples")[0] || "").replace(/^file:/, ""), samples = sref ? S.samplesJson && S.samplesJson[sref] : "";
        if (samples === undefined || samples === null) return null;
        const rules = G.QTOOLS.ctx.files["regole_tp_3.json"], up = String(F.refs(inst, "tp")[0] || "").split(".")[0];
        const enc = (/** @type {any} */ t) => typeof t === "string" ? new TextEncoder().encode(t) : t;
        return { name: inst.id + ".json", text: await c.p.ident("flowtab", "flow_tp_pillars", { params, name: up + ".mzfeat", tp, samples: enc(samples), rules: enc(rules) }) };
      } else if (kind === "tp.scheme") {
        // `flow_tp_scheme` of the `flowtab` .wasm; the network, the levels and the parent are texts of earlier steps or files of the plan, asked for only when wired
        const enc = (/** @type {any} */ t) => typeof t === "string" ? new TextEncoder().encode(t) : t, given = /** @type {Record<string, any>} */ ({});
        for (const port of ["network", "levels"]) {
          const t = F.refs(inst, port).length ? await F.webIdent.textOf(c.x, c.p, inst, port) : { text: "" };
          if (!t) return null;
          given[port] = enc(t.text);
        }
        // with the parent file in the plan, the structure of its SMILES (the groups it has decide the reactions from the parent)
        const structure = F.refs(inst, "parent").length ? (await parentOf(S, inst)).structure : "";
        const r = JSON.parse(await c.p.ident("flowtab", "flow_tp_scheme", { params, tp, ...given, rules: enc(G.QTOOLS.ctx.files["regole_tp_3.json"]), structure: enc(structure) }));
        // the evidence with the `structure` of each row: the `molkit` .wasm holds the structure graph the `flowtab` one lacks (`flow run` writes the same bytes)
        const evidence = await c.p.ident("molkit", "flow_tp_evidence", { tp: new Uint8Array(tp) });
        return { name: inst.id + ".csv", text: r.csv, bundle: { figure: r.svg, evidence } };
      } else {
        const same = F.refs(inst, "table")[0] === F.refs(inst, "tp")[0], sref = (F.refs(inst, "samples")[0] || "").replace(/^file:/, "");
        m.table = same ? tp : await tpFile(c, inst, "table");
        if (!m.table) return null;
        const pr = JSON.parse(params); m.ppm = pr.ppm ?? 10; m.minFragments = pr.min_fragments ?? 0;
        m.samples = (sref && S.samplesJson && S.samplesJson[sref]) || "";
        const rules = G.QTOOLS.ctx.files["regole_tp_3.json"];
        m.rules = typeof rules === "string" ? new TextEncoder().encode(rules) : rules;
      }
      return { name: inst.id + ".json", text: await c.p.tpPost(m) };
    } catch (e) { throw asError(e); }
  };

  /** tp.chains: the table of the products of a polymer, from the texts of tp.generate, features.union and quant.targets (`flow_tp_chains` of the `flowtab` .wasm); null when one
   * is not here @param {{ x: any, p: any }} c @param {any} inst */
  const chains = async (c, inst) => {
    const given = /** @type {Record<string, any>} */ ({ params: JSON.stringify({ ...F.defaults(inst, F.stepOf(c.x.S.reg, inst)), ...(inst.params || {}) }) });
    for (const port of ["hypotheses", "union", "areas"]) {
      const t = await F.webIdent.textOf(c.x, c.p, inst, port);
      if (!t) return null;
      given[port] = new TextEncoder().encode(t.text);
    }
    try {
      const r = JSON.parse(await c.p.ident("flowtab", "flow_tp_chains", given));
      return { name: inst.id + ".csv", text: r.csv, bundle: { chains: r.json } };
    } catch (e) { throw asError(e); }
  };

  /** the other outputs of the steps that have more than one */
  const parts = /** @type {Record<string, string[]>} */ ({ "tp.scheme": ["figure", "evidence"], "tp.chains": ["chains"] });

  /** Rebuild names for the requesting step even when another step populated the cache. */
  const siblings = (/** @type {any} */ inst, /** @type {any} */ bundle) => step(inst) === "tp.chains"
    ? [{ port: "chains", name: inst.id + ".json", text: bundle.chains }]
    : [{ port: "figure", name: inst.id + ".svg", text: bundle.figure }, { port: "evidence", name: inst.id + ".json", text: bundle.evidence }];

  F.webTp = { STEPS, parts, siblings, generate, estimates, indexPaths, linkInputs, digInputs, post, parentIon, parentDrawn, tableOf, msnIons };
})();
