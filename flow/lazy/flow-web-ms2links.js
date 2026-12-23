// @ts-check
// Flow (administrator mode): features.ms2_link in this browser. The MS2 of the DDA and dedicated MS2 files linked to the rows of the table is `ms2_link` of the `hr` .wasm, one call
// to the pool that reads the .mzidx of the files from OPFS: the Rust function is the one `flow run` calls, so the ms2links/1 text is the same bytes. The decisions (manual links and unlinks,
// `spectrum link` of the CLI) are a file of the plan (its text in S.samplesJson). The result is kept like the other texts, under the key of the job. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const STEPS = ["features.ms2_link"];
  const J = () => F.liveJobs, kit = () => F.runners.web.kit;
  const enc = (/** @type {string} */ s) => new TextEncoder().encode(s);
  const base = (/** @type {any} */ inst) => String(inst.step).split("@")[0];
  /** an error of a .wasm ({error_key, params} as text) as the page's {key, params} @param {any} e */
  const asError = e => { let j = null; try { j = JSON.parse(String(e)); } catch (_) { /* not JSON */ } return j && j.error_key ? Object.assign(new Error(j.error_key), { key: j.error_key, params: j.params || {} }) : e; };

  /** the text of the decisions file of the plan (null when not wired or not held) @param {any} x @param {any} inst */
  const decisionsText = (x, inst) => {
    const ref = String(F.refs(inst, "decisions")[0] || "");
    if (!ref.startsWith("file:")) return null;
    const t = x.S.samplesJson && x.S.samplesJson[ref.slice(5)];
    return typeof t === "string" ? t : null;
  };

  /** the indexes of the `index` port, in the order of the items, with the name each is reported under @param {any} x @param {any} inst */
  const indexFiles = (x, inst) => {
    const ids = F.refs(inst, "index").map((/** @type {any} */ r) => String(r)).filter((/** @type {string} */ r) => !r.startsWith("file:")).map((/** @type {string} */ r) => r.split(".")[0]);
    if (!ids.length || ids.some((/** @type {string} */ id) => { const up = x.inst(id); return !up || base(up) !== "index.mzidx"; })) return [];
    return x.items.map((/** @type {any} */ it) => ({ name: it.input, src: x.source(it) })).filter((/** @type {any} */ f) => f.src);
  };

  /** features.ms2_link @param {any} x @param {any} spec @param {any} inst */
  const run = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), files = indexFiles(x, inst);
    const up = x.inst(String(F.refs(inst, "table")[0] || "").split(".")[0]), key = up && ["features.align", "features.gapfill"].includes(base(up)) ? x.tableKey(up) : null;
    const wired = F.refs(inst, "decisions").length > 0, dec = decisionsText(x, inst);
    if (!files.length || files.length !== x.items.length || !key || (wired && dec === null) || !await J().has(p, J().DIR + key + ".mzfeat")) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const memo = await J().sha(spec.key + "\n" + key + "\n" + await J().sha(dec || "")), hit = await J().recall(p, memo, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now();
    return J().detached(x, spec, inst, async () => {
      const params = JSON.stringify({ ...F.defaults(inst, F.stepOf(x.S.reg, inst), true), ...(inst.params || {}) });
      let out;
      try {
        out = await p.ident("proofs", "ms2_link", { paths: files.map((/** @type {any} */ f) => f.src.path), names: JSON.stringify(files.map((/** @type {any} */ f) => f.name)), table: await p.fs.read(J().DIR + key + ".mzfeat"), decisions: dec === null ? null : enc(dec), params }, true);
      } catch (e) { throw asError(e); }
      const r = { name: inst.id + ".json", text: out.text };
      await F.webMsn.keep(r.name, r.text); await J().remember(p, memo, r);
      x.files.set(inst.id, { id: inst.id, ...r });
      await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
    });
  };

  F.webMs2Links = { run, STEPS };
})();
