// @ts-check
// Flow (administrator mode): the view of a pair/1 (features.pair): one line per pair with the neutral mass, the mass error (Da and ppm), the RT difference, the rule and `mutual`, then the rows
// left without a partner on each side. The columns neutral mass and |RT difference| sort. It only shows what the step wrote (the CSV and the document stay the files of the run); every text is a `flow.pair.*` key.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const { fixed: fx } = F;
  const MAX_ROWS = 500;
  const T = (/** @type {string} */ k, /** @type {any} */ p) => { const I = /** @type {any} */ (globalThis).I18N; return I ? I.t(k, p) : k; };
  /** @type {{ key: string, label: string, text: (p: any) => string, num: boolean, sort?: (p: any) => number }[]} */
  const COLS = [
    { key: "pos", label: "flow.pair.col.pos", text: p => String(p.pos), num: false },
    { key: "neg", label: "flow.pair.col.neg", text: p => String(p.neg), num: false },
    { key: "rule", label: "flow.pair.col.rule", text: p => String(p.rule), num: false },
    { key: "mass", label: "flow.pair.col.mass", text: p => fx(p.neutral_mass, 5), num: true, sort: p => Number(p.neutral_mass) },
    { key: "err_da", label: "flow.pair.col.errDa", text: p => fx(p.err_da, 5), num: true },
    { key: "err_ppm", label: "flow.pair.col.errPpm", text: p => fx(p.err_ppm, 2), num: true },
    { key: "rt_pos", label: "flow.pair.col.rtPos", text: p => fx(p.rt_pos, 2), num: true },
    { key: "rt_neg", label: "flow.pair.col.rtNeg", text: p => fx(p.rt_neg, 2), num: true },
    { key: "drt", label: "flow.pair.col.drt", text: p => fx(p.drt, 2), num: true, sort: p => Math.abs(Number(p.drt)) },
    { key: "mutual", label: "flow.pair.col.mutual", text: p => T(p.mutual ? "flow.pair.yes" : "flow.pair.no"), num: false },
  ];

  /** the table of the rows without a partner of one side @param {HTMLElement} host @param {any[]} rows @param {string} captionKey @param {string} side */
  const unmatched = (host, rows, captionKey, side) => {
    const { el } = F, caption = T(captionKey, { n: rows.length });
    if (!rows.length) { host.append(el("p", { class: "fl-note", "data-pair": "unmatched-" + side, text: `${caption} (${T("flow.pair.unmatchedNone")})` })); return; }
    host.append(el("div", { class: "flx-tablewrap", tabindex: 0, role: "region", "aria-label": caption, "data-pair": "unmatched-" + side }, el("table", { class: "flx-table" }, el("caption", { text: caption }),
      el("thead", {}, el("tr", {}, ...["flow.pair.col.id", "flow.pair.col.mz", "flow.pair.col.rt"].map(k => el("th", { scope: "col", text: T(k) })))),
      el("tbody", {}, ...rows.map(r => el("tr", {}, el("td", { text: String(r.id) }), el("td", { class: "num", text: fx(r.mz, 4) }), el("td", { class: "num", text: fx(r.rt, 2) })))))));
  };

  /** the view of a pair/1 document @param {HTMLElement} host @param {any} item */
  const open = async (host, item) => {
    const { el } = F;
    let doc = null;
    try { doc = JSON.parse(await item.text()); } catch (_) { /* told below */ }
    if (!doc || doc.schema !== "pair/1" || !Array.isArray(doc.pairs)) { host.append(el("p", { class: "fl-note", role: "alert", text: T("flow.pair.wrong", { label: item.label }) })); return; }
    const c = doc.counts || {}, p = doc.params || {}, pairs = /** @type {any[]} */ (doc.pairs);
    host.append(el("p", { class: "fl-note", "data-pair": "counts", text: T("flow.pair.counts", { pairs: pairs.length, mutual: c.mutual ?? 0, pos_rows: c.pos_rows ?? 0, neg_rows: c.neg_rows ?? 0 }) }),
      el("p", { class: "fl-note", "data-pair": "rule", text: T("flow.pair.rule", { mass_tol: p.mass_tol, mass_unit: p.mass_unit === "da" ? "Da" : p.mass_unit, rt_tol: p.rt_tol, pos_adducts: p.pos_adducts, neg_adducts: p.neg_adducts }) }),
      el("p", { class: "fl-note", text: T("flow.pair.files") }));
    /** the sort in force: a column key and 1 / -1, or none (the order of the file) @type {{ key: string, dir: number } | null} */
    let sort = null, all = false;
    const body = el("tbody", {}), caption = el("caption", { text: "" }), more = el("p", { class: "fl-note" }), heads = /** @type {Map<string, HTMLElement>} */ (new Map());
    const draw = () => {
      const col = sort && COLS.find(k => k.key === sort.key), order = pairs.slice();
      if (col && col.sort && sort) { const f = col.sort, d = sort.dir; order.sort((a, b) => d * (f(a) - f(b))); }
      const shown = all ? order : order.slice(0, MAX_ROWS);
      caption.textContent = T("flow.pair.pairs", { shown: shown.length, total: order.length });
      body.replaceChildren(...shown.map(r => el("tr", { "data-pos": String(r.pos), "data-neg": String(r.neg) }, ...COLS.map(k => el("td", { class: k.num ? "num" : "", text: k.text(r) })))));
      more.replaceChildren(...(shown.length < order.length ? [F.btn("table", T("flow.pair.showAll", { total: order.length }), () => { all = true; draw(); }, T("flow.pair.showAll", { total: order.length }))] : []));
      for (const [k, th] of heads) th.setAttribute("aria-sort", sort && sort.key === k ? (sort.dir === 1 ? "ascending" : "descending") : "none");
    };
    const head = COLS.map(k => {
      const th = el("th", { scope: "col" });
      if (k.sort) {
        th.append(el("button", { type: "button", class: "fl-b", title: T("flow.pair.sortTip"), "data-sort": k.key, text: T(k.label), onclick: () => {
          sort = !sort || sort.key !== k.key ? { key: k.key, dir: 1 } : sort.dir === 1 ? { key: k.key, dir: -1 } : null;
          draw();
        } }));
        heads.set(k.key, th);
      } else th.textContent = T(k.label);
      return th;
    });
    if (!pairs.length) host.append(el("p", { class: "fl-note", "data-pair": "none", text: T("flow.pair.none") }));
    else {
      host.append(el("div", { class: "flx-tablewrap", tabindex: 0, role: "region", "aria-label": T("flow.pair.pairsLabel", { label: item.label }), "data-pair": "pairs" }, el("table", { class: "flx-table" }, caption, el("thead", {}, el("tr", {}, ...head)), body)), more);
      draw();
    }
    const un = doc.unmatched || {};
    unmatched(host, un.pos || [], "flow.pair.unmatchedPos", "pos"); unmatched(host, un.neg || [], "flow.pair.unmatchedNeg", "neg");
  };

  F.registerView({ id: "pair", get title() { return T("flow.pair.title"); }, types: ["report"], accepts: (/** @type {any} */ item) => /(^|\.)pair\.json$/i.test(item.label), open });
  // the run report view takes any .json of the type: this one, which takes only a .pair.json, must be asked first
  F.VIEWS.unshift(/** @type {any} */ (F.VIEWS.pop()));

  /** the files a web run of a features.pair step kept in OPFS (`mzlab/flow/<id>.csv` and `<id>.pair.json`, written by flow-web-pair.js), as result items; none when the step has not run in this browser @param {string} id */
  const kept = async id => {
    const out = /** @type {any[]} */ ([]);
    try {
      let d = await navigator.storage.getDirectory();
      for (const s of ["mzlab", "flow"]) d = await d.getDirectoryHandle(s);
      for (const [name, type] of /** @type {[string, string][]} */ ([[id + ".pair.json", "report"], [id + ".csv", "report"]])) {
        let h; try { h = await d.getFileHandle(name); } catch (_) { continue; }
        out.push({ type, label: name, text: async () => (await h.getFile()).text() });
      }
    } catch (_) { /* nothing kept yet */ }
    return out;
  };

  // the block of a «Pair polarities» node: the two files of the last run in this browser, one button each
  F.extraResults.push((/** @type {any} */ S, /** @type {any} */ node) => {
    const id = (node.ids || []).find((/** @type {string} */ i) => { const inst = F.instanceOf(S.plan, i); return inst && String(inst.step).split("@")[0] === "features.pair"; });
    if (!id) return null;
    const { el } = F, slot = el("div", { class: "fl-results", "data-pair": "kept" });
    kept(id).then(items => { for (const item of items) slot.append(F.btn("file", T("flow.pair.open", { name: item.label }), () => { S.results = S.results || {}; S.results[id] = [...(S.results[id] || []).filter((/** @type {any} */ r) => r.label !== item.label), item]; F.openResult(item); }, item.label)); });
    return slot;
  });
})();
