// @ts-check
// Flow (administrator mode): tp.fragscan in this browser, and the card that shows what it found. The ions of the parent are looked for in the MS2 scans of every file of the plan that is open in Data:
// one call of the route `api/rawms2?op=parent` per file (the .wasm `raw`, the function `mzlab-cli raw ms2 parent` calls), so the groups, the chance and the control are the engine's. The parent ion m/z is
// `tp_parent_mz` of the `hr` .wasm, the number the app gives the command. The run before the treatment (`reference`) is read by the same route (`op=seen`): its scans are taken out, as in the app.
// Evidence only: the card lists the groups with the chance level of the run beside them and changes no score. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const STEPS = ["tp.fragscan"];
  const J = () => F.liveJobs;
  // changes when the page reads the same plan another way, so a text kept by an older version of the page is not taken again
  const RULE = "\nroute-per-open-file,reference-seen";
  const fail = (/** @type {string} */ key, params = {}) => Object.assign(new Error(key), { key, params });

  /** the position in Data of each file the port names, in the order of the plan; a file that is not open is an error to show, a source that is another step stays with the app (null) @param {any} S @param {any} inst @param {string} [port] */
  const sources = (S, inst, port = "source") => {
    const refs = F.refs(inst, port).map((/** @type {any} */ r) => String(r));
    if (!refs.length && port === "reference") return [];
    if (!refs.length || refs.some((/** @type {string} */ r) => !r.startsWith("file:"))) return null;
    const open = typeof E !== "undefined" && Array.isArray(E.files) ? E.files : [];
    return refs.map((/** @type {string} */ r) => {
      const name = r.slice(5), k = open.findIndex((/** @type {any} */ f) => f && !f.gone && !f._pre && F.fileOf(f) === F.diskOf(name));
      if (k < 0) throw fail("err.flow.msn.open", { input: name });
      return { name, k };
    });
  };

  /** the text a route answers; an error answer becomes {key, params} @param {string} url */
  const ask = async url => {
    let t;
    try { t = await (await fetch(url)).text(); } catch (_) { throw fail("error.engineFallback"); }
    if (/^\s*\{\s*"error/.test(t)) {
      let j = /** @type {any} */ ({});
      try { j = JSON.parse(t); } catch (_) { /* not JSON: shown as it is */ }
      // an empty value would show as «» in the message: the page says «none», as the plan of the app does
      const params = j.params || {};
      throw fail(j.error_key || "err.flow.run", j.error_key === "err.raw.ms2.param" && !String(params.value ?? "").trim() ? { ...params, value: "none" } : params);
    }
    return JSON.parse(t);
  };

  /** the document of the run: the members, summary and rows of each file as the route gives them, in the order of the plan (the layout of `raw-ms2/1`, without the file hashes and the provenance the command adds)
   * @param {number} mz @param {string} ions @param {{ alpha?: number, min_rel?: number }} p @param {{ name: string, answer: any }[]} got */
  const documentOf = (mz, ions, p, got) => {
    const files = [], summary = [], rows = [];
    for (const { name, answer } of got) {
      const { summary: s, rows: r, ...members } = answer;
      files.push({ file: name, ...members }); summary.push({ file: name, ...s });
      for (const row of r || []) rows.push({ file: name, ...row });
    }
    return JSON.stringify({ schema: "raw-ms2/1", query: { op: "parent", parent: mz, ions, ...(p.alpha === undefined ? {} : { alpha: p.alpha }), ...(p.min_rel === undefined ? {} : { min_rel: p.min_rel }) }, files, summary, rows, warnings: [] }) + "\n";
  };

  /** tp.fragscan @param {any} x @param {any} spec @param {any} inst */
  const run = async (x, spec, inst) => {
    const j = J().job(spec), p = await F.runners.web.kit.getPool();
    // a file the plan names that is not open in Data throws: the live session shows it as the error of the step
    const list = sources(x.S, inst);
    // the run before the treatment is the first file of its port, as in the app; a source or a reference that another step makes stays with the app
    const before = list && sources(x.S, inst, "reference");
    if (!list || !before) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const key = await J().sha(spec.key + RULE + "\n" + list.map(f => f.name).join("\n") + "\n" + (before[0] ? before[0].name : "")), hit = await J().recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now();
    return J().detached(x, spec, inst, async () => {
      const set = { ...F.defaults(inst, F.stepOf(x.S.reg, inst), true), ...(inst.params || {}) }, ions = typeof set.ions === "string" ? set.ions : "";
      const mz = await F.webTp.parentIon(x.S, inst);
      // the scans the run before the treatment already fragmented: `P:T` of each, as the route gives them (nothing rounded)
      const seen = before[0] ? (await ask("api/rawms2?" + new URLSearchParams({ k: String(before[0].k), op: "seen" }))).rows.map((/** @type {number[]} */ r) => r[0] + ":" + r[1]).join(",") : "";
      const got = [];
      for (const [i, f] of list.entries()) {
        const q = new URLSearchParams({ k: String(f.k), op: "parent", parent: String(mz), ions, limit: "0" });
        if (seen) q.set("seen", seen);
        if (typeof set.alpha === "number") q.set("alpha", String(set.alpha));
        if (typeof set.min_rel === "number") q.set("min_rel", String(set.min_rel));
        got.push({ name: f.name, answer: await ask("api/rawms2?" + q) });
        x.call("progress", { job: j, frac: (i + 1) / list.length }).catch(() => {});
      }
      const r = { name: inst.id + ".json", text: documentOf(mz, ions, set, got) };
      await F.webMsn.keep(r.name, r.text); await J().remember(p, key, r);
      x.files.set(inst.id, { id: inst.id, ...r });
      await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
    });
  };

  const fmt = (/** @type {number} */ v, /** @type {number} */ d) => (Number.isFinite(v) ? String(Math.round(v * 10 ** d) / 10 ** d) : "");

  /** the lines and the table of a finished run: one line of chance level per file, then the groups (the best scan of each); the file is a column only with more than one @param {any} doc @param {HTMLElement} host */
  const draw = (doc, host) => {
    const { el } = F, files = /** @type {any[]} */ (doc.files || []), rows = /** @type {any[]} */ (doc.rows || []), sums = /** @type {any[]} */ (doc.summary || []), several = files.length > 1;
    const n = doc.query?.ions ? String(doc.query.ions).split(",").length : 0;
    host.replaceChildren(el("p", { class: "fl-note", text: `${rows.length} ${rows.length === 1 ? "group holds" : "groups hold"} ${n ? "the " + n : "the"} ions of the parent. Evidence only: read it against the chance level of the run.` }));
    for (const [i, f] of files.entries()) {
      const c = f.control || {}, found = sums[i] ? sums[i].n_groups_found : rows.filter(r => r.file === f.file).length;
      host.append(el("p", { class: "fl-note", text: `${several ? f.file + ": " : ""}${found} found. With the ions moved, chance gives ${fmt(c.mean, 2)} on average and ${c.max ?? ""} at most.` }));
    }
    if (rows.length) F.drawTable(host, { caption: "Groups of scans", label: "Groups of scans with the ions of the parent", head: [...(several ? ["File"] : []), "RT", "m/z", "Δm/z", "Kept", "Moved", "Scans", "log P"],
      rows: rows.map(r => [...(several ? [String(r.file)] : []), fmt(r.rt, 2), fmt(r.precursor_mz, 4), fmt(r.delta, 4), String(r.n_kept ?? ""), String(r.n_shifted ?? ""), `${r.n_found ?? ""} of ${r.n_scans ?? ""}`, fmt(r.log10_p, 1)]) });
    // the digits keep their width, so the columns line up
    const table = host.querySelector("table");
    if (table) table.style.fontVariantNumeric = "tabular-nums";
  };

  /** @type {WeakMap<HTMLElement, () => void>} */ const kept = new WeakMap();
  let heard = false;
  /** the block «Parent ions in MS2» of a node whose step is tp.fragscan: what the last run of this browser found @param {any} S @param {any} node @returns {HTMLElement | null} */
  const card = (S, node) => {
    const ids = (node.ids || []).filter((/** @type {string} */ id) => { const inst = F.instanceOf(S.plan, id); return inst && String(inst.step).split("@")[0] === "tp.fragscan"; });
    if (!ids.length) return null;
    const { el } = F, host = el("div", { class: "fl-fragscan" }), box = el("div", { class: "fl-results fl-fragscan-box", hidden: true }, host);
    const paint = () => {
      const x = F.live && F.live.state && F.live.state(), over = ids.map((/** @type {string} */ id) => F.liveView && F.liveView.node(id)).filter((/** @type {any} */ e) => e && ["done", "reused"].includes(e.state));
      const f = x ? [...x.files.values()].find((/** @type {any} */ y) => y.text && over.some((/** @type {any} */ e) => e.instance === y.id) && ids.includes(y.id)) : null;
      box.hidden = !f;
      if (!f || host.dataset.key === f.name + f.text.length) return;
      host.dataset.key = f.name + f.text.length;
      try { draw(JSON.parse(f.text), host); } catch (_) { host.replaceChildren(el("p", { class: "fl-note", role: "alert", text: "The result could not be read." })); }
    };
    kept.set(host, paint); paint();
    if (!heard) { heard = true; document.addEventListener("flow:live-view", () => { for (const n of document.querySelectorAll(".fl-fragscan")) kept.get(/** @type {HTMLElement} */ (n))?.(); }); }
    return box;
  };
  (F.extraResults = F.extraResults || []).push(card);

  F.webFragscan = { run, STEPS, documentOf, card, draw };
})();
