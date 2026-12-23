// @ts-check
// Flow (administrator mode): the functions of the MSn steps (spectra.msn_graph, msn.library_export, msn.table_export, and spectra.match with the `tree` algorithm). The infusion is the file the plan names that is open in the Data tab;
// the graph, the library and the tables come from the routes of the engine of the page (`api/msn_grafo`, `api/msn_grafo/export`: the .wasm msngrafo, the same functions as `mzlab-cli msn-graph`
// and `msn lib export`; the library search posts the library of the user, the one the Fragmentation graph card keeps, to `api/msnlib/search`), so the bytes are the ones of the command. Reports the same events as flow-web-run.js, keeps each result in OPFS (mzlab/flow/) and resolves with the texts. Docs: docs/agenti/flow-web.md.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const STEPS = ["spectra.msn_graph", "msn.library_export", "msn.table_export", "spectra.match"], DIR = "mzlab/flow/";
  // the library the Fragmentation graph card keeps in OPFS (msn-lib/1), and the defaults of spectra.match that the command applies
  const LIB_FILE = "msnlib.json", MATCH = { precursor_ppm: 10, tol_da: 0.02, top_n: 5, min_evidence: 3 };
  // the default of `adduct` of spectra.msn_graph: a plan does not write a parameter left at its default (the descriptor and this line are compared by tests/test_flow_msn_root.py)
  const ADDUCT = "[M+H]+";
  const base = (/** @type {any} */ inst) => String(inst.step).split("@")[0];
  const fail = (/** @type {string} */ key, params = {}) => Object.assign(new Error(key), { key, params });
  /** @param {any} o @param {any} ev */
  const emit = (o, ev) => { if (o.onEvent) o.onEvent(ev); document.dispatchEvent(new CustomEvent("flow:web-step", { detail: ev })); };

  // step parameter (spectra.msn_graph@2) → query key of the route. The numbers of an option that is off go only with it, as in the command
  const ALWAYS = { ppm_formula: "ppm_formula", low_mz: "low_mz", wide_ppm: "low_ppm", min_evidence: "min_evidence" };
  const OPTIONS = /** @type {[string, string[]][]} */ ([["rules", ["cutoff_q", "loss_tol_mda"]], ["interpret", ["loss_ppm"]], ["breaks", ["h_max", "max_bonds", "struct_ppm"]]]);
  // keys that add evidence to the text of the graph: the search and the library file read none of them, so they are not computed twice
  const EVIDENCE = [...OPTIONS.flatMap(([on, with_]) => [on, ...with_]), "structures", "smiles", "molfile"];

  /** the formulas chosen by hand (`pick`: MZ=ION pairs) as the route reads them; a pair the command refuses is refused here too @param {string} pairs @param {string} instance */
  const choices = (pairs, instance) => pairs.split(",").map(s => {
    const at = s.indexOf("="), mz = s.slice(0, Math.max(at, 0)).trim();
    if (!mz || !Number.isFinite(Number(mz))) throw fail("err.flow.param.type", { instance, param: "pick", detail: s });
    return { mz: Number(mz), formula: s.slice(at + 1).trim() };
  });

  /** the query of the graph of `inst` for the file number `k`: every parameter of the step under the names of the route (tests/test_flow_msn_params.py fails for one left out) @param {any} inst @param {number} k */
  const graphQuery = (inst, k) => {
    const p = inst.params || {}, q = new URLSearchParams({ k: String(k) });
    // texts go as written: a molfile starts with an empty line, and the graph writes the structure back
    const text = (/** @type {string} */ n) => (typeof p[n] === "string" ? p[n] : "");
    const num = (/** @type {string} */ n, key = n) => { if (typeof p[n] === "number") q.set(key, String(p[n])); };
    const adduct = p.adduct === undefined ? ADDUCT : text("adduct");
    if (text("formula").trim()) {
      q.set("formula", text("formula"));
      // the engine completes a neutral formula with it and leaves an ion alone (msngraph::with_adduct, the rule of the command line)
      if (adduct.trim()) q.set("adduct", adduct);
    } else if (text("molecule")) throw fail("err.flow.msn.molecule");
    for (const n of ["smiles", "molfile", "activation"]) if (text(n)) q.set(n, text(n));
    for (const [n, key] of Object.entries(ALWAYS)) num(n, key);
    if (p.isotopes === true) q.set("isotopes", "1");
    if (text("pick")) q.set("choices", JSON.stringify(choices(text("pick"), inst.id)));
    for (const [on, with_] of OPTIONS) if (p[on] === true) { q.set(on, "1"); for (const n of with_) num(n); }
    if (text("structures")) { q.set("structures", text("structures")); num("struct_ppm"); }
    return q;
  };

  /** the query of the graph a step of `plan` reads: the one its port `graph` names, else the first of the plan (none: the graph with the defaults) @param {any} plan @param {any} inst @param {number} k */
  const sourceQuery = (plan, inst, k) => {
    const graphs = plan.steps.filter((/** @type {any} */ i) => base(i) === "spectra.msn_graph"), from = String((inst.in || {}).graph || "").split(".")[0];
    return graphQuery(graphs.find((/** @type {any} */ i) => i.id === from) || graphs[0] || { params: {} }, k);
  };

  /** the text an engine route answers; an error answer becomes {key, params}, a refusal of the memory the message to use the desktop app @param {string} url */
  const ask = async url => {
    let t;
    try { t = await (await fetch(url)).text(); } catch (_) { throw fail("error.engineFallback"); }
    if (/^\s*\{\s*"error/.test(t)) {
      let j = /** @type {any} */ ({});
      try { j = JSON.parse(t); } catch (_) { /* not JSON: shown as it is */ }
      const key = j.error_key || "err.flow.run";
      throw /memory/i.test(key) ? fail("err.flow.msn.desktop") : fail(key, j.params || {});
    }
    return t;
  };

  /** the library of the user (msn-lib/1), "" when there is none yet */
  const library = async () => {
    try { return await (await (await (await navigator.storage.getDirectory()).getFileHandle(LIB_FILE)).getFile()).text(); } catch (_) { return ""; }
  };

  /** the candidates (msn-search/1) of the library for the graph of `q`, with the options of the step; `phase` hears the part of the job done once the library is read @param {URLSearchParams} q @param {any} p @param {((frac: number) => void) | undefined} [phase] */
  const search = async (q, p, phase) => {
    const lib = await library();
    if (!lib) throw fail("err.flow.msn.library");
    phase?.(0.2);
    const body = /** @type {Record<string, any>} */ ({ library: lib });
    for (const [n, v] of q) if (!EVIDENCE.includes(n)) body[n] = n === "k" ? Number(v) : v;
    const o = (/** @type {string} */ n) => (typeof p[n] === "number" ? p[n] : /** @type {Record<string, number>} */ (MATCH)[n]);
    Object.assign(body, { precursor_ppm: o("precursor_ppm"), tol_mz: o("tol_da"), top: o("top_n"), min_evidence: o("min_evidence") });
    let t;
    try { t = await (await fetch("api/msnlib/search", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) })).text(); } catch (_) { throw fail("error.engineFallback"); }
    if (/^\s*\{\s*"error/.test(t)) { const j = JSON.parse(t), key = j.error_key || "err.flow.run"; throw /memory/i.test(key) ? fail("err.flow.msn.desktop") : fail(key, j.params || {}); }
    return t;
  };

  /** keeps `text` in OPFS as mzlab/flow/<name> @param {string} name @param {string} text */
  const keep = async (name, text) => {
    try {
      let d = await navigator.storage.getDirectory();
      for (const s of DIR.split("/").filter(Boolean)) d = await d.getDirectoryHandle(s, { create: true });
      const w = await (await d.getFileHandle(name, { create: true })).createWritable();
      await w.write(text); await w.close();
    } catch (_) { /* the result is still given to the page */ }
  };

  /** the infusion of S: the position in Data of the file the plan names first @param {any} S */
  const infusion = S => {
    const names = F.runPlanFromData(S).names, open = typeof E !== "undefined" && Array.isArray(E.files) ? E.files : [];
    const k = names.length ? open.findIndex((/** @type {any} */ f) => f && !f.gone && !f._pre && String(f.file).split("#")[0] === names[0]) : -1;
    if (k < 0) throw fail("err.flow.msn.open", { input: names[0] || "" });
    return k;
  };

  /** one MSn step: its text, kept in OPFS as `name`; `st` = { plan, k }; `st.phase(frac)` hears the real stages of the job (library read 0.2, engine answered 0.8; the engine call itself reports nothing) @param {any} inst @param {{ plan: any, k: number, phase?: (frac: number) => void }} st */
  const one = async (inst, st) => {
    const id = base(inst), p = inst.params || {}, k = st.k, plan = st.plan;
    let name, text;
    if (id === "spectra.msn_graph") {
      // the command writes the graph followed by a newline
      name = inst.id + ".json"; text = (await ask("api/msn_grafo?" + graphQuery(inst, k))) + "\n";
      st.phase?.(0.8);
      const j = JSON.parse(text);
      if (!Array.isArray(j.nodes) || !j.nodes.length) throw fail("err.flow.msn.empty");
    } else if (id === "spectra.match") {
      name = inst.id + ".json"; text = await search(sourceQuery(plan, inst, k), p, st.phase);
      st.phase?.(0.8);
    } else {
      // the table has columns for the losses and the bond breaks (`interpret`, `breaks`), the library file has not
      const q = sourceQuery(plan, inst, k);
      for (const n of id === "msn.library_export" ? EVIDENCE : ["structures"]) q.delete(n);
      if (p.clean === true) q.set("clean", "1");
      if (id === "msn.library_export") {
        q.set("library", "1"); q.set("schema", p.format === "massbank" ? "massbank" : "msp");
        if (p.levels === "ms2") q.set("levels", "ms2");
        if (p.annotate === false) q.set("annotate", "0");
        if (typeof p.id === "string" && p.id) q.set("id", p.id);
        name = inst.id + (p.format === "massbank" ? ".txt" : ".msp");
      } else { q.set("view", p.view || "modifications"); name = inst.id + ".csv"; }
      text = await ask("api/msn_grafo/export?" + q);
      st.phase?.(0.8);
    }
    await keep(name, text);
    return { name, text };
  };

  /** runs the MSn steps of S in order, outside the scheduler: the reference the tests compare the live session with; resolves with { steps, files: [{ id, name, text }] } @param {any} S @param {{ onEvent?: (e: any) => void }} [opts] */
  const run = async (S, opts = {}) => {
    const o = opts, plan = S.plan, st = { plan, k: infusion(S) };
    const steps = /** @type {string[]} */ ([]), files = /** @type {{ id: string, name: string, text: string }[]} */ ([]);
    for (const inst of plan.steps) emit(o, { passo: inst.id, stato: "waiting", via: "browser", parte: 0, di: 0, mb: null, modo: null });
    for (const inst of plan.steps) {
      const ev = { passo: inst.id, via: "browser", parte: 1, di: 1, mb: null, modo: null };
      emit(o, { ...ev, stato: "running" });
      try {
        const r = await one(inst, st);
        files.push({ id: inst.id, ...r });
        emit(o, { ...ev, stato: "done" });
      } catch (e) { emit(o, { ...ev, stato: "error" }); throw e; }
      steps.push(inst.id);
    }
    return { steps, table: null, files, llm: S.llmRef || null };
  };

  F.webMsn = { run, one, graphQuery, sourceQuery, infusion, library, keep, STEPS };
})();
