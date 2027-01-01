// @ts-check
// Flow (administrator mode): the view of a `.mzfeat` feature table chosen from disk. It reads the file in the page (PIPEV.readFeat), opens the table session of the Pipeline (PIPEQC, the .wasm of the table)
// and mounts its virtual table with the expanded row (PIPET). Read only: no step is run; the traces of a row need the .mzidx of the series in the browser storage and say so when they are missing.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  const ready = () => !!(G.PIPEV && G.PIPEQC && G.PIPET && G.ATTRIBUTIO_CORE);

  /** the engine of the page with every module a row needs (`table` for its traces, `untargeted` for the formulas): the native routes in the app, the pool of the runner in a browser, null without either.
   * The pool of ATTRIBUTIO_CORE has only the `attributio` modules on the site: an open row had no trace with it */
  const enginePool = async () => (G.MZLAB_DESKTOP ? G.ATTRIBUTIO_CORE.pool() : F.runners.web && F.runners.web.available() ? F.runners.web.kit.getPool() : null);

  /** the index of each file of a table: in a browser the one Data keeps in OPFS under the whole file name (`a.mzML.mzidx`), while `names` hold the stems; the app finds its own from the plain path
   * @param {string[]} names */
  F.indexPaths = async names => {
    const web = F.runners.web, plain = (/** @type {string} */ n) => "mzlab/idx/" + n + ".mzidx";
    if (G.MZLAB_DESKTOP || !web || !web.available()) return names.map(plain);
    const all = (await web.kit.listIdx()).map((/** @type {any} */ f) => ({ path: f.path, file: f.name.replace(/\.mzidx$/, "") }));
    return names.map(name => {
      const n = F.inData(name), f = all.find((/** @type {any} */ i) => i.file === n) || all.find((/** @type {any} */ i) => i.file.toLowerCase() === n.toLowerCase() + ".mzml") || all.find((/** @type {any} */ i) => i.file.replace(/\.[^.]+$/, "") === n);
      if (!f) throw Object.assign(new Error("error.noIndex"), { key: "error.noIndex" });
      return f.path;
    });
  };
  /** the MGF of the best MS2 of each row of a table (the export of the table, `table spectra` of the CLI), as text */
  const bestMs2 = async (/** @type {any} */ session, /** @type {string[]} */ names, /** @type {any} */ pol) => {
    const made = await (await enginePool()).ms2File({ table: session.bytes, samples: session.samples, spec: "", sha: session.sha, pol, kind: "mgf", paths: await F.indexPaths(names) });
    return typeof made === "string" ? made : (await G.PIPEX.blobOf(made)).text();     // text in the app, a file on the site
  };

  /** the names of the files of a table (stems of its inputs) and the polarity written in its meta (1 when none) @param {any} meta */
  F.featMeta = meta => {
    const inputs = Array.isArray(meta && meta.inputs) ? meta.inputs : [];
    // the polarity is in the facts of each file (`columns`), not in the meta itself: without it a negative table was read as positive
    const sum = Array.isArray(meta && meta.columns) ? meta.columns.reduce((/** @type {number} */ a, /** @type {any} */ c) => a + ((c && c.polarity) || 0), 0) : 0;
    return { inputs, names: inputs.map((/** @type {any} */ i) => String((i && i.name) || "").replace(/\.(mzidx|mzml)$/i, "")), pol: ((meta && meta.polarity) || sum) < 0 ? -1 : 1 };
  };

  /** the family of each row of a table, read once per row from `row/2` as the rows come into view: `get(id)` is the size or null while unknown, `members(id)` the ions; `redraw` is called (debounced) when more are known
   * @param {any} session @param {() => void} redraw */
  F.familyLoader = (session, redraw) => {
    /** @type {Map<number, any>} */ const known = new Map(), asked = new Set();
    let timer = 0, running = 0;
    const queue = /** @type {number[]} */ ([]);
    const pump = () => {
      while (running < 4 && queue.length) {
        const id = /** @type {number} */ (queue.shift()); running++;
        Promise.resolve().then(() => session.row(id)).then((/** @type {any} */ r) => { known.set(id, r && r.family ? r.family : null); }, () => { known.set(id, null); })
          .then(() => { running--; clearTimeout(timer); timer = window.setTimeout(redraw, 120); pump(); });
      }
    };
    const want = (/** @type {number} */ id) => { if (!asked.has(id)) { asked.add(id); queue.push(id); pump(); } };
    return {
      /** @param {number} id @returns {number | null} */
      size: id => { want(id); const f = known.get(id); return f ? f.size : null; },
      /** @param {number} id */
      load: id => (known.has(id) ? Promise.resolve(known.get(id)) : Promise.resolve().then(() => session.row(id)).then((/** @type {any} */ r) => { known.set(id, r && r.family ? r.family : null); return known.get(id); })),
    };
  };

  /** the column «Family» (ions in the row's family) and the tab «Family» (the ions with m/z, RT and role, the reference ion first) for PIPET.mount @param {any} fam the loader of F.familyLoader @param {{ names: string[], pol: number } | undefined} proofs the files and polarity of the table: with them the tab has the button «Show proofs» */
  F.familyHooks = (fam, proofs) => ({
    extraCols: [{ key: "family", label: "Family", num: true, sort: (/** @type {any} */ r) => fam.size(r.id) ?? -1, cell: (/** @type {any} */ r) => { const n = fam.size(r.id); return n == null ? "" : String(n); }, text: (/** @type {any} */ r) => { const n = fam.size(r.id); return n == null ? "" : String(n); } }],
    extraTabs: [{ key: "family", label: "Family", fill: (/** @type {HTMLElement} */ panel, /** @type {any} */ r) => {
      const { el } = F;
      panel.append(el("p", { class: "fl-note", text: "Reading the family…" }));
      fam.load(r.id).then((/** @type {any} */ f) => {
        panel.textContent = "";
        if (!f) { panel.append(el("p", { class: "fl-note", text: "This table has one row per ion, so a row has no family." })); return; }
        panel.append(el("p", { text: `${f.size} ${f.size === 1 ? "ion" : "ions"} in this family; the reference ion is first.` }),
          el("div", { class: "flx-tablewrap", tabindex: 0, role: "region", "aria-label": "Ions of the family" }, el("table", { class: "flx-table" }, el("caption", { text: `Family of row ${r.id}` }),
            el("thead", {}, el("tr", {}, ...["m/z", "RT (min)", "Role"].map(h => el("th", { scope: "col", text: h })))),
            el("tbody", {}, ...f.members.map((/** @type {any} */ m) => el("tr", {}, el("td", { text: Number(m.mz).toFixed(4) }), el("td", { text: Number(m.rt).toFixed(2) }), el("td", { text: String(m.role) })))))));
        if (proofs && F.familyProofs) F.familyProofs(panel, { ...proofs, ions: f.members });
      }, (/** @type {any} */ e) => { panel.textContent = ""; panel.append(el("p", { class: "fl-note", role: "alert", text: "The family could not be read: " + (e && e.message || e) })); });
    } }],
  });

  /** the text `<id>.json` this browser kept for a step of the run (`mzlab/flow/`, where features.ms2_link and tp.pillars write it); null when there is none @param {string} id */
  const kept = F.keptText = async (/** @type {string} */ id) => {
    try {
      let d = await navigator.storage.getDirectory();
      for (const s of ["mzlab", "flow"]) d = await d.getDirectoryHandle(s);
      const h = await d.getFileHandle(id + ".json");
      return { label: id + ".json", text: async () => (await h.getFile()).text() };
    } catch (_) { return null; }
  };
  /** the JSON the run that made `item` wrote beside it (matched by the run, never by name): the `step` whose `port` the step holding `item` in its results feeds
   * (features.ms2_link on `table`, tp.pillars on `tp`); its result there, else the text this browser kept for it. null when the run has no such step or result
   * @param {any} item @param {string} step @param {string} port @param {RegExp} [ext] the label of the result (default `.json`; `quant.semi_estimate` writes a `.csv`) */
  const runMade = async (item, step, port, ext = /\.json$/i) => {
    const S = /** @type {any} */ (document.querySelector(".flx-list"))?.__flow || F.current, res = (S && S.results) || {}, from = Object.keys(res).find(id => (res[id] || []).includes(item));
    const inst = from && (S.plan.steps || []).find((/** @type {any} */ i) => String(i.step).split("@")[0] === step && String(F.refs(i, port)[0] || "").split(".")[0] === from);
    if (!inst) return null;
    const made = (res[inst.id] || []).find((/** @type {any} */ r) => ext.test(r.label) && r.text) || (ext.source.includes("json") ? await kept(inst.id) : null);
    return made ? { label: made.label, text: await made.text() } : null;
  };
  /** the error line of a file the session refused @param {any} e */
  const why = e => {
    const x = /** @type {any} */ (e), bare = x && typeof x.message === "string" && /^(err|error)\.[\w.]+$/.test(x.message) ? x.message : "";
    // an error that carries only its key as the message (a worker's) is still told in words
    return (x && x.key || bare) && G.I18N ? G.I18N.err({ error_key: x.key || bare, params: x.params }).message : String(x && x.message || x);
  };
  /** hands the links of the run (or the file picked beside the table, `item.links`) to the session; the line says which file and how many links, or why none is shown
   * (a file of another table: err.ms2links.table, and the table opens without links) @param {any} session @param {any} item @param {number} first a row id of the table @returns {Promise<string>} */
  const useLinks = async (session, item, first) => {
    const T = (/** @type {string} */ k, /** @type {any} */ p) => (G.I18N ? G.I18N.t(k, p) : k), got = item.links || await runMade(item, "features.ms2_link", "table").catch(() => null);
    if (!got) return "";
    try {
      await session.useLinks(got.text, first);
      return T("flow.ms2links.slotUsed", { name: got.label, n: (JSON.parse(got.text).links || []).length });
    } catch (e) { return T("flow.ms2links.slotFailed", { name: got.label }) + " " + why(e); }
  };
  /** the same for the pillars/1 of tp.pillars (the run's, or `item.pillars` picked beside the table): the link slot shows them; a file of another table says err.pillars.table
   * @param {any} session @param {any} item @param {number} first @returns {Promise<string>} */
  const usePillars = async (session, item, first) => {
    const T = (/** @type {string} */ k, /** @type {any} */ p) => (G.I18N ? G.I18N.t(k, p) : k), got = item.pillars || await runMade(item, "tp.pillars", "tp").catch(() => null);
    if (!got) return "";
    try {
      await session.usePillars(got.text, first);
      return T("flow.card.pil.slotUsed", { name: got.label, n: (JSON.parse(got.text).rows || []).length });
    } catch (e) { return T("flow.card.pil.slotFailed", { name: got.label }) + " " + why(e); }
  };
  /** the same for the CSV of quant.semi_estimate (the run's, or `item.semi`): the semi slot shows the estimate of the row, never calibrated; a CSV of another table says err.semi.table
   * @param {any} session @param {any} item @param {number} first @returns {Promise<string>} */
  const useSemi = async (session, item, first) => {
    const T = (/** @type {string} */ k, /** @type {any} */ p) => (G.I18N ? G.I18N.t(k, p) : k), got = item.semi || await runMade(item, "quant.semi_estimate", "table", /\.csv$/i).catch(() => null);
    if (!got) return "";
    try {
      await session.useSemi(got.text, first);
      return T("flow.card.semi.slotUsed", { name: got.label });
    } catch (e) { return T("flow.card.semi.slotFailed", { name: got.label }) + " " + why(e); }
  };

  /** «Traces for phone»: the `row_traces_set/1` of every row from the .mzidx of the series (Rust: `table_row_traces_set` in this browser, `feat/table` `row_traces_set` in the app, the bytes of
   * `mzlab-cli table row --id all --traces`). In this browser it is kept in OPFS beside the Flow's tables, where the phone viewer finds it without the picker; it is also downloaded
   * @param {any} session @param {string[]} names @param {string} label the table's file name */
  const tracesControl = (session, names, label) => {
    const { el } = F, T = (/** @type {string} */ k, /** @type {any} */ p) => (G.I18N ? G.I18N.t(k, p) : k), name = label.replace(/\.mzfeat$/i, "") + ".mztraces";
    const say = el("p", { class: "fl-note", role: "status", "data-traces": "say" });
    let job = "", tick = 0;
    const end = (/** @type {string} */ text) => { clearInterval(tick); job = ""; go.disabled = false; stop.hidden = true; say.textContent = text; };
    const run = async () => {
      const app = !!G.MZLAB_DESKTOP, pool = await enginePool();
      if (!pool) { say.textContent = T("phone.traces.noEngine"); return; }
      const me = job = "traces:" + Date.now(), t0 = performance.now();
      go.disabled = true; stop.hidden = false;
      // the engine answers once, at the end: the line counts the seconds so that a long series shows it is still working
      const tell = () => { say.textContent = T("phone.traces.working", { s: Math.round((performance.now() - t0) / 1000) }); };
      tell(); tick = window.setInterval(tell, 1000);
      try {
        const text = await pool.rowTracesSet({ table: session.bytes, samples: session.samples, sha: session.sha, ids: [], ppm: 0, paths: await F.indexPaths(names), job: me });
        if (job !== me) return;
        const bytes = new TextEncoder().encode(text);
        if (!app) await pool.fs.write("mzlab/flow/live/" + name, bytes.slice());
        G.ATTRIBUTIO_CORE.download(name, bytes, "application/x-ndjson");
        end(T(app ? "phone.traces.savedApp" : "phone.traces.saved", { name, n: JSON.parse(text.slice(0, text.indexOf("\n"))).rows }));
      } catch (e) { if (job === me) end(T("phone.traces.fail") + " " + why(e)); }
    };
    const go = F.btn("export", T("phone.traces.tip"), run, T("phone.traces.save")), stop = el("button", { type: "button", class: "fl-b", hidden: true, text: T("phone.traces.stop"), onclick: async () => {
      const me = job; if (!me) return;
      end(T("phone.traces.stopped"));
      if (!G.MZLAB_DESKTOP) (await F.runners.web.kit.getPool()).cancelJob(me);
    } });
    go.dataset.traces = "save"; stop.dataset.traces = "stop";
    return el("div", { class: "flw-traces" }, go, stop, say);
  };

  /** «Isotope fit»: the formula (several with `;`) against the MS1 at the apex of every row in every file with a peak, one row per row, file and formula
   * (`iso-fit-batch/1`; spectra: `table_row_iso_spectra` in this browser, `feat/table` `row_iso_spectra` in the app; the comparison: the `isofit` module or rpc
   * `isofit`; the bytes of `mzlab-cli table row --id all --traces --iso | mzlab-cli ion fit - --set formula=F,adduct=A`). CSV and Excel downloads of the same rows.
   * @param {any} session @param {string[]} names @param {number} pol @param {string} label the table's file name */
  const isoControl = (session, names, pol, label) => {
    const { el } = F, T = (/** @type {string} */ k, /** @type {any} */ p) => (G.I18N ? G.I18N.t(k, p) : k), base = label.replace(/\.mzfeat$/i, "");
    const f = el("input", { type: "text", "data-isob": "formula", "aria-label": T("flow.isob.formula"), placeholder: T("flow.isob.formula"), spellcheck: "false", autocomplete: "off" });
    const a = el("input", { type: "text", "data-isob": "adduct", "aria-label": T("flow.isob.adduct"), value: pol < 0 ? "[M-H]-" : "[M+H]+", size: "9", spellcheck: "false", autocomplete: "off" });
    const say = el("p", { class: "fl-note", role: "status", "data-isob": "say" }), out = el("div", { "data-isob": "rows" });
    /** @type {string} */ let spectra = "";
    const request = (/** @type {string} */ fmt) => `{"formula":${JSON.stringify(f.value.trim())},"adduct":${JSON.stringify(a.value.trim())},"format":"${fmt}",${spectra.trim().slice(1)}`;
    const engine = async () => { await G.loadScript("iso-overlay.js"); return G.ISOOVER; };
    const dl = (/** @type {string} */ fmt, /** @type {string} */ mime) => async () => { try { G.ATTRIBUTIO_CORE.download(`${base}.isotopes.${fmt}`, await (await engine()).bytes(request(fmt)), mime); } catch (e) { say.textContent = why(e); } };
    const csv = F.btn("export", T("flow.isob.csv"), dl("csv", "text/csv"), "CSV"), xlsx = F.btn("export", T("flow.isob.xlsx"), dl("xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"), "Excel");
    csv.hidden = xlsx.hidden = true;
    const run = async () => {
      if (!f.value.trim()) { say.textContent = T("flow.isob.noFormula"); f.focus(); return; }
      const pool = await enginePool();
      if (!pool) { say.textContent = T("phone.traces.noEngine"); return; }
      go.disabled = true; say.textContent = T("flow.isob.working");
      try {
        if (!spectra) spectra = await pool.rowIsoSpectra({ table: session.bytes, samples: session.samples, sha: session.sha, ids: [], paths: await F.indexPaths(names) });
        const b = JSON.parse(await (await engine()).text(request("json")));
        const th = [T("flow.isob.col.spectrum"), T("flow.isob.col.formula"), T("flow.isob.col.score"), T("flow.isob.col.found"), T("flow.isob.col.shift")].map(text => el("th", { text }));
        out.replaceChildren(el("table", { class: "tp", "data-isob": "table" }, el("tr", {}, ...th), ...b.rows.map((/** @type {any} */ r) => el("tr", {}, ...[r.spectrum, r.formula, r.score.toFixed(2), `${r.found}/${r.sticks}`, r.d_mz_ppm == null ? "" : r.d_mz_ppm.toFixed(1)].map(v => el("td", { text: String(v) }))))));
        say.textContent = T("flow.isob.done", { n: b.rows.length }); csv.hidden = xlsx.hidden = false;
      } catch (e) { say.textContent = T("flow.isob.fail") + " " + why(e); }
      go.disabled = false;
    };
    const go = F.btn("run", T("flow.isob.tip"), run, T("flow.isob.run"));
    go.dataset.isob = "run"; csv.dataset.isob = "csv"; xlsx.dataset.isob = "xlsx";
    return el("div", { class: "flw-isob" }, f, a, go, csv, xlsx, say, out);
  };

  /** the hooks of «Split isomers» (PIPEMOB): the table with a row for each isomer takes the place of this one, and «Undo split» brings it back. What was picked beside the table names its old
   * rows, so it does not follow @param {HTMLElement} host @param {any} item @param {HTMLElement[]} own the elements of this view */
  const isomerHooks = (host, item, own) => {
    const show = async (/** @type {any} */ it) => { own.forEach(e => e.remove()); await F.viewFor("table", it).open(host, it); /** @type {HTMLElement | null} */ (host.querySelector(it.split ? "#ft-mobu" : "#ft-mobi"))?.focus(); };
    if (item.split) return { split: { doc: item.split.doc, undo: () => show(item.split.from), save: async () => G.ATTRIBUTIO_CORE.download(item.label, new Uint8Array(await item.file.arrayBuffer()), "application/octet-stream") } };
    return { reopen: (/** @type {Uint8Array<ArrayBuffer>} */ bytes, /** @type {any} */ doc) => { const label = item.label.replace(/\.mzfeat$/i, "_isomers.mzfeat"); return show({ type: "table", label, file: new File([bytes], label), split: { doc, from: item } }); } };
  };

  F.registerView({ id: "feattable", title: "Feature table", types: ["table"], accepts: (/** @type {any} */ item) => !!item.file && /\.mzfeat$/i.test(item.label), open: async (/** @type {HTMLElement} */ host, /** @type {any} */ item) => {
    const { el } = F, say = el("p", { class: "fl-note", role: "status" }), box = el("div", { class: "tp flw-feat" });
    host.append(say, box);
    if (!ready()) { say.textContent = "The feature table needs the Tabui scripts of this page."; return; }
    try {
      say.textContent = "Reading the table…";
      const bytes = new Uint8Array(await item.file.arrayBuffer()), data = G.PIPEV.readFeat(bytes), { inputs, names, pol } = F.featMeta(data.meta);
      // the roles of the files come from the sample list of the plan; without it the table opens as before and the line says why
      const { cs, note } = F.samplesFor(F.current, names);
      const session = await G.PIPEQC.open({ base: G.QTOOLS.ctx.base, bytes, names, inputs, samples: cs, pol, pool: enginePool, paths: () => F.indexPaths(names) });
      const first = data.id ? data.id[0] : 1, links = data.rows ? await useLinks(session, item, first) : "", pil = data.rows ? await usePillars(session, item, first) : "", semi = data.rows ? await useSemi(session, item, first) : "";
      say.textContent = `${data.rows.toLocaleString("en")} rows in ${data.files} files.${note ? " " + note : ""}${links ? " " + links : ""}${pil ? " " + pil : ""}${semi ? " " + semi : ""}`;
      /** @type {any} */ let table = null;
      const fam = F.familyLoader(session, () => { if (table) table.redraw(); }), hooks = F.familyHooks(fam, { names, pol });
      hooks.extraCols = hooks.extraCols.concat(F.kineticCols(data));
      // the known background ions of the table (table.background): a column, a tab and a chip; the verdict is read once, when the table appears
      const bg = G.PIPEBG && F.bgTag ? F.bgTag(session, () => bestMs2(session, names, pol)) : null, bgh = bg && G.PIPEBG.hooks(bg, (/** @type {string} */ k, /** @type {any} */ q) => G.I18N.t(k, q));
      if (bgh) { hooks.extraCols = hooks.extraCols.concat(bgh.extraCols); hooks.extraTabs = (hooks.extraTabs || []).concat(bgh.extraTabs); }
      // the rows of one RT (features.companions of the run, or `item.companions` picked beside the table or made by the map): a column, a tab and a chip
      const comp = item.companions || await runMade(item, "features.companions", "table").catch(() => null), roots = comp ? F.rtGroups(JSON.parse(comp.text)) : null;
      if (roots) { const g = F.groupHooks(); hooks.extraCols = hooks.extraCols.concat(g.extraCols); hooks.extraTabs = (hooks.extraTabs || []).concat(g.extraTabs); }
      // the shown product rows of one formula (tp_table of a table with the tp.link block): one row per formula from the start, every peak one click away
      let tpd = null; if (data.meta && data.meta.tp && session.tpTable && F.formulaGroups) { try { tpd = await session.tpTable(); } catch (_) { /* a table without products has no formula groups */ } }
      const fgs = tpd ? F.formulaGroups(tpd) : null;
      if (fgs) { const g = F.formulaHooks(); hooks.extraCols = hooks.extraCols.concat(g.extraCols); hooks.extraTabs = (hooks.extraTabs || []).concat(g.extraTabs); }
      table = G.PIPET.mount(box, { ...hooks, ...isomerHooks(host, item, [say, box]), bg, session, names, kin: F.kineticOf(data, cs, names), groups: roots, fgroups: fgs, gt: (/** @type {string} */ k, /** @type {any} */ q) => G.I18N.t(k, q), gate: { ok: true, table: true }, say: (/** @type {any} */ e) => (say.textContent = why(e)), cs, ppm: () => 5, pol: () => pol, formula: "", levels: null, identsOf: () => [] });
      // with blanks in the list the filter «Not in blank» is on from the start
      const chip = /** @type {HTMLButtonElement | null} */ (box.querySelector('[data-fc="blank"]'));
      if (cs && chip && !chip.disabled && chip.getAttribute("aria-pressed") !== "true") chip.click();
      // the peaks in the blanks and, with a table.drift step on this table, the areas it did not correct: above the table, closed; a click on a feature opens its row
      const checks = el("div", {}), made = await runMade(item, "table.drift", "table").catch(() => null), doc = made && F.driftDoc(made.text), openRow = (/** @type {number} */ id) => table.openRow(id);
      if (cs) G.PIPEQCL.mount(checks, G.PIPEQCL.carryover(await session.qc("")), { key: "carryover", num: 3, open: openRow });
      if (doc) G.PIPEQCL.mount(checks, G.PIPEQCL.drift(doc), { key: "drift", num: 2, open: openRow });
      box.prepend(checks);
      // the ms2links/1 of features.ms2_link for this table, chosen beside it: the view opens again with it
      const T = (/** @type {string} */ k) => (G.I18N ? G.I18N.t(k) : k), pick = el("input", { type: "file", hidden: true, accept: ".json", "aria-label": T("flow.ms2links.slotChoose"), "data-ms2links": "pick", onchange: async (/** @type {any} */ e) => {
        const f = e.target.files && e.target.files[0]; if (!f) return;
        item.links = { label: f.name, text: await f.text() }; F.openResult(item);
      } });
      // the pillars/1 of tp.pillars for this table, chosen beside it, the same way
      const pickP = el("input", { type: "file", hidden: true, accept: ".json", "aria-label": T("flow.card.pil.slotChoose"), "data-pillars": "pick", onchange: async (/** @type {any} */ e) => {
        const f = e.target.files && e.target.files[0]; if (!f) return;
        item.pillars = { label: f.name, text: await f.text() }; F.openResult(item);
      } });
      // the companions/1 of features.companions for this table, chosen beside it; or, where the map made the table, the step run from here
      const pickC = el("input", { type: "file", hidden: true, accept: ".json", "aria-label": T("flow.grp.pick"), "data-companions": "pick", onchange: async (/** @type {any} */ e) => {
        const f = e.target.files && e.target.files[0]; if (!f) return;
        item.companions = { label: f.name, text: await f.text() }; F.openResult(item);
      } });
      const runC = item.groupRun && !roots ? [el("button", { type: "button", class: "fl-b", "data-companions": "run", title: T("flow.grp.run.title"), text: T("flow.grp.run"), onclick: () => item.groupRun() })] : [];
      box.append(...runC, pickC, F.btn("import", T("flow.grp.pick"), () => pickC.click(), T("flow.grp.pickShort")), pick, F.btn("import", T("flow.ms2links.slotChoose"), () => pick.click(), T("flow.ms2links.slotPick")), pickP, F.btn("import", T("flow.card.pil.slotChoose"), () => pickP.click(), T("flow.card.pil.slotPick")), tracesControl(session, names, item.label), isoControl(session, names, pol, item.label), F.legend({ levels: true })); F.watchRows(box, "feattable");
    } catch (e) { say.textContent = "Feature table: " + why(e); }
  } });
})();
