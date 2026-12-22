// @ts-check
// Flow (hidden): the plan compiler of the Flow button in this browser. `flow_facts` and `flow_auto` of the `flowplan` .wasm (mzlab-flowplan-wasm, a module of its
// own, never in the page engine) are `mzlab_core::flow::auto`, the code `mzlab-cli flow auto --json` runs, so the page and the CLI write the same `flowauto/1` bytes
// (tests/test_flowplan_wasm.py). The files of the module come down in the background at low priority when the page is idle (`warm`), never at start-up and never
// against an action of the user; `plan` loads them if they are not there yet. No DOM.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const BRIDGE = { flowplan: "flowplan/2", flowtp: "flowtp/1" };      // flowtp = the same compiler with the transformation-product chain, used only when a molecule is picked

  /** the three URLs of the module (manifest.json of wasm-feat says the files and their hash) */
  const where = async (/** @type {"flowplan" | "flowtp"} */ name) => {
    // the context of the page is there at once (the Flow tool reads it too); `tpCtx` waits for it if the page is still starting
    const G = /** @type {any} */ (globalThis), c0 = G.QTOOLS && G.QTOOLS.ctx;
    const c = c0 && c0.files && c0.files["feat-worker.js"] ? c0 : await F.tpCtx("feat-worker.js"), u = (/** @type {string} */ p) => new URL("wasm-feat/" + p, c.base).href;
    const man = await (await fetch(u("manifest.json"))).json();
    if (!man[name]) throw Object.assign(new Error("err.flow.plan.module"), { key: "err.flow.plan.module", params: {} });
    return { js: u(man[name].js), wasm: u(man[name].wasm) };
  };

  /** @type {Record<string, Promise<any>>} */ const loading = {};
  const load = (/** @type {"flowplan" | "flowtp"} */ name = "flowplan") => {
    if (!loading[name]) loading[name] = (async () => {
      const w = await where(name);
      const m = await import(/* webpackIgnore: true */ w.js);
      await m.default({ module_or_path: w.wasm });
      if (m.version() !== BRIDGE[name]) throw Object.assign(new Error("err.flow.plan.module"), { key: "err.flow.plan.module", params: {} });
      return m;
    })().catch(e => { delete loading[name]; throw e; });
    return loading[name];
  };

  /** @type {Promise<void> | null} */ let warming = null;
  /** downloads the module in the background at low priority (the browser keeps it in its cache); safe to call again @param {{when?: "idle" | "now"}} [o] */
  const warm = (o = {}) => {
    if (!warming) warming = new Promise(done => {
      const go = async () => {
        try {
          for (const name of /** @type {const} */ (["flowplan", "flowtp"])) {      // one after the other: the second only when the first is down
            const w = await where(name);
            await Promise.all([w.js, w.wasm].map(url => fetch(url, /** @type {any} */ ({ priority: "low" })).then(r => r.arrayBuffer())));
          }
        } catch (_) { warming = null; }      // a later call tries again; the plan itself loads the module when it needs it
        done(undefined);
      };
      const ric = /** @type {any} */ (globalThis).requestIdleCallback;
      if (o.when !== "now" && typeof ric === "function") ric(go); else setTimeout(go, 0);
    });
    return warming;
  };

  /** the facts of one file (`flow_facts`) @param {{name: string, kind: "mzml" | "raw", bytes: number, info: Uint8Array}} f */
  const factsOf = async f => JSON.parse((await load()).flow_facts(f.name, f.kind, f.bytes, f.info));

  /** the batch of the files (`FlowBatch`, the engine of `mzlab-cli flow batch`), from facts already read; the caller frees it (flow-web-batch.js)
   * With `o.tp` (as in `planTp`) the batch runs the plan with the TP chain, from the module `flowtp`; each group then also gives `parent`, the text of its `parent.json`.
   * @param {any[]} facts @param {{preset?: string, libraries?: {name: string, sha256: string, bytes: number}[], sets?: string[], unreadable?: {file: string, detail: string}[], steps: string, tp?: {query: string, candidates?: any[], adduct?: string, max?: number, confirmed?: boolean}}} o */
  const batch = async (facts, o) => {
    const m = await load(o.tp ? "flowtp" : "flowplan"), args = [JSON.stringify(facts), o.preset || "auto", JSON.stringify(o.libraries || []), (o.sets || []).join("\n"), o.steps, JSON.stringify(o.unreadable || [])];
    try { return o.tp ? m.FlowBatch.with_tp(...args, JSON.stringify(o.tp)) : new m.FlowBatch(...args); } catch (e) {
      let j = null; try { j = JSON.parse(String(e)); } catch (_) { /* not JSON */ }
      throw j && j.error_key ? Object.assign(new Error(j.error_key), { key: j.error_key, params: j.params || {} }) : e;
    }
  };

  /**
   * The `flowauto/1` document for the files: `infos` are the `file info` documents (bytes of the JSON) with the name, kind and size of each file.
   * @param {{name: string, kind: "mzml" | "raw", bytes: number, info: Uint8Array}[]} files
   * @param {{preset?: string, libraries?: {name: string, sha256: string, bytes: number}[], sets?: string[], steps: string}} o `steps` = the registry of the page (registry_json)
   * @returns {Promise<string>}
   */
  const plan = async (files, o) => {
    const m = await load(), facts = await Promise.all(files.map(factsOf));
    return m.flow_auto(JSON.stringify(facts), o.preset || "auto", JSON.stringify(o.libraries || []), (o.sets || []).join("\n"), o.steps);
  };

  /**
   * As `plan`, with the TP option (module `flowtp`): `tp` = `{query, candidates: [{id, name, formula, smiles, synonyms}], adduct, max, confirmed}`; the page looks the molecule up and
   * passes the records it found, as `mzlab-cli flow auto --tp` does.
   * @param {{name: string, kind: "mzml" | "raw", bytes: number, info: Uint8Array}[]} files
   * @param {{preset?: string, libraries?: {name: string, sha256: string, bytes: number}[], sets?: string[], steps: string}} o
   * @param {{query: string, candidates?: any[], adduct?: string, max?: number, confirmed?: boolean}} tp
   * @returns {Promise<string>}
   */
  const planTp = async (files, o, tp) => {
    const m = await load("flowtp"), facts = await Promise.all(files.map(factsOf));
    return m.flow_auto_tp(JSON.stringify(facts), o.preset || "auto", JSON.stringify(o.libraries || []), (o.sets || []).join("\n"), o.steps, JSON.stringify(tp));
  };

  F.planWasm = { warm, plan, planTp, facts: factsOf, batch };
  // this file itself comes down when the page is idle: the module follows it, at low priority and also when idle; the app has no wasm-feat/, so it fetches nothing
  if (!/** @type {any} */ (globalThis).MZLAB_DESKTOP) warm();
})();
