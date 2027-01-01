// @ts-check
// Flow (administrator mode): chrom.transitions in this browser. The mzML files of the plan open in Data are read in blocks by `flow_transitions` of the `flowtab` .wasm (`transitions_packed`,
// the text `flow run` writes), so the CSV is the same bytes. A vendor file open in Data (a Thermo .raw, a SCIEX .wiff) is first written as the mzML of `file convert`, read, and that copy removed: the
// table is the one `flow run` makes from that mzML. Each mzML is read within the safe budget of the page; a refusal (phase `read`)
// that fits in the high budget waits for the user's yes (`holdRead`). The text is kept like the other results, under the key of the job. features.mrm reads the same files with `flow_mrm` of `flowtab` and
// keeps its `.mzfeat` in OPFS under the key of the job, the way an alignment is (`x.tableKey`), so the steps that read a table find it. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  const STEPS = ["chrom.transitions", "features.mrm"];
  /** the most mzML bytes the page reads into memory for one run of a step; more stays with the computer */
  const MAX_MZML = 128 * 1024 * 1024;
  const J = () => F.liveJobs, kit = () => F.runners.web.kit;
  /** an error of a .wasm ({error_key, params} as text, or the `json` of a conversion) as the page's {key, params} @param {any} e */
  const asError = e => { let j = e && e.json || null; try { j = j || JSON.parse(String(e)); } catch (_) { /* not JSON */ } return j && j.error_key ? Object.assign(new Error(j.error_key), { key: j.error_key, params: j.params || {} }) : e; };

  /** the mzML files of the port `source`, open in Data, with their manifest; null when one is not there or they are too much for this page @param {any} inst */
  const sources = inst => {
    const names = F.refs(inst, "source").map(String), blobOf = G.MZLAB_RUST && G.MZLAB_RUST.blobOf;
    const blobs = blobOf && names.length && names.every((/** @type {string} */ r) => r.startsWith("file:")) ? names.map((/** @type {string} */ r) => blobOf(F.inData(r.slice(5)))) : [];
    if (!blobs.length || blobs.some((/** @type {any} */ b) => !b) || blobs.reduce((/** @type {number} */ n, /** @type {any} */ b) => n + b.size, 0) > MAX_MZML) return null;
    // the files go to the worker as Blobs and are read there by blocks, after the estimate: nothing is packed or copied here
    return { blobs, names: names.map((/** @type {string} */ r) => r.slice(5)) };
  };
  /** the SHA-256 the sample list gives the file `name` open in Data, empty when it has none @param {string} name */
  const shaOf = name => (typeof E !== "undefined" && Array.isArray(E.files) ? E.files.find((/** @type {any} */ f) => f && !f.gone && String(f.file).split("#")[0] === name)?.sha256 : "") || "";
  /** `read({ blobs, manifest })` over the files of `src`, a vendor one as its mzML; the copies written for it go when it ends, also on an error. The manifest of a vendor file names the dataset of its sample list
   * (`sha256`), so the table records that one and not the temporary mzML @param {{ blobs: any[], names: string[] }} src @param {(s: any) => Promise<any>} read */
  const withMzml = async (src, read) => {
    const rb = G.MZLAB_RUST, blobs = [], made = [], shas = /** @type {string[]} */ ([]);
    try {
      for (const [k, name] of src.names.entries()) {
        let b = src.blobs[k];
        const held = F.inData(name);      // the plan names a one-sample vendor file as the disk does, Data as its mzML
        if (rb.isNative && rb.isNative(held)) { shas[k] = shaOf(held); b = await rb.nativeToMzml(held, b.size); made.push(b); }
        blobs.push(b);
      }
      return await read({ blobs, manifest: JSON.stringify(blobs.map((b, k) => ({ name: src.names[k], len: b.size, ...(shas[k] ? { sha256: shas[k] } : {}) }))) });
    } finally { for (const b of made) await rb.nativeDrop(b); }
  };
  /** the parameters of the instance over the defaults of its step @param {any} x @param {any} inst */
  const paramsOf = (x, inst) => ({ ...F.defaults(inst, F.stepOf(x.S.reg, inst), true), ...(inst.params || {}) });

  /** chrom.transitions @param {any} x @param {any} spec @param {any} inst */
  const run = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), key = await J().sha(spec.key), hit = await J().recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    const src = sources(inst);
    if (!src) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), all = paramsOf(x, inst);
    const table = typeof all.transitions === "string" ? all.transitions : "", params = JSON.stringify(all);
    const budgetMb = J().readBudget(x, spec);
    return J().detached(x, spec, inst, async () => {
      let text;
      try { text = await withMzml(src, s => p.ident("flowtab", "flow_transitions", { params, table, ...s, budgetMb })); } catch (e) { await J().holdRead(x, spec, asError(e)); return; }
      const r = { name: inst.id + ".csv", text };
      await F.webMsn.keep(r.name, r.text); await J().remember(p, key, r);
      x.files.set(inst.id, { id: inst.id, ...r });
      await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
    });
  };

  /** the words of the warnings on the card @param {any} x @param {any} inst @param {string[] | undefined} w */
  const note = (x, inst, w) => { if (w && w.length) x.notes.set(inst.id, w.map(k => F.message({ key: k, params: {} })).join(" ")); else x.notes.delete(inst.id); };

  /** features.mrm @param {any} x @param {any} spec @param {any} inst */
  const mrm = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), path = J().DIR + spec.key + ".mzfeat", said = await J().sha(spec.key + "\n2");      // 2: an older table of a vendor file named the temporary mzML
    // the warnings are written last: a table without them is one whose page closed in between, and it is made again
    const hit = await J().has(p, path) ? await J().recall(p, said, inst.id) : null;
    if (hit) { note(x, inst, hit.warnings); await x.call("cached", { job: j }); return {}; }
    const src = sources(inst);
    if (!src) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = JSON.stringify(paramsOf(x, inst)), budgetMb = J().readBudget(x, spec);
    return J().detached(x, spec, inst, async () => {
      let r;
      try { r = await withMzml(src, s => p.ident("flowtab", "flow_mrm", { params, ...s, budgetMb }, true)); } catch (e) { await J().holdRead(x, spec, asError(e)); return; }
      await p.fs.write(path, r.bytes.slice());
      await p.fs.write(J().LATEST, r.bytes.slice());
      await J().remember(p, said, { name: inst.id + ".mzfeat", text: "", warnings: r.warnings });
      note(x, inst, r.warnings);
      const ms = performance.now() - t0;
      await x.call("finished", { job: j, result: r.warnings.length ? { ms, warnings: r.warnings } : { ms } });
    });
  };

  F.webTransitions = { run, mrm, STEPS };
})();
