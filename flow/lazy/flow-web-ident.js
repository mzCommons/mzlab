// @ts-check
// Flow (administrator mode): the identification steps that run in this browser. spectra.ms2 reads the mzML open in Data (`flow_ms2` of the `hr` .wasm, one file per call, in the pool),
// spectra.match with the algorithms other than `tree` runs `flow_match` of the `lib` .wasm, table.match builds the MGF of the rows of the alignment with the `table` .wasm (`table_match_rows`, in the pool,
// the indexes read from OPFS) and then matches it the same way; formula.ms2 and
// annot.level run `flow_formula_ms2` and `flow_level` of the `attributio` .wasm on the texts of the steps upstream: the Rust functions are the ones `flow run` calls, so the text is the same byte for byte. The library is a file the user gave
// the plan (its text in S.samplesJson, like a parent or a sample list); nothing is bundled or fetched. Results are kept in OPFS under the key of the job (flow-live-jobs.js). spectra.ms2 and formula.ms1
// read each mzML whole within the safe budget of the page; a refusal (phase `read`) that fits in the high budget waits for the user's yes, as features.group does. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  const STEPS = ["spectra.ms2", "spectra.lookup", "spectra.match", "table.match", "formula.ms1", "formula.ms2", "formula.classes", "annot.level"];
  /** the largest mzML the page reads into memory for the step (bytes); a bigger file stays with the computer */
  const MAX_MZML = 256 * 1024 * 1024;
  const J = () => F.liveJobs, kit = () => F.runners.web.kit;
  const base = (/** @type {any} */ inst) => String(inst.step).split("@")[0];
  const enc = (/** @type {string} */ s) => new TextEncoder().encode(s);
  const fail = (/** @type {string} */ key, /** @type {any} */ params = {}) => Object.assign(new Error(key), { key, params });
  const hexOf = async (/** @type {BufferSource} */ b) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", b))].map(x => x.toString(16).padStart(2, "0")).join("");
  /** an error of a .wasm ({error_key, params} as text) as the page's {key, params} @param {any} e */
  const asError = e => { let j = null; try { j = JSON.parse(String(e)); } catch (_) { /* not JSON */ } return j && j.error_key ? fail(j.error_key, j.params || {}) : e; };
  /** the memory a step that reads whole mzML files works in, and the hold of a refusal of the read that fits in the high budget (flow-live-jobs.js) @param {any} x @param {any} spec */
  const budgetOf = (x, spec) => J().readBudget(x, spec);
  /** @param {any} x @param {any} spec @param {any} e */
  const holdRead = (x, spec, e) => J().holdRead(x, spec, asError(e));

  /** @type {Promise<any> | null} */ let libP = null;
  /** the `lib` .wasm (the one of the library page), loaded once */
  const lib = () => libP || (libP = (async () => {
    const c = await F.tpCtx("regole_tp_3.json"), mod = await import(/* webpackIgnore: true */ new URL("wasm-lib/mzlab_lib_wasm.js", c.base).href);
    await mod.default();
    return mod;
  })().catch(e => { libP = null; throw e; }));

  /** the resolved parameters of the instance as the text the .wasm takes @param {any} x @param {any} inst */
  const paramsOf = (x, inst) => JSON.stringify({ ...F.defaults(inst, F.stepOf(x.S.reg, inst), true), ...(inst.params || {}) });
  /** the id of the algorithm the instance runs ("" = the default of the matcher) @param {any} x @param {any} inst */
  const algorithmOf = (x, inst) => { const a = F.effective(inst, F.stepOf(x.S.reg, inst)).algorithm; return (a && a.id) || ""; };

  /** the text an input port holds: a file of the plan (its content in S.samplesJson) or the result of a step of this plan made in this page; null when the browser does not have it
   * @param {any} x @param {any} p the pool @param {any} inst @param {string} port @param {number} [k] which file of a port that takes several @returns {Promise<{ name: string, text: string } | null>} */
  const textOf = async (x, p, inst, port, k = 0) => {
    const ref = String(F.refs(inst, port)[k] || "");
    if (!ref) return null;
    if (ref.startsWith("file:")) { const n = ref.slice(5), t = x.S.samplesJson && x.S.samplesJson[n]; return typeof t === "string" ? { name: n, text: t } : null; }
    const id = ref.split(".")[0], made = x.files.get(ref) || x.files.get(id);
    if (made) return { name: made.name, text: made.text };
    const key = x.keys.get(x.jk({ instance: id, item: null })), hit = key ? await J().recall(p, await J().sha(key), id) : null;
    return hit ? { name: hit.name, text: hit.text } : null;
  };

  /** a library file of a match step as bytes: a text kept in the plan (S.samplesJson), or an installed `.mzlib` the plan names as `installed:ID` (its bytes come from the library worker when the step runs,
   * never into the plan, and must have the SHA-256 the plan states, as in `flow run`); `key` identifies the content for the cache. Null when the browser does not have it @param {any} x @param {any} inst @param {number} k @returns {Promise<{ name: string, bytes: Uint8Array, key: string } | null>} */
  const libOf = async (x, inst, k) => {
    const ref = String(F.refs(inst, "library")[k] || "");
    if (!ref.startsWith("file:")) { const t = await textOf(x, await kit().getPool(), inst, "library", k); return t ? { name: t.name, bytes: enc(t.text), key: await J().sha(t.text) } : null; }
    const n = ref.slice(5), v = x.S.samplesJson && x.S.samplesJson[n], input = x.S.plan.inputs.find((/** @type {any} */ i) => i.name === n);
    if (typeof v !== "string") return null;
    if (!v.startsWith("installed:")) return { name: n, bytes: enc(v), key: await J().sha(v) };
    const LIB = /** @type {any} */ (G).LIB; if (!LIB) return null;
    let bytes; try { bytes = (await LIB.call("flow", { what: "bytes", id: v.slice(10) })).bytes; } catch (_) { throw fail("err.flow.library.missing", { input: n }); }
    const sha = await hexOf(bytes);
    if (input && input.sha256 && input.sha256 !== sha) throw fail("err.flow.library.changed", { input: n });
    return { name: n, bytes: new Uint8Array(bytes), key: sha };
  };
  /** the libraries of a match step, all or none @param {any} x @param {any} inst */
  const libsOf = async (x, inst) => { const out = []; for (let k = 0; k < F.refs(inst, "library").length; k++) { const l = await libOf(x, inst, k); if (!l) return null; out.push(l); } return out.length ? out : null; };
  /** the engine call of a match over one or several libraries @param {any} lb @param {string} step @param {string} alg @param {string} params @param {string} qname @param {Uint8Array} q @param {any[]} libs */
  const runMatch = (lb, step, alg, params, qname, q, libs) => libs.length > 1
    ? lb.flow_match_set(step, alg, params, qname, q, libs.map(l => l.name), libs.map(l => l.bytes))
    : lb.flow_match(step, alg, params, qname, q, libs[0].name, libs[0].bytes);

  /** true when `spectra.centroid` leaves the file as it is, as in `flow run` (an mzML with no profile scan goes through byte for byte), so that a step after it reads the mzML open in Data @param {any} x @param {any} it */
  const passes = async (x, it) => {
    const rb = await G.MZLAB_RUST_READY;
    return !!it && !x.profile(it) && /\.mzml$/i.test(it.input) && !(rb && rb.isNative && rb.isNative(it.file));
  };

  /** one mzML the step reads: `open` gives its blob, `drop` lets go of one made for the step @typedef {{ name: string, open: () => Promise<Blob>, drop: (b: any) => Promise<void> }} Mzml */
  /** the mzML files the port `source` reads, or null when the page does not hold them: files of the plan open in Data, or the mzML a spectra.centroid of this plan writes in `flow run`. That one is the open file itself when it has
   * no profile scan; else it is made here (one file at a time, on OPFS) by the same centroider: from a profile mzML, or from a maker's file as its reader gives it @param {any} x @param {any} inst @returns {Promise<Mzml[] | null>} */
  const mzmlOf = async (x, inst) => {
    const rb = await G.MZLAB_RUST_READY, blobOf = (/** @type {string} */ n) => G.MZLAB_RUST && G.MZLAB_RUST.blobOf ? G.MZLAB_RUST.blobOf(n) : null;
    /** @type {Mzml[]} */ const out = [];
    const held = (/** @type {string} */ name) => { const b = blobOf(F.inData(name)); if (b) out.push({ name, open: async () => b, drop: async () => {} }); return !!b; };
    for (const ref of F.refs(inst, "source").map(String)) {
      if (ref.startsWith("file:")) { if (!held(ref.slice(5))) return null; continue; }
      const up = x.inst(ref.split(".")[0]);
      if (!up || base(up) !== "spectra.centroid") return null;
      const given = up.params || {}, custom = given.fwhm != null || given.threshold != null;
      for (const own of F.refs(up, "source").map(String)) {
        const it = x.items.find((/** @type {any} */ i) => i.input === own.slice(5)), name = it?.file || "";      // a maker's file is read by its name in Data
        if (!own.startsWith("file:") || !it || !rb) return null;
        if (await passes(x, it)) { if (!held(name)) return null; continue; }
        if (custom) return null;      // the engine calls below take no parameters
        const native = !!(rb.isNative && rb.isNative(name));
        if (native ? !rb.nativeToMzml : !rb.convertCentroids || !(await rb.flowCentroid.can(name)).source) return null;
        out.push({ name, drop: b => rb.nativeDrop(b),
          open: async () => native ? rb.nativeToMzml(name, it.size || 0, undefined, undefined, undefined, undefined, x.profile(it)) : await rb.convertCentroids(name, it.size || 0) || blobOf(name) });
      }
    }
    return out;
  };

  /** no scan became a spectrum: said on the card and in the record, with the key of `flow run` @param {any} x @param {any} inst @param {string} name @param {string} text */
  const keepMs2 = (x, inst, name, text) => {
    const warnings = text ? [] : ["warn.flow.ms2.none"];
    x.files.set(inst.id, { id: inst.id, name, text, warnings });
    if (text) x.notes.delete(inst.id); else x.notes.set(inst.id, F.message({ key: warnings[0], params: {} }));
  };

  /** spectra.ms2: the MGF of the MS2 scans of the mzML files of the plan that are open in Data, with the feature table (its .mzfeat, or a CSV) when the plan wires one
   * @param {any} x @param {any} spec @param {any} inst */
  const ms2 = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), key = await J().sha(spec.key), hit = await J().recall(p, key, inst.id);
    if (hit) { keepMs2(x, inst, hit.name, hit.text); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    const files = await mzmlOf(x, inst);
    const wired = F.refs(inst, "features").length > 0, feat = wired ? await tableOf(x, p, inst) : null;
    if (!files || !files.length || (wired && !feat)) {
      await x.call("block", { job: j, by: "platform.computer" }); return {};
    }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = paramsOf(x, inst), features = feat ? feat.bytes : null;
    return J().detached(x, spec, inst, async () => {
      let text = "";
      const budgetMb = budgetOf(x, spec);
      for (const [k, f] of files.entries()) {
        let mzml;
        try { mzml = await f.open(); } catch (e) { const why = /** @type {any} */ (e).json; throw why && why.error_key ? fail(why.error_key, why.params || {}) : e; }
        // the engine checks each file against the budget before it reads it; the text of the files before it counts twice, as in `flow run` (it is copied when it grows)
        const left = budgetMb ? Math.max(1, budgetMb - 2 * text.length / 1048576) : budgetMb;
        try { text += await p.ident("proofs", "flow_ms2", { params, name: f.name, mzml, features, budgetMb: left }); } catch (e) { await holdRead(x, spec, e); return; } finally { await f.drop(mzml).catch(() => {}); }
        x.call("progress", { job: j, frac: (k + 1) / files.length }).catch(() => {});
      }
      const r = { name: inst.id + ".mgf", text };
      await F.webMsn.keep(r.name, r.text); await J().remember(p, key, r);
      keepMs2(x, inst, r.name, r.text);
      await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
    });
  };

  /** the result of a match job kept like the other texts, under the key of the job and the library (the plan does not hold the library) @param {any} x @param {any} spec @param {any} inst @param {string} key
   * @param {number} t0 @param {string} text @param {string} [name] */
  const keep = async (x, spec, inst, key, t0, text, name = inst.id + ".json") => {
    const p = await kit().getPool(), r = { name, text };
    await F.webMsn.keep(r.name, r.text); await J().remember(p, key, r);
    x.files.set(inst.id, { id: inst.id, ...r });
    await x.call("finished", { job: J().job(spec), result: { ms: performance.now() - t0 } });
  };

  /** spectra.lookup: the MGF of the entries of the library file of the plan that carry the value (`flow_lookup` of the `lib` .wasm, the function `flow run` calls); an `.mzlib` stays with the computer @param {any} x @param {any} spec @param {any} inst */
  const lookup = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), library = await textOf(x, p, inst, "library");
    if (!library || library.name.endsWith(".mzlib")) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const key = await J().sha(spec.key + "\n" + await J().sha(library.text)), hit = await J().recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = paramsOf(x, inst);
    return J().detached(x, spec, inst, async () => {
      let text;
      try { text = (await lib()).flow_lookup(params, library.name, enc(library.text)); } catch (e) { throw asError(e); }
      await keep(x, spec, inst, key, t0, text, inst.id + ".mgf");
    });
  };

  /** spectra.match with the algorithms other than `tree`: the query (the MGF of a spectra.ms2 of this plan, or a file of the plan) against the library file of the plan @param {any} x @param {any} spec @param {any} inst */
  const match = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), query = await textOf(x, p, inst, "query"), libs = await libsOf(x, inst);
    if (!query || !libs) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const key = await J().sha(spec.key + "\n" + libs.map(l => l.key).join("\n")), hit = await J().recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = paramsOf(x, inst), alg = algorithmOf(x, inst);
    return J().detached(x, spec, inst, async () => {
      const lb = await lib();
      let text;
      try { text = runMatch(lb, "spectra.match", alg, params, query.name, enc(query.text), libs); } catch (e) { throw asError(e); }
      await keep(x, spec, inst, key, t0, text);
    });
  };

  /** table.match: the MGF of the rows of the alignment that have an MS2 spectrum (the `table` .wasm reads the indexes of the files), then the same matcher as spectra.match. A table that is not this
   * plan's alignment, or without samples, indexes or library, stays with the computer @param {any} x @param {any} spec @param {any} inst */
  const tableMatch = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), libraries = await libsOf(x, inst), library = libraries && libraries[0];
    const up0 = x.inst(String(F.refs(inst, "table")[0] || "").split(".")[0]), isTable = !!up0 && ["features.align", "features.gapfill"].includes(base(up0));
    const al = isTable ? x.alignOf(up0) : null, alKey = isTable ? x.tableKey(up0) : null, up = al ? x.upstream(al) : [];
    const sref = (F.refs(inst, "samples")[0] || "").replace(/^file:/, ""), samples = x.S.samplesJson && x.S.samplesJson[sref];
    if (!library || !alKey || !samples || !F.refs(inst, "index").length || !up.length || !await J().has(p, J().DIR + alKey + ".mzfeat")) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const key = await J().sha(spec.key + "\n" + libraries.map(l => l.key).join("\n")), hit = await J().recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = paramsOf(x, inst), alg = algorithmOf(x, inst);
    return J().detached(x, spec, inst, async () => {
      const table = await p.fs.read(J().DIR + alKey + ".mzfeat"), hex = await hexOf(table);
      let mgf, text;
      try {
        mgf = await p.ident("table", "table_match_rows", { table, samples, params, sha: hex, paths: up.map((/** @type {any} */ u) => u.path) });
        // several libraries: one candidate for a spectrum that is in more than one file (`flow_match_set`, the call `flow run` makes through `match_text_set`)
        text = runMatch(await lib(), "table.match", alg, params, "rows.mgf", enc(mgf), libraries);
      } catch (e) { throw asError(e); }
      await keep(x, spec, inst, key, t0, text);
    });
  };

  /** formula.ms2: the sub-formulas of the candidates that explain the peaks of the MGF of a spectra.ms2 of this plan @param {any} x @param {any} spec @param {any} inst */
  const ms2Formula = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), spectra = await textOf(x, p, inst, "spectra"), formulas = await textOf(x, p, inst, "formulas");
    if (!spectra || !formulas) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const key = await J().sha(spec.key + "\n" + await J().sha(spectra.text) + "\n" + await J().sha(formulas.text)), hit = await J().recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = paramsOf(x, inst), alg = algorithmOf(x, inst);
    return J().detached(x, spec, inst, async () => {
      let text;
      try { text = await p.ident("attributio_ms2", "flow_formula_ms2", { alg, params, name: spectra.name, mgf: enc(spectra.text), formulas: enc(formulas.text) }); } catch (e) { throw asError(e); }
      await keep(x, spec, inst, key, t0, text);
    });
  };

  /** the table a step reads, as bytes: the .mzfeat an alignment or a gap filling of this plan keeps in OPFS, else the text of a table export or of a file of the plan @param {any} x @param {any} p @param {any} inst
   * @returns {Promise<{ bytes: Uint8Array, sha: string } | null>} */
  const tableOf = async (x, p, inst, port = "features") => {
    const key = x.tableKey(x.inst(String(F.refs(inst, port)[0] || "").split(".")[0])), path = key && J().DIR + key + ".mzfeat";
    if (path) { if (!await J().has(p, path)) return null; const bytes = await p.fs.read(path); return { bytes, sha: await hexOf(bytes) }; }
    const t = await textOf(x, p, inst, port);
    return t ? { bytes: enc(t.text), sha: await J().sha(t.text) } : null;
  };
  /** the files the port `index` reads, named by the file they come from: the indexes the page holds when the plan wires its index step (as `flow run` reads them), or the mzML open in Data. Null when the page does not hold them
   * @param {any} x @param {any} inst @returns {Promise<{ name: string, blob: Blob }[] | null>} */
  const scansOf = async (x, inst) => {
    const refs = F.refs(inst, "index").map(String), blobOf = G.MZLAB_RUST && G.MZLAB_RUST.blobOf;
    if (refs.length && refs.every((/** @type {string} */ r) => { const up = !r.startsWith("file:") && x.inst(r.split(".")[0]); return up && base(up) === "index.mzidx"; })) {
      const out = [];
      for (const it of x.items) { const src = x.source(it); if (!src) return null; out.push({ name: it.input, blob: await fileAt(src.path) }); }
      return out.length ? out : null;
    }
    const out = refs.map((/** @type {string} */ r) => ({ name: r.slice(5), blob: r.startsWith("file:") && blobOf ? blobOf(r.slice(5)) : null }));
    return out.length && out.every((/** @type {any} */ f) => f.blob) && out.reduce((/** @type {number} */ n, /** @type {any} */ f) => n + f.blob.size, 0) <= MAX_MZML ? out : null;
  };
  /** a file of OPFS by its path @param {string} path @returns {Promise<Blob>} */
  const fileAt = async path => {
    const parts = path.split("/"), name = /** @type {string} */ (parts.pop());
    let d = await navigator.storage.getDirectory();
    for (const s of parts) d = await d.getDirectoryHandle(s);
    return (await d.getFileHandle(name)).getFile();
  };

  /** formula.ms1: the candidate formulas of each feature of a table of this plan (the alignment, the gap filling or the CSV of a table export) or of a file of the plan, from the MS1 scan at its apex, in the file where the
   * feature is largest. The `formula` .wasm is loaded here only; one file per call to `flow_ms1_rows`, then `flow_ms1_join` in the order of the table @param {any} x @param {any} spec @param {any} inst */
  const ms1Formula = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), feat = await tableOf(x, p, inst), files = await scansOf(x, inst);
    if (!feat || !files) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const key = await J().sha(spec.key + "\n" + feat.sha), hit = await J().recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    // an ion the plan does not write is left to each file (its MS1 polarity), as in `flow run`
    const own = JSON.parse(paramsOf(x, inst));
    if (!("ion" in (inst.params || {}))) delete own.ion;
    const t0 = performance.now(), params = JSON.stringify(own), features = feat.bytes, fileNames = JSON.stringify(files.map(f => f.name));
    return J().detached(x, spec, inst, async () => {
      /** @type {string[]} */ const rows = [];
      const budgetMb = budgetOf(x, spec);
      for (let k = 0; k < files.length; k++) {
        let part;
        try { part = await p.ident("formula", "flow_ms1_rows", { params, features, names: fileNames, index: k, mzml: files[k].blob, budgetMb }); } catch (e) { await holdRead(x, spec, e); return; }
        for (const line of part.split("\n")) { if (!line) continue; const t = line.indexOf("\t"); rows[Number(line.slice(0, t))] = line.slice(t + 1); }
        x.call("progress", { job: j, frac: (k + 1) / files.length }).catch(() => {});
      }
      let text;
      try { text = await p.ident("formula", "flow_ms1_join", { rows: Array.from(rows, r => r || "").join("\n") }); } catch (e) { throw asError(e); }
      await keep(x, spec, inst, key, t0, text);
    });
  };

  /** formula.classes: the element classes of the formulas of formula.ms1 (`flow_formula_classes` of the `formula` .wasm, the function `flow run` calls): the two CSV tables and the Excel workbook. The CSV of the files is
   * the result of the job; the CSV of the features and the workbook are kept as `<id>.features` and `<id>.workbook` @param {any} x @param {any} spec @param {any} inst */
  const classes = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), feat = await tableOf(x, p, inst, "table"), formulas = await textOf(x, p, inst, "formulas");
    if (!feat || !formulas) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = paramsOf(x, inst), table = feat.bytes, found = enc(formulas.text);
    return J().detached(x, spec, inst, async () => {
      let csv, book;
      try {
        csv = JSON.parse(await p.ident("formula", "flow_formula_classes", { params, table, formulas: found }));
        book = (await p.ident("formula", "flow_formula_classes_xlsx", { params, table, formulas: found }, true)).bytes;
      } catch (e) { throw asError(e); }
      const files = [[inst.id, ".classes.samples.csv", csv.samples], [inst.id + ".features", ".classes.features.csv", csv.features], [inst.id + ".workbook", ".classes.xlsx", book]];
      for (const [id, end, text] of files) { x.files.set(id, { id: inst.id, name: inst.id + end, text }); await F.webMsn.keep(inst.id + end, text); }
      await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
    });
  };

  // flow-live-jobs.js is loaded after this file: its table of executors takes formula.ms1 when it is set
  /** @type {any} */ let jobs;
  Object.defineProperty(F, "liveJobs", { configurable: true, get: () => jobs, set: v => { jobs = v && Object.assign(v, { "formula.ms1": (/** @type {any[]} */ ...a) => F.webIdent.ms1Formula(...a), "formula.classes": (/** @type {any[]} */ ...a) => F.webIdent.classes(...a) }); } });

  /** annot.level: the level of each query from the hits of a spectra.match of this plan (and the screen/1 of a screen.suspects, the same port), the candidate formulas, and the optional standards file and MS2 spectra (the RT of each query)
   * @param {any} x @param {any} spec @param {any} inst */
  const level = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool();
    const wired = (/** @type {string} */ port) => F.refs(inst, port).length > 0;
    const formulas = wired("formulas") ? await textOf(x, p, inst, "formulas") : null;
    const files = await Promise.all(F.refs(inst, "candidates").map((/** @type {any} */ _, /** @type {number} */ k) => textOf(x, p, inst, "candidates", k)));
    const standards = wired("standards") ? await textOf(x, p, inst, "standards") : null, spectra = wired("spectra") ? await textOf(x, p, inst, "spectra") : null;
    if (!files.length || files.some((/** @type {any} */ f) => !f) || (wired("formulas") && !formulas) || (wired("standards") && !standards) || (wired("spectra") && !spectra)) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const isScreen = (/** @type {any} */ f) => f.text.startsWith('{"format":"screen/1"');
    const hits = files.find((/** @type {any} */ f) => !isScreen(f)), screen = files.find(isScreen), sha = (/** @type {any} */ f) => f ? J().sha(f.text) : "";
    if (!hits) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const key = await J().sha([spec.key, await sha(hits), await sha(formulas), await sha(screen), await sha(standards), await sha(spectra)].join("\n")), hit = await J().recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = paramsOf(x, inst), bytes = (/** @type {any} */ f) => enc(f ? f.text : "");
    return J().detached(x, spec, inst, async () => {
      let text;
      try { text = await p.ident("attributio_ms2", "flow_level", { params, hits: bytes(hits), screen: bytes(screen), formulas: bytes(formulas), standards: bytes(standards), spectra: bytes(spectra) }); } catch (e) { throw asError(e); }
      await keep(x, spec, inst, key, t0, text);
    });
  };

  /** the installed libraries of an ion mode as the inputs of a match step: the engine chooses them (`flow_installed_choose`, the same rule as `mzlab-cli lib manifest --pol`), each one is a plan input
   * of type library with its SHA-256 and the content `installed:ID`; the bytes are read from the library worker when the step runs. None installed: `{ none: true }`, nothing is downloaded
   * @param {any} S @param {any} inst @param {any} step @param {string} pol pos or neg */
  F.installedSet = async (S, inst, step, pol) => {
    const LIB = G.LIB, port = F.ports(step.in).find((/** @type {any} */ p) => p.name === "library"); if (!LIB || !port) return { none: true };
    const doc = JSON.parse((await LIB.call("flow", { what: "libs", pol })).text);
    const held = S.samplesJson = S.samplesJson || {}, own = (/** @type {string} */ r) => r.startsWith("file:") && String(held[r.slice(5)] || "").startsWith("installed:");
    // the place that adding the step left for a file nobody chose (`input1.library`): the step would wait for it
    const empty = (/** @type {string} */ r) => /^file:input\d+\.library$/.test(r) && !held[r.slice(5)] && !(S.plan.inputs.find((/** @type {any} */ i) => "file:" + i.name === r) || {}).sha256;
    const was = F.refs(inst, "library"), goes = (/** @type {string} */ r) => own(r) || (!doc.none && empty(r)), refs = was.filter((/** @type {string} */ r) => !goes(r));
    // the earlier set leaves this step; an input goes with it only when no other step reads it
    F.setPort(inst, port, refs);
    for (const r of was.filter(goes)) if (!S.plan.steps.some((/** @type {any} */ s) => Object.keys(s.in || {}).some(p => F.refs(s, p).includes(r)))) { F.removeInput(S.plan, r.slice(5)); delete held[r.slice(5)]; }
    refs.push(...F.installedInputs(S, doc.libraries));
    F.setPort(inst, port, refs);
    return doc;
  };

  // a library file for the match steps: its text is the content of the input (S.samplesJson) with its SHA-256, like the other text inputs of a plan; or the installed libraries of an ion mode
  F.extraResults.push((/** @type {any} */ S, /** @type {any} */ node) => {
    const insts = (node.ids || []).map((/** @type {string} */ id) => F.instanceOf(S.plan, id)).filter((/** @type {any} */ i) => i && ["spectra.match", "table.match"].includes(base(i)));
    if (!insts.length) return null;
    // the panel is drawn again when the plan changes: the message and the focus go to its new copy (`tell`), and a later drawing of it still says what was chosen
    const { el } = F, first = insts[0].id, say = el("p", { class: "fl-note", role: "status", "data-libsay": first, text: S.libSay && S.libSay.id === first ? S.libSay.text : "" }), refs = insts.flatMap((/** @type {any} */ i) => F.refs(i, "library")).filter((/** @type {string} */ r) => r.startsWith("file:"));
    const pick = /** @type {HTMLInputElement} */ (el("input", { type: "file", hidden: true, accept: ".msp,.mgf,.json,.txt", "aria-label": "Choose a spectral library file", onchange: async (/** @type {any} */ e) => {
      const f = e.target.files && e.target.files[0]; if (!f) return;
      const text = await f.text(), input = S.plan.inputs.find((/** @type {any} */ i) => "file:" + i.name === refs[0]);
      if (!input) return;
      S.samplesJson = S.samplesJson || {}; S.samplesJson[input.name] = text;
      input.sha256 = await hexOf(enc(text));
      if (S.redraw) S.redraw();
      tell(`${f.name}: ${text.length} characters kept as ${input.name}.`);
    } }));
    const tell = (/** @type {string} */ text) => { S.libSay = { id: first, text }; (document.querySelector(`[data-libsay="${CSS.escape(first)}"]`) || say).textContent = text; };
    const installed = (/** @type {string} */ pol, /** @type {string} */ label) => F.btn("import", `Use installed libraries (${label})`, async (/** @type {any} */ e) => {
      const b = e.currentTarget, name = b.title; if (b.getAttribute("aria-busy")) return;
      b.setAttribute("aria-busy", "true"); tell("Reading the installed libraries…");
      try {
        const inst = insts[0], before = JSON.stringify(S.plan), doc = await F.installedSet(S, inst, F.stepOf(S.reg, inst), pol);
        const text = doc.none ? "No library is installed for this ion mode. Open Libraries to download one: nothing is downloaded here." : `${doc.libraries.length} installed librar${doc.libraries.length === 1 ? "y" : "ies"} named in the plan, with version and SHA-256: ${doc.libraries.map((/** @type {any} */ l) => l.name + (l.version ? " " + l.version : "")).join(", ")}.${doc.left_out ? ` A match searches at most ${doc.libraries.length}, left out: ${doc.left_out.join(", ")}.` : ""}`;
        if (JSON.stringify(S.plan) !== before) {      // the wiring changed: checked again and kept for Undo, not only drawn
          const held = document.activeElement === b || document.activeElement === document.body; S.libSay = null; S.refresh(null);
          const again = /** @type {HTMLElement[]} */ ([...document.querySelectorAll(".fl-results button")]).find(x => x.title === name);
          if (held && again) again.focus({ preventScroll: true });
        }
        tell(text);
      } catch (err) { const x = /** @type {any} */ (err); tell("The installed libraries could not be read: " + String((x && x.message) || x)); } finally { b.removeAttribute("aria-busy"); }
    }, `Installed libraries (${label})`);
    return el("div", { class: "fl-results" }, pick, refs.length ? F.btn("import", "Choose library file", () => pick.click(), "Library file…") : "", installed("pos", "ESI+"), installed("neg", "ESI−"), say);
  });

  F.webIdent = { algorithmOf, ms2, lookup, match, tableMatch, ms1Formula, classes, ms2Formula, level, textOf, passes, STEPS };
})();
