// @ts-check
// Flow (administrator mode): export.annotations in this browser. The CSV is `flow_export_annot` of the `flowtab` .wasm (module loaded here only, when this step runs): `mzlab_feat::flow_export_annot::export_text_packed`,
// the text `flow run` writes through the same core, so the bytes are the same. The table is the alignment (or gap filling) of the same plan, kept in OPFS; the candidates, screen, formulas and annot files are results of
// this plan made in this page (or files of the plan), packed with their names so that `source_file` is the one `flow run` writes. The text is kept like the other results, under the key of the job. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const STEPS = ["export.annotations"];
  const J = () => F.liveJobs, kit = () => F.runners.web.kit;
  const base = (/** @type {any} */ inst) => String(inst.step).split("@")[0];
  /** an error of a .wasm ({error_key, params} as text) as the page's {key, params} @param {any} e */
  const asError = e => { let j = null; try { j = JSON.parse(String(e)); } catch (_) { /* not JSON */ } return j && j.error_key ? Object.assign(new Error(j.error_key), { key: j.error_key, params: j.params || {} }) : e; };
  const PORTS = ["candidates", "screen", "formulas", "annot"];

  /** export.annotations @param {any} x @param {any} spec @param {any} inst */
  const run = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool();
    const up0 = x.inst(String(F.refs(inst, "table")[0] || "").split(".")[0]), isTable = !!up0 && ["features.align", "features.gapfill"].includes(base(up0));
    const alKey = isTable ? x.tableKey(up0) : null;
    const files = await J().portTexts(x, p, inst, PORTS);
    if (!alKey || !files || !await J().has(p, J().DIR + alKey + ".mzfeat")) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const parts = [];
    for (const f of files) parts.push(f.port + "\n" + f.name + "\n" + await J().sha(f.text));
    const key = await J().sha(spec.key + "\n" + parts.join("\n") + "\n" + alKey), hit = await J().recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = JSON.stringify({ ...F.defaults(inst, F.stepOf(x.S.reg, inst), true), ...(inst.params || {}) });
    return J().detached(x, spec, inst, async () => {
      const { manifest, blob } = J().pack(files);
      let text;
      try { text = await p.ident("flowtab", "flow_export_annot", { params, table: await p.fs.read(J().DIR + alKey + ".mzfeat"), manifest, blob }); } catch (e) { throw asError(e); }
      const r = { name: inst.id + ".csv", text };
      await F.webMsn.keep(r.name, r.text); await J().remember(p, key, r);
      x.files.set(inst.id, { id: inst.id, ...r });
      await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
    });
  };

  F.webExportAnnot = { run, STEPS };
})();
