// @ts-check
// Flow (administrator mode): export.fbmn_bundle in this browser. The three files GNPS feature-based molecular networking takes are `flow_fbmn` of the `flowtab` .wasm (module loaded here only, when this step
// runs): `mzlab_feat::flow_fbmn::bundle_json`, the function `flow run` calls through `bundle`, so the bytes are the same. The table is the alignment (or gap filling) of the same plan, kept in OPFS; the MGF is the
// result of spectra.ms2 and the ionnet/1 text the result of features.group (optional), both made in this page or files of the plan. The quantification table is the result of the job; the MGF and the pairs are
// kept as `<id>.mgf` and `<id>.pairs`, the way tp.link keeps its second output. The warnings go to the card and the record. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const STEPS = ["export.fbmn_bundle"];
  const J = () => F.liveJobs, kit = () => F.runners.web.kit;
  const enc = (/** @type {string} */ s) => new TextEncoder().encode(s);
  const base = (/** @type {any} */ inst) => String(inst.step).split("@")[0];
  /** an error of a .wasm ({error_key, params} as text) as the page's {key, params} @param {any} e */
  const asError = e => { let j = null; try { j = JSON.parse(String(e)); } catch (_) { /* not JSON */ } return j && j.error_key ? Object.assign(new Error(j.error_key), { key: j.error_key, params: j.params || {} }) : e; };
  /** the words of the warnings on the card @param {any} x @param {any} inst @param {string[] | undefined} w */
  const note = (x, inst, w) => { if (w && w.length) x.notes.set(inst.id, w.map(k => F.message({ key: k, params: {} })).join(" ")); else x.notes.delete(inst.id); };
  /** the three results of a job under their names @param {any} x @param {any} inst @param {any} r */
  const keep = async (x, inst, r) => {
    const files = [[inst.id, inst.id + ".fbmn.quant.csv", r.quant], [inst.id + ".mgf", inst.id + ".fbmn.mgf", r.mgf], [inst.id + ".pairs", inst.id + ".fbmn.pairs.csv", r.pairs]];
    for (const [id, name, text] of files) { x.files.set(id, { id: inst.id, name, text }); await F.webMsn.keep(name, text); }
  };

  /** export.fbmn_bundle @param {any} x @param {any} spec @param {any} inst */
  const run = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool();
    const up0 = x.inst(String(F.refs(inst, "table")[0] || "").split(".")[0]), isTable = !!up0 && ["features.align", "features.gapfill"].includes(base(up0));
    const alKey = isTable ? x.tableKey(up0) : null;
    const mgf = await F.webIdent.textOf(x, p, inst, "spectra"), wired = F.refs(inst, "groups").length > 0, groups = wired ? await F.webIdent.textOf(x, p, inst, "groups") : null;
    if (!alKey || !mgf || (wired && !groups) || !await J().has(p, J().DIR + alKey + ".mzfeat")) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const key = await J().sha(spec.key + "\n" + await J().sha(mgf.text) + "\n" + (groups ? await J().sha(groups.text) : "") + "\n" + alKey), hit = await J().recall(p, key, inst.id);
    if (hit && hit.bundle) { await keep(x, inst, hit.bundle); note(x, inst, hit.warnings); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now();
    return J().detached(x, spec, inst, async () => {
      let out;
      try { out = await p.ident("flowtab", "flow_fbmn", { table: (await J().wholeRead(x, spec, p, [J().DIR + alKey + ".mzfeat"], true, mgf.text.length + (groups ? groups.text.length : 0)))[0], mgf: enc(mgf.text), groups: groups ? enc(groups.text) : null }); } catch (e) { throw asError(e); }
      const b = JSON.parse(out.text || out), warnings = b.warnings || [];
      await J().remember(p, key, { name: inst.id + ".fbmn.quant.csv", text: b.quant, bundle: b, warnings });
      await keep(x, inst, b); note(x, inst, warnings);
      await x.call("finished", { job: j, result: warnings.length ? { ms: performance.now() - t0, warnings } : { ms: performance.now() - t0 } });
    });
  };

  F.webFbmn = { run, STEPS };
})();
