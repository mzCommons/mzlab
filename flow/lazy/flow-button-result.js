// @ts-check
// The table module supplies identities, levels, peak states and values in engine order.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node, button, save } = U;
  /** @param {any} F @param {string} path @param {string} samples @param {string} annot */
  async function attribution(F, path, samples, annot) {
    const ctx = await F.tpCtx("feat-worker.js");
    const url = (/** @type {string} */ name) => new URL("wasm-feat/" + name, ctx.base).href;
    const { table } = await (await fetch(url("manifest.json"))).json();
    const mod = await import(/* webpackIgnore: true */ url(table.js));
    await mod.default({ module_or_path: url(table.wasm) });
    const pool = await F.runners.web.kit.getPool();
    const data = await pool.fs.read("mzlab/flow/batch/" + path);
    const read = (/** @type {any} */ _, /** @type {number} */ off, /** @type {number} */ len) => data.subarray(off, off + len);
    return JSON.parse(mod.table_attrib(read, data.length, samples, annot ? JSON.stringify({ annot }) : "{}"));
  }
  // Keep the engine's row IDs and order. Only the current group's annot.level output applies.
  /** @param {any[]} files */
  function annotation(files) {
    const outputs = files.filter(f => /^\s*\{\s*"format"\s*:\s*"annot\/1"/.test(f.text));
    return outputs.length === 1 ? outputs[0].text : "";
  }
  /** @param {string} state */
  function statusText(state) {
    switch (state) {
      case "no_spectrum": return I18N.t("flow.start.noSpectrum");
      case "no_library": return I18N.t("flow.start.noLibrary");
      case "no_candidate": return I18N.t("flow.start.noCandidate");
      case "search_failed": return I18N.t("flow.start.searchFailed");
      case "unrated": return I18N.t("flow.start.unrated");
      case "clue": return I18N.t("flow.start.clue");
      default: return "";
    }
  }
  /** @param {HTMLElement} cell @param {any} row @param {string} status @param {any[]} rivals */
  function detail(cell, row, status, rivals) {
    if (status) cell.append(node("strong", status));
    if (rivals.length) {
      cell.append(node("div", I18N.t("flow.start.otherCandidates")));
      const list = node("ul");
      for (const rival of rivals) {
        const reason = rival.why === "lower_score" ? I18N.t("flow.start.lowerScore")
          : rival.why === "gates" ? I18N.t("flow.start.failedGates") + (rival.failed?.join(", ") || "—") : "";
        const score = I18N.t("flow.start.score") + (rival.score ?? "—");
        const item = node("li");
        item.append(node("strong", rival.name || "—"), document.createTextNode(" · " + [rival.entry, score, reason].filter(Boolean).join(" · ")));
        list.append(item);
      }
      cell.append(list);
    }
    const others = (row.alternatives || []).filter((/** @type {string} */ name) => !rivals.some(v => v.name === name));
    if (others.length) cell.append(node("p", I18N.t("flow.start.alternatives") + others.join(", ")));
    cell.append(node("p", I18N.t("flow.start.row") + row.row_uid));
  }
  /** @param {HTMLElement} host @param {any} doc @param {string} annot */
  function table(host, doc, annot) {
    const byId = new Map();
    for (const row of doc.evidence || []) if (row.rivals?.length) byId.set(String(row.id), row);
    if (annot) for (const row of JSON.parse(annot).rows || []) {
      if (row.state || row.rivals?.length) byId.set(row.id, { state: row.state, rivals: row.rivals || byId.get(row.id)?.rivals });
    }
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
          const info = byId.get(String(r.id));
          const status = statusText(info?.state);
          const level = info?.state === "clue" || r.level === "0" ? null : r.level;
          const show = button(r.name || status || I18N.t("flow.start.signal") + " " + r.id, () => {
            expanded?.remove();
            active?.setAttribute("aria-expanded", "false");
            if (active === show) { active = expanded = null; return; }
            active = show;
            show.setAttribute("aria-expanded", "true");
            expanded = body.insertRow(tr.sectionRowIndex + 1);
            const cell = expanded.insertCell();
            cell.colSpan = head.cells.length;
            detail(cell, r, status, info?.rivals || []);
            cell.append(node("p", I18N.t("flow.start.blank.ratio") + (r.blank_ratio ?? "—")));
            for (const [i, c] of (measures.get(r.id) || []).entries()) {
              cell.append(node("div", [doc.files[i].file, c.state, c.area ?? "—"].join(" · ")));
            }
          });
          show.setAttribute("aria-expanded", "false");
          tr.insertCell().append(show);
          for (const v of [level, r.rt, r.area, r.detected + "/" + r.files, r.tp]) tr.insertCell().textContent = String(v ?? "—");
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
  async function results(host, result, F, plans) {
    host.append(button(I18N.t("flow.start.save.batch.report"), () => save("batch.json", result.json)));
    for (const g of result.doc.groups) {
      host.append(node("h3", g.group + " · " + g.state));
      for (const f of g.files) if (f.state !== "done") host.append(node("p", [f.file, f.state, f.error_key].join(" · ")));
      const group = result.groups.find((/** @type {any} */ x) => x.group === g.group);
      for (const f of group?.files || []) host.append(button(I18N.t("flow.start.save") + f.name, () => save(f.name, f.text)));
      if (!g.table) continue;
      try {
        const annot = annotation(group?.files || []);
        const doc = await attribution(F, g.table.file, plans.find(p => p.id === g.group).samples, annot);
        if (!host.isConnected) return;
        table(host, doc, annot);
        U.reportPicker(host, { doc, group, samples: plans.find(p => p.id === g.group)?.samples, batch: result.json });
      } catch (error) { host.append(node("p", I18N.t("flow.start.cannot.read.attribution") + String(error))); }
    }
  }
  U.results = results;
})();
