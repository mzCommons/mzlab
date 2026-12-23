// @ts-check
// The table module supplies identities, levels, peak states and values in engine order.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, button, save } = U;
  const DIR = "mzlab/flow/batch/";
  /** the presets of unit-resolution files: their m/z has one decimal */
  const UNIT = ["q1", "mrm"];
  /** @type {Record<string, string>} */
  const ROLES = { tp: "flow.tp.role.product", parent: "flow.tp.role.parent", control: "flow.tp.role.control", unexplained: "flow.tp.role.unexplained", "in-source fragment": "flow.tp.role.fragment" };
  /** The table of a group: the rows of tp.link when the run searched for the products of a molecule, the same rows with their role. @param {any} F @param {any} g @param {any} plan */
  async function tableOf(F, g, plan) {
    const link = plan?.plan.steps.find((/** @type {any} */ s) => s.step.startsWith("tp.link@"));
    const path = link && g.run + "/" + link.id + ".mzfeat", pool = await F.runners.web.kit.getPool();
    return path && await pool.fs.exists(DIR + path) ? path : g.table.file;
  }
  /** The table functions of the engine on one table. `load` gives its bytes on demand: keeping those of every group can double the memory. @param {any} F @param {() => Promise<Uint8Array>} load */
  async function engine(F, load) {
    const ctx = await F.tpCtx("feat-worker.js");
    const url = (/** @type {string} */ name) => new URL("wasm-feat/" + name, ctx.base).href;
    const { table } = await (await fetch(url("manifest.json"))).json();
    const mod = await import(/* webpackIgnore: true */ url(table.js));
    await mod.default({ module_or_path: url(table.wasm) });
    /** @param {string} name @param {any[]} args */
    return async (name, ...args) => {
      const data = await load();
      const read = (/** @type {any} */ _, /** @type {number} */ off, /** @type {number} */ len) => data.subarray(off, off + len);
      return JSON.parse(mod[name](read, data.length, ...args));
    };
  }
  /** The rows of a group and the search by mass in its table. A saved result brings its own rows and table. @param {any} F @param {any} g @param {any} group @param {any} plan @param {string} samples @param {string} annot */
  async function attribution(F, g, group, plan, samples, annot) {
    if (group?.attrib) {
      const find = async (/** @type {any[]} */ ...q) => group.mzfeat
        ? (await engine(F, async () => group.mzfeat))("table_find_mass", ...q) : { status: "members_unavailable", rows: [] };
      return { doc: group.attrib, find };
    }
    const path = await tableOf(F, g, plan), pool = await F.runners.web.kit.getPool();
    const call = await engine(F, () => pool.fs.read(DIR + path));
    return { doc: await call("table_attrib", samples, annot ? JSON.stringify({ annot }) : "{}"), find: (/** @type {any[]} */ ...q) => call("table_find_mass", ...q) };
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
  }
  /** an area as a table shows it; the full value is the title of the cell @param {number | null} [v] */
  const short = v => v == null ? null : Math.abs(v) >= 1000 ? String(Math.round(v)) : String(Number(v.toPrecision(4)));
  /** m/z of a row with the digits its resolution supports, Q1 → Q3 for a transition @param {any} row @param {number} digits */
  const massOf = (row, digits) => row.mz == null ? null : [row.mz, row.q3].filter(v => v).map(v => v.toFixed(digits)).join(" → ");
  /** The largest area of a row and its file: the first file is often a control, where a product is absent. @param {any[]} files @param {any[]} [cells] */
  function largest(files, cells = []) {
    /** @type {{area: number, file: string} | null} */ let top = null;
    for (const [i, c] of cells.entries()) if (c.area != null && (!top || c.area > top.area)) top = { area: c.area, file: files[i].file };
    return top;
  }
  /** @param {string} tag @param {string} text */
  const number = (tag, text) => { const cell = node(tag, text); cell.className = "num"; return cell; };
  /** @param {HTMLElement} host @param {any} doc @param {any} find @param {HTMLElement} filters @param {(rows:any[])=>void} draw */
  function massSearch(host, doc, find, filters, draw) {
    let generation = 0;
    const hits = new Map(), form = document.createElement("form"), note = node("span");
    form.className = "flow-mass";
    note.setAttribute("role", "status");
    function field(/** @type {string} */ key, value = "") {
      const label = node("label", I18N.t(key) + " "), input = document.createElement("input");
      input.type = "number"; input.min = "0"; input.step = "any"; input.defaultValue = value;
      label.append(input);
      form.append(label, " ");
      return input;
    }
    const mz = field("flow.mass.mz"), ppm = field("flow.mass.ppm", "5"), rt = field("flow.mass.rt");
    mz.required = ppm.required = true;
    const submit = document.createElement("button");
    submit.textContent = I18N.t("flow.mass.find");
    const reset = button(I18N.t("flow.mass.clear"), () => { form.reset(); filters.querySelector("button")?.click(); mz.focus(); });
    form.append(submit, " ", reset, " ", note);
    host.append(form);
    function clear() {
      generation++;
      note.textContent = "";
      hits.clear();
    }
    form.oninput = () => {
      if (note.textContent) filters.querySelector("button")?.click();
    };
    form.onsubmit = async event => {
      event.preventDefault();
      const run = ++generation;
      for (const el of filters.children) el.setAttribute("aria-pressed", "false");
      note.textContent = I18N.t("flow.mass.busy");
      try {
        const result = await find(mz.valueAsNumber, ppm.valueAsNumber, rt.value ? rt.valueAsNumber : undefined);
        if (run !== generation || !form.isConnected) return;
        hits.clear();
        for (const row of result.rows) hits.set(String(row.id), row.ions);
        const rows = doc.rows.filter((/** @type {any} */ r) => hits.has(String(r.id)));
        if (rows.length !== hits.size) throw Error();
        note.textContent = result.status !== "complete" ? I18N.t("flow.mass.unavailable") :
          rows.length ? I18N.t("flow.mass.count", { n: rows.length }) : I18N.t("flow.mass.none");
        draw(rows);
      } catch (_) {
        if (generation === run) { hits.clear(); draw([]); note.textContent = I18N.t("flow.mass.failed"); }
      }
    };
    return { hits, clear };
  }
  /** @param {HTMLElement} name @param {HTMLButtonElement} show @param {any[]} ions @param {any} r @param {number} digits */
  function ionNames(name, show, ions, r, digits) {
    name.append(show);
    for (const ion of ions) {
      const family = I18N.t("flow.mass.family", { name: U.steps.named(r) ? r.name : I18N.t("flow.start.signal") + " " + r.id });
      name.append(node("div", ["m/z " + ion.mz.toFixed(digits), ion.role.replace(/_/g, " ") + " " + family,
        ion.rt.toFixed(3) + " min", (ion.ppm > 0 ? "+" : "") + ion.ppm.toFixed(2) + " ppm"].join(", ")));
    }
  }
  /** The box of the table: on a narrow screen it scrolls sideways, also from the keyboard. */
  function sideways() {
    const box = node("div");
    box.className = "flow-table";
    box.tabIndex = 0;
    box.setAttribute("role", "region");
    box.setAttribute("aria-label", I18N.t("flow.start.flow.results"));
    return box;
  }
  /** The open row: one cell as wide as the table, with a box that stays in view. @param {HTMLTableRowElement} row @param {number} columns */
  function wideCell(row, columns) {
    const cell = row.insertCell(), box = node("div");
    cell.colSpan = columns;
    box.className = "flow-detail";
    cell.append(box);
    return box;
  }
  /** @param {any} doc @param {string} annot */
  function evidence(doc, annot) {
    const byId = new Map();
    for (const row of doc.evidence || []) if (row.rivals?.length) byId.set(String(row.id), row);
    if (annot) for (const row of JSON.parse(annot).rows || []) {
      if (row.state || row.rivals?.length) byId.set(row.id, { state: row.state, rivals: row.rivals || byId.get(row.id)?.rivals });
    }
    return byId;
  }
  /** @param {HTMLElement} host @param {any} doc @param {string} annot @param {number} digits decimals of m/z @param {any} find */
  function table(host, doc, annot, digits, find) {
    const byId = evidence(doc, annot);
    const filters = node("div"), view = sideways(), searched = doc.rows.some((/** @type {any} */ r) => r.tp && r.tp !== "none");
    const decisions = new Map(doc.review.map((/** @type {any} */ r) => [r.id, r]));
    const measures = new Map(doc.measures.map((/** @type {any} */ r) => [r.id, r.cells]));
    const { hits, clear } = massSearch(host, doc, find, filters, draw);
    host.append(filters, view);
    /** @param {any[]} rows */
    function draw(rows) {
      const grid = document.createElement("table");
      const head = grid.createTHead().insertRow();
      const words = (/** @type {string} */ text) => node("th", text), numbers = ["m/z", I18N.t("flow.start.retention.time"), I18N.t("flow.start.area"), I18N.t("flow.start.detected")];
      for (const h of [words(I18N.t("flow.start.signal")), words(I18N.t("flow.start.level")), ...numbers.map(text => number("th", text)), ...(searched ? [words(I18N.t("flow.start.tp"))] : [])]) {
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
          const decision = decisions.get(r.id);
          const level = decision?.decided || (info?.state === "clue" || r.level === "0" ? null : r.level);
          const top = largest(doc.files, measures.get(r.id));
          const show = button((U.steps.named(r) && r.name) || status || I18N.t("flow.start.signal") + " " + r.id, () => {
            expanded?.remove();
            active?.setAttribute("aria-expanded", "false");
            if (active === show) { active = expanded = null; return; }
            active = show;
            show.setAttribute("aria-expanded", "true");
            expanded = body.insertRow(tr.sectionRowIndex + 1);
            const cell = wideCell(expanded, head.cells.length);
            cell.append(node("p", ["m/z " + (massOf(r, digits) ?? "—"), r.adduct].filter(Boolean).join(" · ")));
            if (decision) cell.append(node("p", [I18N.t("flow.start.decision") + decision.decided, decision.reason, decision.date].filter(Boolean).join(" · ")));
            detail(cell, r, status, info?.rivals || []);
            cell.append(node("p", I18N.t("flow.start.blank.ratio") + (short(r.blank_ratio) ?? "—")));
            for (const [i, c] of (measures.get(r.id) || []).entries()) {
              cell.append(node("div", [doc.files[i].file, c.state, short(c.area) ?? "—"].join(" · ")));
            }
            cell.append(node("p", I18N.t("flow.start.row") + r.row_uid));
          });
          show.setAttribute("aria-expanded", "false");
          ionNames(tr.insertCell(), show, hits.get(String(r.id)) || [], r, digits);
          tr.append(node("td", level ?? "—"));
          for (const [v, text] of [[[r.mz, r.q3].filter(x => x).join(" → "), massOf(r, digits)], [r.rt, r.rt?.toFixed(2)], [top && top.area + " · " + top.file, short(top?.area)], ["", r.detected + "/" + r.files]]) {
            const cell = number("td", text ?? "—");
            if (text != null && v !== "" && String(v) !== text) cell.title = String(v);
            tr.append(cell);
          }
          if (searched) tr.append(node("td", ROLES[r.tp] ? I18N.t(ROLES[r.tp]) : "—"));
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
        clear();
        for (const el of filters.children) el.setAttribute("aria-pressed", String(el === b));
        draw(rows);
      });
      b.setAttribute("aria-pressed", String(!filters.children.length));
      filters.append(b);
    }
    tab(I18N.t("flow.start.all"), () => true);
    tab(I18N.t("flow.start.named"), U.steps.named);
    if (decisions.size) tab(I18N.t("flow.start.decided"), r => decisions.has(r.id));
    if (searched) tab(I18N.t("flow.start.tp"), r => r.tp === "tp");
    draw(doc.rows);
  }
  /** why a group has no table, or lacks a step: the name of the step and the text of the engine error @param {any} F @param {any} g @param {any} plan */
  function problem(F, g, plan) {
    const { instance, error_key: key, params } = g.problem, inst = plan?.plan.steps.find((/** @type {any} */ s) => s.id === instance);
    return [inst ? F.nameOf(inst.step.split("@")[0])[0] : instance, U.reason(key, params)].filter(Boolean).join(" · ");
  }
  /** The button that saves a group as one file, with everything needed to open it again. A group without a record says why it has none.
   * @param {any} F @param {any} g @param {any} group @param {string} prefix */
  function saver(F, g, group, prefix) {
    if (!group?.record) return node("p", I18N.t("flow.package.no.record"));
    const box = node("p"), said = node("span");
    said.setAttribute("role", "status");
    const b = button(I18N.t("flow.package.save"), async () => {
      b.disabled = true;
      said.textContent = I18N.t("flow.package.saving");
      try {
        if (!group.bytes) await G.TPLAZY.load("flow-button-package.js");
        save(prefix + "flow-" + g.group + ".flowpkg", group.bytes || await U.package.save(F, g, group));
        said.textContent = "";
      } catch (error) { said.textContent = U.reason(error); }
      b.disabled = false;
    });
    b.className = "primary";
    b.title = I18N.t("flow.package.save.tip");
    box.append(b, document.createTextNode(" "), said);
    return box;
  }
  /** `group.attrib` is the table of a saved result: it is shown as it is.
   * @param {HTMLElement} host @param {any} result @param {any} F @param {any[]} plans */
  async function results(host, result, F, plans) {
    const view = U.steps.row(), files = view.panel("files"), out = view.panel("export"), tables = [];
    host.append(view.box);
    const partial = result.doc.groups.some((/** @type {any} */ g) => g.state === "partial");
    if (partial) host.prepend(node("h3", I18N.t("flow.page.partial")));
    if (result.json) out.append(button(I18N.t("flow.start.save.batch.report"), () => save(partial ? "partial-batch.json" : "batch.json", result.json)));
    U.steps.used(F, view, plans);
    let outputs = result.json ? 1 : 0;
    for (const g of result.doc.groups) {
      files.append(node("p", [g.group, g.preset, g.state].filter(Boolean).join(" · ")));
      if (result.doc.groups.length > 1) host.append(node("h3", g.group + " · " + g.state));
      if (g.problem) {
        const why = node("p", problem(F, g, plans.find(p => p.id === g.group)));
        why.className = "flow-problem";
        host.append(why);
      }
      for (const f of g.files) {
        files.append(node("p", [f.file, f.role, f.state].filter(Boolean).join(" · ")));
        if (f.state !== "error") continue;
        const why = node("p", [I18N.t("flow.page.omitted"), f.file, f.step, U.reason(f.error_key)].filter(Boolean).join(" · "));
        why.className = "flow-problem flow-omitted";
        host.append(why);
      }
      const prefix = g.state === "partial" ? "partial-" : "";
      const group = result.groups.find((/** @type {any} */ x) => x.group === g.group);
      outputs += (group?.files || []).length + (group?.record ? 1 : 0);
      out.append(saver(F, g, group, prefix));
      for (const f of group?.files || []) out.append(button(I18N.t("flow.start.save") + f.name, () => save(prefix + f.name, f.text)));
      if (!g.table) continue;
      try {
        const annot = annotation(group?.files || []), plan = plans.find(p => p.id === g.group);
        // The plan predates any per-file failure. Use the final engine pass for both consumers.
        const samples = group?.samples ?? plan?.samples;
        const { doc, find } = await attribution(F, g, group, plan, samples, annot);
        if (!host.isConnected) return;
        tables.push(doc);
        table(host, doc, annot, group?.unit || UNIT.includes(g.preset) ? 1 : 4, find);
        U.reportPicker(host, { doc, group, samples, prefix, batch: result.json });
      } catch (error) { host.append(node("p", I18N.t("flow.start.cannot.read.attribution") + String(error))); }
    }
    U.steps.found(view, result.doc, tables, outputs);
  }
  U.results = results;
})();
