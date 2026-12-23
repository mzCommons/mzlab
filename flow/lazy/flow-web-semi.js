// @ts-check
// Flow (administrator mode): quant.semi_estimate in this browser. The estimates are `flow_semi` of the `flowtab` .wasm (module loaded here only, when this step runs):
// `mzlab_feat::flow_semi::estimate_json`, the function `flow run` calls through `estimate`, so the bytes are the same. The table is the alignment (or gap filling) of the same plan,
// kept in OPFS; the standards are the CSV of a file of the plan or of another step. The result of the job is the CSV; the model (semiquant/1) is kept as `<id>.model`, the way
// tp.link keeps its second output. The warnings go to the card and the record. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const STEPS = ["quant.semi_estimate"];
  const J = () => F.liveJobs, kit = () => F.runners.web.kit;
  const enc = (/** @type {string} */ s) => new TextEncoder().encode(s);
    /** an error of a .wasm ({error_key, params} as text) as the page's {key, params} @param {any} e */
  const asError = e => { let j = null; try { j = JSON.parse(String(e)); } catch (_) { /* not JSON */ } return j && j.error_key ? Object.assign(new Error(j.error_key), { key: j.error_key, params: j.params || {} }) : e; };
  /** the words of the warnings on the card @param {any} x @param {any} inst @param {string[] | undefined} w */
  const note = (x, inst, w) => { if (w && w.length) x.notes.set(inst.id, w.map(k => F.message({ key: k, params: {} })).join(" ")); else x.notes.delete(inst.id); };
  /** the two results of a job under their names @param {any} x @param {any} inst @param {any} r */
  const keep = async (x, inst, r) => {
    const files = [[inst.id, inst.id + ".semi.csv", r.csv], [inst.id + ".model", inst.id + ".semi.json", r.model]];
    for (const [id, name, text] of files) { x.files.set(id, { id: inst.id, name, text }); await F.webMsn.keep(name, text); }
  };

  /** quant.semi_estimate @param {any} x @param {any} spec @param {any} inst */
  const run = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), tab = await J().tableOf(x, p, inst, "table");
    const stds = await F.webIdent.textOf(x, p, inst, "standards");
    if (!tab || !stds) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const own = inst.params && inst.params.unit, unit = String(own !== undefined && own !== null ? own : F.defaults(inst, F.stepOf(x.S.reg, inst), true).unit || ""), params = JSON.stringify({ unit });
    const key = await J().sha(spec.key + "\n" + await J().sha(stds.text) + "\n" + params + "\n" + tab.key), hit = await J().recall(p, key, inst.id);
    if (hit && hit.bundle) { await keep(x, inst, hit.bundle); note(x, inst, hit.warnings); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now();
    return J().detached(x, spec, inst, async () => {
      let out;
      try { await J().wholeRead(x, spec, p, [J().DIR + tab.key.split("\n")[0] + ".mzfeat"], true, stds.text.length); out = await p.ident("flowtab", "flow_semi", { table: await tab.read(), standards: enc(stds.text), params }); } catch (e) { throw asError(e); }
      const b = JSON.parse(out.text || out), warnings = b.warnings || [];
      await J().remember(p, key, { name: inst.id + ".semi.csv", text: b.csv, bundle: b, warnings });
      await keep(x, inst, b); note(x, inst, warnings);
      await x.call("finished", { job: j, result: warnings.length ? { ms: performance.now() - t0, warnings } : { ms: performance.now() - t0 } });
    });
  };

  F.webSemi = { run, STEPS };
})();
