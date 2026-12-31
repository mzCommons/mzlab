// @ts-check
// Flow (administrator mode): the sortable result table of the report views (covariate/1, removal/1): header buttons with aria-sort, missing values last, the first
// 500 lines with a button for the rest, and rows moved rather than rebuilt so what is open inside them stays open.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const MAX_ROWS = 500;
  const T = (/** @type {string} */ k, /** @type {any} */ p) => { const I = /** @type {any} */ (globalThis).I18N; return I ? I.t(k, p) : k; };
  const finite = (/** @type {any} */ n) => n !== null && n !== undefined && Number.isFinite(Number(n));

  /** `cols`: { key, label (a key), num, text(line), sort?(line), cell?(line): a node instead of the text }; `keys`: the texts of the view (rows, showAll, sortedUp, sortedDown, label);
   * the first column is the one sorted at first. `id(line)` marks the row, `mark` the region (data-<mark>="rows").
   * @param {HTMLElement} host @param {{ cols: any[], lines: any[], keys: Record<string, string>, id: (l: any) => string, mark: string, label: string }} opt */
  F.sortable = (host, { cols, lines, keys, id, mark, label }) => {
    const { el } = F;
    /** @type {{ key: string, dir: number }} */
    let sort = { key: cols[0].key, dir: 1 };
    let all = false;
    const made = /** @type {Map<any, HTMLElement>} */ (new Map());
    const body = el("tbody", {}), caption = el("caption", { text: "" }), more = el("p", { class: "fl-note" }), said = el("p", { class: "fl-note", role: "status" }), heads = /** @type {Map<string, HTMLElement>} */ (new Map());
    const row = (/** @type {any} */ l) => {
      let tr = made.get(l);
      if (!tr) made.set(l, (tr = el("tr", { "data-id": id(l) }, ...cols.map(k => (k.cell ? el("td", { class: k.num ? "num" : "" }, k.cell(l)) : el("td", { class: k.num ? "num" : "", text: k.text(l) }))))));
      return /** @type {HTMLElement} */ (tr);
    };
    const draw = () => {
      const col = cols.find(k => k.key === sort.key), f = col && col.sort;
      const order = f ? lines.slice().sort((a, b) => (finite(f(a)) && finite(f(b)) ? sort.dir * (f(a) - f(b)) : Number(finite(f(b))) - Number(finite(f(a))))) : lines;
      const shown = all ? order : order.slice(0, MAX_ROWS);
      caption.textContent = T(keys.rows, { shown: shown.length, total: order.length });
      body.replaceChildren(...shown.map(row));
      more.replaceChildren(...(shown.length < order.length ? [F.btn("table", T(keys.showAll, { total: order.length }), () => { all = true; draw(); }, T(keys.showAll, { total: order.length }))] : []));
      for (const [k, th] of heads) if (sort.key === k) th.setAttribute("aria-sort", sort.dir === 1 ? "ascending" : "descending"); else th.removeAttribute("aria-sort");
    };
    const head = cols.map(k => {
      const th = el("th", { scope: "col" });
      if (!k.sort) { th.textContent = T(k.label); return th; }
      th.append(el("button", { type: "button", class: "fl-b", "data-sort": k.key, text: T(k.label), onclick: () => {
        sort = { key: k.key, dir: sort.key === k.key ? -sort.dir : 1 };
        draw();
        said.textContent = T(sort.dir === 1 ? keys.sortedUp : keys.sortedDown, { column: T(k.label) });
      } }));
      heads.set(k.key, th);
      return th;
    });
    host.append(el("div", { class: "flx-tablewrap", tabindex: 0, role: "region", "aria-label": T(keys.label, { label }), ["data-" + mark]: "rows" }, el("table", { class: "flx-table" }, caption, el("thead", {}, el("tr", {}, ...head)), body)), more, said);
    draw();
  };
})();
