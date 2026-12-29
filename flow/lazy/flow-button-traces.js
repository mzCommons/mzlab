// @ts-check
// The evidence of one row of the Flow results: the signal in every file with the spectra at its top, and the MS2 spectrum against the library spectrum of a candidate when the run had a library.
// The engine chooses the spectra and the shared peaks (`row_traces/2`, `libmatch/1`); the mirror is the one of the Libraries window.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, button } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.traces.${key}`, params);
  /** The fragment windows (Da) of a search that sets none, as flowmatch/resolution.rs writes them. */
  const FRAG_DA = { unit: 0.5, hr: 0.02 }, PRECURSOR_DA = 0.7;
  /** How many candidates can be compared. */
  const MOST = 5;

  /** The worker of the libraries of one run: they are read at the first row that needs them. @param {{ name: string, text: string }[]} libraries */
  function matcher(libraries) {
    const w = new Worker(new URL("mzfinder/lazy/worker-flow-mirror.js", G.QTOOLS.ctx.base), { type: "module" }), waits = new Map();
    let last = 0;
    const fail = () => { for (const { reject } of waits.values()) reject(Error(t("libraryFailed"))); waits.clear(); };
    w.onerror = fail;
    w.onmessage = ({ data }) => {
      const { resolve, reject } = waits.get(data.id);
      waits.delete(data.id);
      if (data.error) reject(Error(t("libraryFailed"))); else resolve(JSON.parse(data.text));
    };
    const sent = Promise.all(libraries.map(async l => ({ name: l.name, bytes: await U.libraryBytes(l) }))).then(files => w.postMessage({ libraries: files }, files.map(f => f.bytes.buffer)));
    return async (/** @type {any} */ request) => {
      await sent.catch(() => { throw Error(t("libraryFailed")); });
      return new Promise((resolve, reject) => { waits.set(++last, { resolve, reject }); w.postMessage({ id: last, request: JSON.stringify(request) }); });
    };
  }
  /** @type {WeakMap<any[], (request: any) => Promise<any>>} */
  const matchers = new WeakMap();

  /** The library search of the plan for one spectrum. @param {any} F @param {any} o @param {any} ms2 @param {number} pol */
  async function request(F, o, ms2, pol) {
    const step = F.registry((await G.QTOOLS.flowBoot(G.QTOOLS.ctx)).lists).byId.get("table.match"), algorithm = F.effective(o.search, step).algorithm?.id;
    const p = { ...F.defaults(o.search, step, true), ...o.search.params }, wide = p.precursor_da || (o.unit ? PRECURSOR_DA : 0), frag = p.tol_da || (o.unit ? FRAG_DA.unit : FRAG_DA.hr);
    // a window that held an isotope peak of the ion: the engine joins the isotope peaks of the fragments, as in the run
    const window = ms2.window ? { acquisition: "DDA", window_lo: ms2.window[0], window_hi: ms2.window[1], charge: ms2.charge || undefined } : {};
    return { ...window, prec: ms2.prec, pol, mz: ms2.mz, it: ms2.y, tol: wide || p.precursor_ppm, tol_unit: wide ? "da" : "ppm", frag_da: frag, frag_ppm: p.tol_ppm || 0, top: 15, mode: algorithm === "modified_cosine" ? "analog" : "exact" };
  }
  /** The best library spectrum of each candidate: the ones the row names, then the others of the search in the order of the engine. A search that keeps only some entries leaves the others out.
   * @param {any} doc a libmatch/1 @param {{ name: string, entry?: string }[]} names @param {any} params of the search */
  function candidates(doc, names, params) {
    const same = (/** @type {any} */ a, /** @type {any} */ b) => !!a && !!b && String(a).toLowerCase() === String(b).toLowerCase();
    const first = /** @type {any[]} */ ([]), rest = /** @type {any[]} */ ([]), kept = Object.keys(params).some(k => k.endsWith("_contains") && params[k]);
    for (const c of doc.compounds) {
      const s = c.spectra.find((/** @type {any} */ x) => names.some(n => same(n.entry, x.accession)))
        || c.spectra.find((/** @type {any} */ x) => names.some(n => same(n.name, x.name || c.name)));
      const chosen = s || (!kept && c.spectra[0]);
      if (chosen) (s ? first : rest).push({ ...chosen, name: chosen.name || c.name, compound: c });
    }
    return [...first, ...rest].slice(0, MOST);
  }
  /** The two spectra on one axis; the shared peaks are the pairs of the engine. @param {HTMLElement} box @param {any} doc @param {any} s @param {any} o @param {number} prec */
  function mirror(box, doc, s, o, prec) {
    const canvas = document.createElement("canvas"), { mz, it } = doc.query;
    canvas.className = "flow-mirror";
    const pairs = s.pairs.map((/** @type {any} */ p) => [mz.indexOf(p.query_mz), s.library_mz.indexOf(p.library_mz), p.kind === "shifted" ? 1 : 0, p.frag_df]);
    box.replaceChildren(canvas);
    const draw = () => {
      if (!canvas.clientWidth) return;
      G.LIB.mirror(canvas, { mz, it, hr: !o.unit, prec, frag: o.unit ? FRAG_DA.unit : FRAG_DA.hr }, { mz: s.library_mz, it: s.library_it, prec: s.library_prec, name: s.name, shared: s.matched, spec: s.specific, pairs });
      /** @type {any} */ (canvas)._tdBtn?.remove();      // the table of its peaks stays on the figure, for keys and the menu
    };
    draw();
    new ResizeObserver(draw).observe(canvas);
  }
  /** The candidates of the row against its spectrum. Says why there is nothing to compare. @param {HTMLElement} box @param {any} F @param {any} o @param {any} traces @param {{ name: string, entry?: string }[]} names */
  async function compared(box, F, o, traces, names) {
    if (!names.length || !o.search) return;
    if (!o.libraries?.length) { box.append(node("p", t("noLibrary"))); return; }
    if (!matchers.has(o.libraries)) matchers.set(o.libraries, matcher(o.libraries));
    const search = /** @type {any} */ (matchers.get(o.libraries)), query = await request(F, o, traces.ms2, traces.polarity || 0);
    const doc = await search(query), found = candidates(doc, names, o.search.params || {});
    if (!found.length) { box.append(node("p", t("noMatch"))); return; }
    const pick = node("div"), view = node("div");
    pick.setAttribute("role", "group");
    pick.setAttribute("aria-label", t("compare"));
    const side = box.closest(".flow-one")?.querySelector(".flow-id"), card = node("section");
    card.className = "flow-match-card";
    const tools = import(/* webpackIgnore: true */ new URL("libreria-flow-match.js", G.QTOOLS.ctx.base).href);
    const choose = (/** @type {any} */ s) => {
      for (const [i, b] of [...pick.children].entries()) b.setAttribute("aria-pressed", String(found[i] === s));
      mirror(view, doc, s, o, traces.ms2.prec);
      const slot = node("div");
      card.replaceChildren(slot);
      tools.then(m => {
        if (slot.isConnected) m.flowMatch(slot, doc, s, query, search, traces);
      }).catch(() => { slot.textContent = t("toolsFailed"); });
    };
    if (found.length > 1) pick.append(...found.map((/** @type {any} */ s) => button(s.name, () => choose(s))));
    box.append(node("h3", t("title")), pick, view);
    (side || box).append(card);
    choose(found[0]);
  }

  /** The signal and the spectra of a row, read once from the indexes of the run. The other files are away when the run was opened without them.
   * @param {any} F @param {{ files: string[], samples: string, unit: boolean, table: () => Promise<Uint8Array>, row: (id: number) => Promise<any>, libraries?: any[], search: any }} o `search` is the table.match step of the plan
   * @param {any} row @returns {Promise<{ away?: string[], doc?: any, peak?: any }>} */
  async function read(F, o, row) {
    const { paths, away } = await U.programs.indexes(F, o.files);
    if (away.length) return { away };
    await G.TPLAZY.whenLoaded();
    const { pool } = await F.batch.tables(), table = await o.table();
    const doc = JSON.parse(await pool.rowTraces({ table, samples: o.samples, sha: await G.UNT.sha256Hex(table), id: row.id, ppm: 0, paths }));
    return { doc, peak: G.PIPEQC.peakOf(await o.row(row.id)) };
  }
  U.traces = { read, compared };
})();
