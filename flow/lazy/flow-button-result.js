// @ts-check
// The table module supplies identities, levels, peak states and values in engine order.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node, button, save } = U;
  /** @param {any} F @param {string} path @param {string} samples */
  async function attribution(F, path, samples) {
    const ctx = await F.tpCtx("feat-worker.js");
    const url = (/** @type {string} */ name) => new URL("wasm-feat/" + name, ctx.base).href;
    const { table } = await (await fetch(url("manifest.json"))).json();
    const mod = await import(/* webpackIgnore: true */ url(table.js));
    await mod.default({ module_or_path: url(table.wasm) });
    const pool = await F.runners.web.kit.getPool();
    const data = await pool.fs.read("mzlab/flow/batch/" + path);
    const read = (/** @type {any} */ _, /** @type {number} */ off, /** @type {number} */ len) => data.subarray(off, off + len);
    return JSON.parse(mod.table_attrib(read, data.length, samples, "{}"));
  }
  /** @param {HTMLElement} host @param {any} doc */
  function table(host, doc) {
    const filters = node("div"), view = node("div");
    const checks = new Map(doc.review.map((/** @type {any} */ r) => [r.id, r]));
    const measures = new Map(doc.measures.map((/** @type {any} */ r) => [r.id, r.cells]));
    host.append(filters, view);
    /** @param {any[]} rows */
    function draw(rows) {
      const grid = document.createElement("table");
      const head = grid.createTHead().insertRow();
      for (const text of [I18N.t("flow.start.signal"), I18N.t("flow.start.level"), I18N.t("flow.start.retention.time"), I18N.t("flow.start.area"), I18N.t("flow.start.detected"), I18N.t("flow.start.tp")]) {
        const h = node("th", text);
        h.scope = "col";
        head.append(h);
      }
      const body = grid.createTBody();
      let limit = 0;
      /** @type {HTMLTableRowElement | null} */ let expanded = null;
      /** @type {HTMLButtonElement | null} */ let active = null;
      const more = button(I18N.t("flow.start.show.more"), page);
      view.replaceChildren(grid, more);
      function page() {
        for (const r of rows.slice(limit, limit + 100)) {
          const tr = body.insertRow();
          tr.dataset.uid = r.row_uid;
          const show = button(r.name, () => {
            expanded?.remove();
            active?.setAttribute("aria-expanded", "false");
            if (active === show) { active = expanded = null; return; }
            active = show;
            show.setAttribute("aria-expanded", "true");
            expanded = body.insertRow(tr.sectionRowIndex + 1);
            const cell = expanded.insertCell();
            cell.colSpan = head.cells.length;
            cell.append(node("p", I18N.t("flow.start.row") + r.row_uid), node("p", I18N.t("flow.start.alternatives") + (r.alternatives.join(", ") || "—")));
            cell.append(node("p", I18N.t("flow.start.blank.ratio") + (r.blank_ratio ?? "—")));
            for (const [i, c] of (measures.get(r.id) || []).entries()) {
              cell.append(node("div", [doc.files[i].file, c.state, c.area ?? "—"].join(" · ")));
            }
          });
          show.setAttribute("aria-expanded", "false");
          tr.insertCell().append(show);
          for (const v of [r.level, r.rt, r.area, r.detected + "/" + r.files, r.tp]) tr.insertCell().textContent = String(v ?? "—");
        }
        limit += 100;
        more.hidden = limit >= rows.length;
      }
      page();
    }
    /** @param {string} name @param {(r:any)=>boolean} match */
    function tab(name, match) {
      const rows = doc.rows.filter(match);
      const b = button(name + " (" + rows.length + ")", () => {
        for (const el of filters.children) el.setAttribute("aria-pressed", String(el === b));
        draw(rows);
      });
      b.setAttribute("aria-pressed", String(!filters.children.length));
      filters.append(b);
    }
    tab(I18N.t("flow.start.all"), () => true);
    tab(I18N.t("flow.start.highlighted"), r => !!r.highlighted);
    tab(I18N.t("flow.start.to.check"), r => !!r.to_check || !!checks.get(r.id)?.reason);
    tab(I18N.t("flow.start.tp"), r => r.tp === "tp");
    draw(doc.rows);
  }
  /** @param {HTMLElement} host @param {any} result @param {any} F @param {any[]} plans */
  U.results = async (host, result, F, plans) => {
    host.append(button(I18N.t("flow.start.save.batch.report"), () => save("batch.json", result.json)));
    for (const g of result.doc.groups) {
      host.append(node("h3", g.group + " · " + g.state));
      for (const f of g.files) if (f.state !== "done") host.append(node("p", [f.file, f.state, f.error_key].join(" · ")));
      const group = result.groups.find((/** @type {any} */ x) => x.group === g.group);
      for (const f of group?.files || []) host.append(button(I18N.t("flow.start.save") + f.name, () => save(f.name, f.text)));
      if (!g.table) continue;
      try {
        const doc = await attribution(F, g.table.file, plans.find(p => p.id === g.group).samples);
        if (!host.isConnected) return;
        table(host, doc);
      } catch (error) { host.append(node("p", I18N.t("flow.start.cannot.read.attribution") + String(error))); }
    }
  };
})();
