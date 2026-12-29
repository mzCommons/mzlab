// @ts-check
// Two lists of the quality control of a feature table (window.PIPEQCL), shared by mzFinder and Flow: the features with a peak in a blank (`qc/2.blank_peaks`) and the areas the drift correction left
// as they were (`deriva/1.uncorrected`). The numbers and the reasons are the engine's: here they get file names, an order and words. Each list is closed at first and draws its rows when it opens.
(() => {
  "use strict";
  const G = /** @type {any} */ (globalThis), STEP = 200;
  const REASON = /** @type {Record<string, string>} */ ({ too_few_qc: "Too few QC peaks in this batch", outside_qc: "Injected outside the QC peaks of this feature", curve_not_positive: "The QC curve falls to zero or below" });
  /** @typedef {{ title: string, tip: string, head: string[], rows: { id: number, cells: string[] }[] }} QcList */

  const pct = (/** @type {number} */ v) => v.toLocaleString("en", { maximumFractionDigits: 2 }) + "%";      // the engine gives two decimals
  /** the features with a peak in a blank, the largest share of the injection before it first; those without a peak before it last. A report saved by an earlier version has no list @param {any} q a `qc/2` @returns {QcList} */
  const carryover = q => {
    const name = (/** @type {number | null} */ k) => (k == null ? "" : String(q.file[k]?.file ?? "")), share = (/** @type {any} */ p) => (p.carryover_pct == null ? -1 : p.carryover_pct);
    const rows = [...(q.blank_peaks || [])].sort((a, b) => share(b) - share(a) || (b.area || 0) - (a.area || 0) || a.id - b.id);
    return { title: "Possible carryover", tip: "Blank area divided by the area before it. Similar in every blank: a contaminant.", head: ["Feature", "Blank", "Injection before", "% of that area"],
      rows: rows.map(p => ({ id: p.id, cells: [name(p.column), name(p.previous_column), p.position === 0 ? "order not known" : p.carryover_pct == null ? "no peak before" : pct(p.carryover_pct)] })) };
  };
  /** the measured areas without a drift factor, in the order of the engine (row, batch) @param {any} d a `deriva/1` @returns {QcList} */
  const drift = d => ({ title: "Areas not corrected", tip: "Measured areas that the drift correction left as they were.", head: ["Feature", "Batch", "Areas", "Reason"],
    rows: (d.uncorrected || []).map((/** @type {any} */ u) => ({ id: u.id, cells: [String(u.batch), String(u.files), REASON[u.reason] || String(u.reason)] })) });

  const css = `.qck{margin:6px 0}.qck summary{cursor:pointer;min-height:24px;width:fit-content}.qck-w{max-height:min(320px,50vh);overflow:auto;max-width:100%;width:fit-content}.qck table{border-collapse:collapse;font-size:12px}`
    + `.qck th,.qck td{padding:3px 10px;text-align:left;white-space:nowrap;font-weight:400}.qck thead th{position:sticky;top:0;background:var(--panel);color:var(--ink);font-weight:600}.qck .n{text-align:right;font-variant-numeric:tabular-nums}`
    + `.qck button{min-height:24px;min-width:44px;font:inherit;text-align:left}@media (pointer:coarse){.qck button,.qck summary{min-height:44px;align-content:center}}`;
  /** @param {string} tag @param {Record<string, string>} [at] @param {string} [text] */
  const node = (tag, at = {}, text = "") => { const e = document.createElement(tag); for (const [k, v] of Object.entries(at)) e.setAttribute(k, v); if (text) e.textContent = text; return e; };

  /** adds the list to `host`, or nothing when it is empty. `num` = the column of numbers; `open(id)` shows a feature (false: the filters of the table hide it), without it the ids are text
   * @param {HTMLElement} host @param {QcList} list @param {{ key: string, num: number, open?: (id: number) => Promise<boolean> | boolean }} o */
  function mount(host, list, o) {
    if (!list.rows.length) return null;
    if (!document.getElementById("qck-css")) { const c = node("style", { id: "qck-css" }, css); document.head.append(c); }
    const box = node("details", { class: "qck", "data-qck": o.key }), wrap = node("div", { class: "qck-w", tabindex: "0", role: "region", "aria-label": list.title });
    const table = node("table"), body = node("tbody"), head = node("tr"), more = node("button", { type: "button" }), say = node("p", { class: "mut", role: "status" });
    const cell = (/** @type {number} */ k) => (k === o.num ? { class: "n" } : /** @type {Record<string, string>} */ ({}));
    list.head.forEach((h, k) => head.append(node("th", { scope: "col", ...cell(k) }, h)));
    const thead = node("thead"); thead.append(head); table.append(thead, body); wrap.append(table);
    let shown = 0;
    const draw = () => {
      const part = document.createDocumentFragment();
      for (const r of list.rows.slice(shown, shown + STEP)) {
        const tr = node("tr"), id = node("th", { scope: "row" }, o.open ? "" : String(r.id));
        if (o.open) id.append(node("button", { type: "button", "data-row": String(r.id), title: `Open feature ${r.id}` }, String(r.id)));
        tr.append(id, ...r.cells.map((c, k) => node("td", cell(k + 1), c))); part.append(tr);
      }
      body.append(part); shown = Math.min(shown + STEP, list.rows.length);
      more.hidden = shown >= list.rows.length; more.textContent = `Show more (${(list.rows.length - shown).toLocaleString("en")} left)`;
    };
    more.addEventListener("click", () => {
      const from = shown; draw();
      if (more.hidden) /** @type {HTMLElement | null} */ (body.children[from]?.querySelector("button") || wrap).focus();
    });
    body.addEventListener("click", async e => {
      const b = /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (e.target).closest("button[data-row]")); if (!b || !o.open) return;
      say.textContent = await o.open(Number(b.dataset.row)) ? "" : `The filters of the table hide feature ${b.dataset.row}.`;
    });
    box.addEventListener("toggle", () => { if (!shown) draw(); });
    box.append(node("summary", { title: list.tip }, `${list.title} (${list.rows.length.toLocaleString("en")})`), wrap, more, say); more.hidden = true;
    host.append(box);
    return box;
  }

  G.PIPEQCL = { carryover, drift, mount };
})();
