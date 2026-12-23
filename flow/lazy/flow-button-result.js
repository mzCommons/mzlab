// @ts-check
// The table module supplies identities, levels, peak states and values in engine order.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, chem, button, save } = U;
  /** the presets of unit-resolution files: their m/z has one decimal */
  const UNIT = ["q1", "mrm"];
  /** @type {Record<string, string>} */
  const ROLES = { tp: "flow.tp.role.product", parent: "flow.tp.role.parent", control: "flow.tp.role.control", unexplained: "flow.tp.role.unexplained", weak: "flow.goal.role.weak", "in-source fragment": "flow.tp.role.fragment" };
  /** The table of a group: the rows of tp.link when the run searched for the products of a molecule, the same rows with their role. @param {any} F @param {any} g @param {any} plan */
  async function tableOf(F, g, plan) {
    const link = plan?.plan.steps.find((/** @type {any} */ s) => s.step.startsWith("tp.link@"));
    const path = link && g.run + "/" + link.id + ".mzfeat";
    return path && await F.batch.read(path).then(() => true, () => false) ? path : g.table.file;
  }
  /** The table engine on the bytes of one table, in the app: the native engine is given the table once, by its SHA-256 (`feat/table` `hold`), and answers the same JSON,
   * so the package carries no table module (#7518). @param {Uint8Array} data @param {string} samples */
  async function native(data, samples) {
    const mod = await import(/* webpackIgnore: true */ new URL("mzfinder/feat-desktop-pool.js", G.QTOOLS.ctx.base).href), pool = mod.createDesktopPool();
    const sha = [...new Uint8Array(await crypto.subtle.digest("SHA-256", /** @type {BufferSource} */ (data)))].map(x => x.toString(16).padStart(2, "0")).join("");
    if (!JSON.parse(await pool.table("hold", { sha256: sha })).held) {
      let t = "";
      for (let i = 0; i < data.length; i += 0x8000) t += String.fromCharCode.apply(null, Array.from(data.subarray(i, i + 0x8000)));
      await pool.table("hold", { sha256: sha, base64: btoa(t) });
    }
    const ask = (/** @type {string} */ kind, /** @type {any} */ p) => pool.table(kind, { samples, sha256: sha, ...p });
    return {
      attrib: (/** @type {any} */ request) => ask("attrib", { request: JSON.stringify(request) }),
      row: async (/** @type {number} */ id) => JSON.parse(await ask("row", { id, spec: "" })),
      find: async (/** @type {number} */ mz, /** @type {number} */ ppm, /** @type {number | null} */ rt = null) => JSON.parse(await ask("find_mass", { mz, ppm, rt })),
    };
  }
  /** The table engine on the bytes of one table. @param {any} F @param {Uint8Array} data @param {string} samples */
  async function engine(F, data, samples) {
    if (G.MZLAB_DESKTOP) return native(data, samples);
    const ctx = await F.tpCtx("feat-worker.js");
    const url = (/** @type {string} */ name) => new URL("wasm-feat/" + name, ctx.base).href;
    const { table } = await (await fetch(url("manifest.json"))).json();
    const mod = await import(/* webpackIgnore: true */ url(table.js));
    await mod.default({ module_or_path: url(table.wasm) });
    const read = (/** @type {any} */ _, /** @type {number} */ off, /** @type {number} */ len) => data.subarray(off, off + len);
    return {
      attrib: (/** @type {any} */ request) => mod.table_attrib(read, data.length, samples, JSON.stringify(request)),
      row: (/** @type {number} */ id) => JSON.parse(mod.table_row(read, data.length, samples, id, "")),
      find: (/** @type {any[]} */ ...query) => JSON.parse(mod.table_find_mass(read, data.length, ...query)),
    };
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
  /** an organic formula, not the name of a product as TP171 */
  const FORMULA = /^C\d*([A-Z][a-z]?\d*)+$/;
  /** @param {HTMLElement} cell @param {any} row @param {string} status @param {any[]} rivals */
  function detail(cell, row, status, rivals) {
    if (row.proposal?.change) cell.append(node("p", row.proposal.change));
    if (row.proposal?.others.length) cell.append(chem(node("p"), I18N.t("flow.start.alternatives") + row.proposal.others.join(", "), { formulas: row.proposal.others.map((/** @type {string} */ o) => o.split(" ")[0]).filter(FORMULA.test, FORMULA) }));
    if (status) cell.append(node("strong", status));
    if (rivals.length) {
      cell.append(node("div", I18N.t("flow.start.otherCandidates")));
      const list = node("ul");
      for (const rival of rivals) {
        const reason = rival.why === "lower_score" ? I18N.t("flow.start.lowerScore")
          : rival.why === "gates" ? I18N.t("flow.start.failedGates") + (rival.failed?.join(", ") || "—") : "";
        const score = I18N.t("flow.start.score") + (rival.score ?? "—");
        const item = node("li");
        item.append(node("strong", rival.name || "—"), document.createTextNode(", " + [rival.entry, score, reason].filter(Boolean).join(", ")));
        list.append(item);
      }
      cell.append(list);
    }
    const others = (row.alternatives || []).filter((/** @type {string} */ name) => !rivals.some(v => v.name === name));
    if (others.length) cell.append(node("p", I18N.t("flow.start.alternatives") + others.join(", ")));
  }
  /** an area as the tables of Data show it; the full value is the title of the cell @param {number | null} [v] */
  const short = v => v == null ? null : Math.abs(v) >= 1000 ? I18N.sciE(v) : String(Number(v.toPrecision(4)));
  /** m/z of a row with the digits its resolution supports, Q1 → Q3 for a transition @param {any} row @param {number} digits */
  const massOf = (row, digits) => row.mz == null ? null : [row.mz, row.q3].filter(v => v).map(v => v.toFixed(digits)).join(" → ");
  /** The largest area of a row and its file: the first file is often a control, where a product is absent. @param {any[]} files @param {any[]} [cells] */
  function largest(files, cells = []) {
    /** @type {{area: number, file: string} | null} */ let top = null;
    for (const [i, c] of cells.entries()) if (c.area != null && (!top || c.area > top.area)) top = { area: c.area, file: files[i].file };
    return top;
  }
  /** The places of the files in the order of the series: by time, then by name with its numbers in order. @param {any[]} files @param {string} samples the text of samples/1 */
  function inTime(files, samples) {
    const times = new Map((samples && JSON.parse(samples).samples || []).map((/** @type {any} */ s) => [s.file, s.time_min ?? s.time])), at = (/** @type {number} */ i) => times.get(files[i].file) ?? Infinity;
    return files.map((_, i) => i).sort((a, b) => (at(a) === at(b) ? 0 : at(a) - at(b)) || files[a].file.localeCompare(files[b].file, "en", { numeric: true }));
  }
  /** @param {string} tag @param {Record<string, string | number>} at */
  function mark(tag, at) {
    const el = document.createElementNS("http://www.w3.org/2000/svg", tag);
    for (const [k, v] of Object.entries(at)) el.setAttribute(k, String(typeof v === "number" ? Number(v.toFixed(1)) : v));
    return el;
  }
  /** The areas of a row in one small drawing, from zero to its own largest: a curve when the samples have a time, else a bar for each file. A file without the signal is at zero.
   * Nothing for one file. @param {any[]} files @param {string} samples the text of samples/1 @returns {{head: string, draw: (cells?: any[]) => Node} | null} */
  function trends(files, samples) {
    if (files.length < 2) return null;
    const times = new Map((samples && JSON.parse(samples).samples || []).map((/** @type {any} */ s) => [s.file, s.time_min]));
    const places = inTime(files, samples), timed = places.filter(i => times.get(files[i].file) != null), series = [...new Set(timed.map(i => times.get(files[i].file)))];
    const curve = series.length > 1, from = series[0], span = (series.at(-1) - from) || 1;
    const wide = Math.min(12, 88 / places.length);
    // the replicates of one time are one point: their mean
    const points = curve ? series.map(t => ({ x: 4 + 88 * (t - from) / span, name: t + " min", of: timed.filter(i => times.get(files[i].file) === t) }))
      : places.map((i, n) => ({ x: 4 + wide * n, name: files[i].file, of: [i] }));
    return {
      head: curve ? I18N.t("flow.trend.time", { from, to: series.at(-1) }) : I18N.t("flow.trend.files"),
      draw(cells = []) {
        const areas = points.map(p => p.of.reduce((sum, i) => sum + (cells[i]?.area ?? 0), 0) / p.of.length), top = Math.max(...areas);
        if (!(top > 0)) return document.createTextNode("—");
        const said = I18N.t("flow.trend.top", { at: points[areas.indexOf(top)].name }), svg = mark("svg", { viewBox: "0 0 96 24", width: 96, height: 24, role: "img", "aria-label": said, class: "flow-trend" }), y = (/** @type {number} */ a) => 21 - 18 * Math.max(0, a) / top;
        const title = mark("title", {});
        title.textContent = said;
        svg.append(title);
        if (curve) svg.append(mark("polyline", { points: points.map((p, n) => p.x.toFixed(1) + "," + y(areas[n]).toFixed(1)).join(" ") }));
        for (const [n, p] of points.entries()) svg.append(curve ? mark("circle", { cx: p.x, cy: y(areas[n]), r: 2 })
          : mark("rect", { x: p.x, y: Math.min(20.5, y(areas[n])), width: Math.max(.5, wide - 1), height: Math.max(.5, 21 - y(areas[n])) }));
        return svg;
      },
    };
  }
  /** the area of a row in each file @param {HTMLElement} cell @param {any} row @param {any[]} files @param {number[]} order @param {any[]} [cells] */
  function measured(cell, row, files, order, cells = []) {
    cell.append(node("p", I18N.t("flow.start.blank.ratio") + (short(row.blank_ratio) ?? "—")));
    for (const i of order) if (cells[i]) cell.append(node("div", [files[i].file, cells[i].state, short(cells[i].area) ?? "—"].join(" · ")));
    cell.append(node("p", I18N.t("flow.start.row") + row.row_uid));
  }
  /** @param {string} tag @param {string} text */
  const number = (tag, text) => { const cell = node(tag, text); cell.className = "num"; return cell; };
  /** @param {HTMLElement} host @param {any} doc @param {any} find @param {HTMLElement} filters @param {(rows:any[])=>void} draw @param {boolean} unit unit resolution: the window is in Da */
  function massSearch(host, doc, find, filters, draw, unit) {
    let generation = 0;
    const hits = new Map(), form = document.createElement("form"), note = node("span");
    form.className = "flow-mass";
    /** the group that was shown before the search */
    const shown = () => /** @type {HTMLElement | null} */ (filters.querySelector(".was"))?.click();
    note.setAttribute("role", "status");
    function field(/** @type {string} */ key, value = "") {
      const label = node("label", I18N.t(key) + " "), input = document.createElement("input");
      input.type = "number"; input.min = "0"; input.step = "any"; input.defaultValue = value;
      label.append(input);
      form.append(label, " ");
      return input;
    }
    const mz = field("flow.mass.mz"), width = unit ? field("flow.mass.da", "0.5") : field("flow.mass.ppm", "5"), rt = field("flow.mass.rt");
    mz.required = width.required = true;
    const submit = document.createElement("button");
    submit.textContent = I18N.t("flow.mass.find");
    const reset = button(I18N.t("flow.mass.clear"), () => { form.reset(); shown(); mz.focus(); });
    form.append(submit, " ", reset, " ", note);
    host.append(form);
    function clear() {
      generation++;
      note.textContent = "";
      hits.clear();
    }
    form.oninput = () => {
      if (note.textContent) shown();
    };
    form.onsubmit = async event => {
      event.preventDefault();
      const run = ++generation;
      for (const el of filters.children) el.setAttribute("aria-pressed", "false");
      note.textContent = I18N.t("flow.mass.busy");
      try {
        const result = await find(mz.valueAsNumber, unit ? width.valueAsNumber / mz.valueAsNumber * 1e6 : width.valueAsNumber, rt.value ? rt.valueAsNumber : undefined);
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
    /** the m/z typed in the settings in the place of a molecule */
    const start = () => { if (U.mass) { mz.value = U.mass; form.requestSubmit(); } };
    return { hits, clear, start };
  }
  /** @param {HTMLElement} name @param {HTMLButtonElement} show @param {any[]} ions @param {any} r @param {number} digits */
  function ionNames(name, show, ions, r, digits) {
    name.append(show);
    for (const ion of ions) {
      const family = I18N.t("flow.mass.family", { name: U.steps.named(r) ? r.name : I18N.t("flow.start.signal") + " " + r.id });
      name.append(node("div", ["m/z " + ion.mz.toFixed(digits), ion.role.replace(/_/g, " ") + " " + family,
        ion.rt.toFixed(3) + " min", (ion.ppm > 0 ? "+" : "") + (digits === 1 ? (ion.mz * ion.ppm / (1e6 + ion.ppm)).toFixed(2) + " Da" : ion.ppm.toFixed(2) + " ppm")].join(", ")));
    }
  }
  const isTp = (/** @type {any} */ r) => r.tp === "tp";
  /** The molecule and its products. @param {any} r */
  const product = r => r.tp === "tp" || r.tp === "parent";
  /** @param {any} doc */
  const products = doc => doc.rows.filter(product).sort((/** @type {any} */ a, /** @type {any} */ b) => (a.proposal?.place ?? 0) - (b.proposal?.place ?? 0));
  /** What a row is for the molecule, when its name does not say it already. @param {any} r */
  function role(r) {
    if (r.proposal?.possible) return I18N.t("flow.goal.role.possible");
    return !ROLES[r.tp] || product(r) && proposed(r) && !(U.steps.named(r) && r.name) ? "" : I18N.t(ROLES[r.tp]);
  }
  /** The cells of the head of the table. @param {boolean} levels a row has a level @param {string} [trend] */
  function heads(levels, trend) {
    const words = (/** @type {string} */ key) => node("th", I18N.t(key)), numbers = ["m/z", I18N.t("flow.start.retention.time"), I18N.t("flow.start.area"), I18N.t("flow.start.detected")];
    return [words("flow.start.signal"), ...(levels ? [words("flow.start.level")] : []), ...numbers.map(text => number("th", text)), ...(trend ? [node("th", trend)] : [])];
  }
  /** The cells with the numbers of a row; the full value is the title. @param {any} r @param {number} digits @param {{area: number, file: string} | null} top */
  function values(r, digits, top) {
    const all = [[[r.mz, r.q3].filter(x => x).join(" → "), massOf(r, digits)], [r.rt, r.rt?.toFixed(2)], [top && top.area + " · " + top.file, short(top?.area)], ["", r.detected + "/" + r.files]];
    return all.map(([v, text]) => {
      const cell = number("td", text ?? "—");
      if (text != null && v !== "" && String(v) !== text) cell.title = String(v);
      return cell;
    });
  }
  /** The product proposed for a row: its name and formula, or nothing. A weak one is only a note. @param {any} r */
  const proposed = r => r.proposal && r.tp !== "weak" ? [r.proposal.name, r.proposal.formula].filter(Boolean).join(", ") : "";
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
  /** What the library search says of each row, by row ID. @param {any} doc @param {string} annot */
  function matches(doc, annot) {
    const byId = new Map();
    for (const row of doc.evidence || []) if (row.rivals?.length) byId.set(String(row.id), row);
    if (annot) for (const row of JSON.parse(annot).rows || []) {
      if (row.state || row.rivals?.length) byId.set(row.id, { state: row.state, rivals: row.rivals || byId.get(row.id)?.rivals });
    }
    return byId;
  }
  /** @param {HTMLElement} host @param {any} doc @param {string} annot @param {number} digits decimals of m/z @param {Map<string, any>} other what SIRIUS and GNPS2 say of a row
   * @param {any} find the search by mass in the table @param {(cell: HTMLElement, row: any, rivals: any[], cells: any[]) => void} evidence draws the signal and the spectrum of an open row, and its area in each file
   * @param {string} samples the text of samples/1 @param {Map<string, any[]>} suspects of each row */
  function table(host, doc, annot, digits, other, find, evidence, samples, suspects) {
    const byId = matches(doc, annot);
    const filters = node("div"), view = sideways(), searched = doc.rows.some((/** @type {any} */ r) => r.tp && r.tp !== "none");
    const decisions = new Map(doc.review.map((/** @type {any} */ r) => [r.id, r]));
    const measures = new Map(doc.measures.map((/** @type {any} */ r) => [r.id, r.cells]));
    const { hits, clear, start } = massSearch(host, doc, find, filters, draw, digits === 1);
    const trend = trends(doc.files, samples);
    /** @param {any} r */
    const levelOf = r => decisions.get(r.id)?.decided || (byId.get(String(r.id))?.state === "clue" || r.level === "0" ? null : r.level);
    // a column that would be empty, or repeat the names, is left out
    const levels = doc.rows.some(levelOf);
    host.append(filters, view);
    /** @param {any[]} rows */
    function draw(rows) {
      const grid = document.createElement("table");
      const head = grid.createTHead().insertRow();
      for (const h of heads(levels, trend?.head)) {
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
          const info = byId.get(String(r.id)), status = statusText(info?.state), decision = decisions.get(r.id);
          const said = other.get(String(r.id)), line = said && U.programs.line(said);
          const show = button((U.steps.named(r) && r.name) || proposed(r) || status || I18N.t("flow.start.signal") + " " + r.id, () => {
            expanded?.remove();
            active?.setAttribute("aria-expanded", "false");
            if (active === show) { active = expanded = null; return; }
            active = show;
            show.setAttribute("aria-expanded", "true");
            expanded = body.insertRow(tr.sectionRowIndex + 1);
            const cell = wideCell(expanded, head.cells.length);
            cell.append(chem(node("p"), ["m/z " + (massOf(r, digits) ?? "—"), r.adduct].filter(Boolean).join(", "), { ions: [r.adduct] }));
            if (decision) cell.append(node("p", [I18N.t("flow.start.decision") + decision.decided, decision.reason, decision.date].filter(Boolean).join(" · ")));
            detail(cell, r, status, info?.rivals || []);
            if (said) U.programs.detail(cell, said);
            evidence(cell, r, info?.rivals || [], measures.get(r.id));
          });
          chem(show, show.textContent || "", { formulas: [r.proposal?.formula] });
          show.setAttribute("aria-expanded", "false");
          const name = tr.insertCell();
          ionNames(name, show, hits.get(String(r.id)) || [], r, digits);
          if (role(r)) name.append(node("small", role(r)));
          if (line) name.append(line);
          if (suspects.has(String(r.id))) name.append(U.suspects.line(suspects.get(String(r.id))));
          if (levels) tr.append(node("td", levelOf(r) ?? "—"));
          tr.append(...values(r, digits, largest(doc.files, measures.get(r.id))));
          if (trend) tr.insertCell().append(trend.draw(measures.get(r.id)));
        }
        limit += 100;
        more.hidden = limit >= rows.length;
      }
      page();
    }
    /** @param {string} name @param {(r:any)=>boolean} match */
    function tab(name, match) {
      const rows = match === product ? products(doc) : doc.rows.filter(match);
      const b = button(name + " (" + rows.length + ")", () => {
        clear();
        for (const el of filters.children) { el.setAttribute("aria-pressed", String(el === b)); el.classList.toggle("was", el === b); }
        draw(rows);
      });
      b.setAttribute("aria-pressed", String(!filters.children.length));
      filters.append(b);
    }
    // a run on a molecule opens on its products: the other signals wait under All
    if (doc.rows.some(isTp)) tab(I18N.t("flow.start.tp"), product);
    tab(I18N.t("flow.start.all"), () => true);
    tab(I18N.t("flow.start.named"), U.steps.named);
    if (decisions.size) tab(I18N.t("flow.start.decided"), r => decisions.has(r.id));
    if (other.size) tab(I18N.t("flow.programs.title"), r => other.has(String(r.id)));
    if (suspects.size) tab(I18N.t("flow.suspects.tab"), r => suspects.has(String(r.id)));
    if (searched && !doc.rows.some(isTp)) tab(I18N.t("flow.start.tp"), isTp);
    filters.querySelector("button")?.click();
    start();
  }
  /** why a group has no table, or lacks a step: the name of the step and the text of the engine error @param {any} F @param {any} g @param {any} plan */
  function problem(F, g, plan) {
    const { instance, error_key: key, params } = g.problem, inst = plan?.plan.steps.find((/** @type {any} */ s) => s.id === instance);
    return [inst ? F.nameOf(inst.step.split("@")[0])[0] : instance, U.reason(key, params)].filter(Boolean).join(" · ");
  }
  /** The package of a group: the one it was opened from, or a new one. @param {any} F @param {any} g @param {any} group @returns {Promise<Uint8Array>} */
  async function packed(F, g, group) {
    await G.TPLAZY.load("flow-button-package.js");
    return group.bytes || U.package.save(F, g, group);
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
        save(prefix + "flow-" + g.group + ".flowpkg", await packed(F, g, group));
        said.textContent = "";
      } catch (error) { said.textContent = U.reason(error); }
      b.disabled = false;
    });
    b.className = "primary";
    b.title = I18N.t("flow.package.save.tip");
    box.append(b, document.createTextNode(" "), said);
    return box;
  }
  /** An attrib/1 with the best rows first, put back in the order of its table. @param {any} doc */
  function inTable({ order, ...doc }) {
    if (order) for (const part of ["rows", "measures", "evidence"]) {
      const sorted = doc[part];
      doc[part] = [];
      order.forEach((/** @type {number} */ at, /** @type {number} */ i) => { doc[part][at] = sorted[i]; });
    }
    return doc;
  }
  /** The table of a group and what SIRIUS and GNPS2 said of its rows. Their results stay beside the table: in the run folder, or in the package of a saved result (`group.bytes`).
   * @param {HTMLElement} host @param {HTMLElement} panel @param {any} F @param {any} g @param {any} group @param {any} plan @param {string} prefix @param {() => void} changed
   * @param {any[]} [libraries] the library files of the run; a result that is opened again has none */
  async function shown(host, panel, F, g, group, plan, prefix, changed, libraries) {
    const box = node("div"), annot = annotation(group?.files || []);
    const path = group?.attrib ? "" : await tableOf(F, g, plan), beside = path.replace(/\.mzfeat$/, ".hits.json");
    const bytes = async () => group?.table || await F.batch.read(path);
    // The plan predates any per-file failure. Use the final engine pass for both consumers.
    const samples = group?.samples ?? plan?.samples, unit = group?.unit || UNIT.includes(g.preset);
    // The best rows are shown first. The document keeps the order of the table: the proposals and the reports count on it.
    const best = group?.attrib && !group.table ? {} : JSON.parse(await (await engine(F, await bytes(), samples)).attrib({ order: "evidence", ...(annot ? { annot } : {}) }));
    const doc = group?.attrib || inTable(best);
    U.proposals(doc, group?.files || []);
    let hits = group?.hits || (path ? await F.batch.read(beside).then((/** @type {Uint8Array} */ b) => new TextDecoder().decode(b), () => null) : null);
    const files = doc.files.map((/** @type {any} */ f) => f.file), searched = plan?.plan.steps.find((/** @type {any} */ s) => s.step.startsWith("table.match@"));
    const row = async (/** @type {number} */ id) => (await engine(F, await bytes(), samples)).row(id);
    // a result saved before the tables were kept has rows and no table to search
    const find = async (/** @type {any[]} */ ...query) => group?.attrib && !group.table ? { status: "members_unavailable", rows: [] } : (await engine(F, await bytes(), samples)).find(...query);
    const order = inTime(doc.files, samples), kept = U.rows.kept(group?.files || []), formulas = U.rows.formulas(group?.files || []), suspects = U.suspects.found(group?.files || []);
    doc.leftOut = kept ? doc.rows.filter((/** @type {any} */ r) => !kept.has(r.id)).length : 0;
    let all = !doc.leftOut;
    /** @param {HTMLElement} cell @param {any} r @param {any[]} rivals @param {any[]} cells */
    async function evidence(cell, r, rivals, cells) {
      if (group?.origin) {
        cell.append(node("p", I18N.t("flow.import.id", { program: group.origin.program, id: group.origin.ids.get(r.id) ?? "—" })));
        return measured(cell, r, doc.files, order, cells);
      }
      const place = node("div"), names = [{ name: r.name }, ...rivals, ...(r.alternatives || []).map((/** @type {string} */ name) => ({ name }))].filter(n => n.name || n.entry);
      cell.append(place);
      U.suspects.detail(cell, suspects.get(String(r.id)));
      U.rows.fits(cell, formulas.get(String(r.id)));
      measured(cell, r, doc.files, order, cells);
      await G.TPLAZY.load("flow-button-traces.js");
      await U.traces(place, F, { files, samples, unit, table: bytes, row, libraries, search: searched }, r, names);
    }
    const draw = () => {
      const other = hits ? U.programs.index(hits) : new Map();
      doc.returned = other.size;
      box.replaceChildren(...(doc.parentMissing ? [node("p", I18N.t("flow.dig.parentMissing"))] : []));
      const rows = best.order ? best.order.map((/** @type {number} */ at) => doc.rows[at]) : doc.rows;
      table(box, { ...doc, rows: all ? rows : rows.filter((/** @type {any} */ r) => kept.has(r.id)) }, annot, unit ? 1 : 4, other, find, evidence, samples, suspects);
    };
    /** @param {string | null} text */
    async function keep(text) {
      if (path) await F.batch.keep(beside, text);
      else group.bytes = await U.package.put(group.bytes, "hits/" + group.stem + ".json", text);
      hits = text;
      draw();
      changed();
    }
    if (doc.leftOut) host.append(U.rows.hidden(doc.leftOut, (/** @type {boolean} */ show) => { all = show; draw(); }));
    host.append(box);
    draw();
    // SIRIUS and GNPS2 need accurate masses and the raw files: an imported table has no block, a unit-resolution group has the block only to show what a saved result holds.
    if (!group?.origin && (!unit || hits)) U.programs.mount(panel, F, { name: g.group, files, samples, prefix, hits, table: bytes, pol: polarityOf(plan), engine: async (/** @type {any} */ request) => (await engine(F, await bytes(), samples)).attrib(request), keep });
    return { doc, samples, files, bytes };
  }
  /** The polarity a plan detects with: the answer of the user for files that declare none. @param {any} plan @returns {number | undefined} */
  const polarityOf = plan => plan?.plan.steps.find((/** @type {any} */ s) => s.step.startsWith("features.detect@"))?.params?.polarity;
  /** The outputs of a group: a button for each table, and the files that only record a step together. @param {any[]} all @param {string} prefix @param {any} F @param {any[]} steps of the plan */
  function outcomes(all, prefix, F, steps) {
    const one = (/** @type {any} */ f, /** @type {string} */ title) => button(title, () => save(prefix + f.name, f.text));
    const tables = all.filter(f => /\.(csv|mzTab)$/i.test(f.name)), rest = all.filter(f => !tables.includes(f)), more = node("details");
    more.append(node("summary", I18N.t("flow.outputs.steps", { n: rest.length })), ...rest.map(f => one(f, I18N.t("flow.start.save") + f.name)));
    /** the main table by its kind, another one by the step that wrote it @param {any} f */
    const title = f => {
      const [stem, end] = f.name.split("."), step = steps.find(s => s.id === stem)?.step.split("@")[0], kind = end === "csv" ? "CSV" : "mzTab";
      return !step || step.startsWith("export.") ? I18N.t("flow.outputs.table", { name: kind }) : I18N.t("flow.outputs.step", { step: F.nameOf(step)[0], name: kind });
    };
    return [...tables.map(f => one(f, title(f))), ...(rest.length ? [more] : [])];
  }
  /** `group.attrib` is the table of a saved result: it is shown as it is.
   * @param {HTMLElement} host @param {any} result @param {any} F @param {any[]} plans */
  async function results(host, result, F, plans) {
    const view = U.steps.row(), files = view.panel("files"), out = view.panel("export"), tables = [];
    host.append(view.box);
    await G.TPLAZY.load("flow-button-programs.js");
    const partial = result.doc.groups.some((/** @type {any} */ g) => g.state === "partial");
    if (partial) host.prepend(node("h3", I18N.t("flow.page.partial")));
    if (result.json) out.append(button(I18N.t("flow.start.save.batch.report"), () => save(partial ? "partial-batch.json" : "batch.json", result.json)));
    /** New run, with this part of the settings in view. @param {string} part */
    const newRun = part => {
      U.first = part;
      /** @type {HTMLDialogElement | null} */ (host.closest("dialog"))?.close();
    };
    U.steps.used(F, view, plans);
    if (result.doc.groups.some((/** @type {any} */ g) => g.notes?.some(U.steps.unsearched))) view.panel("identify").prepend(U.steps.noLibrary(() => newRun("identify")));
    let outputs = result.json ? 1 : 0;
    for (const g of result.doc.groups) {
      const heading = [U.words.group(g, result.doc.groups), U.words.state(g.state)].filter(Boolean).join(" · ");
      files.append(node("p", heading));
      if (result.doc.groups.length > 1) host.append(node("h3", heading));
      if (g.problem) {
        const why = node("p", problem(F, g, plans.find(p => p.id === g.group)));
        why.className = "flow-problem";
        host.append(why);
      }
      const list = node("details");
      list.append(node("summary", I18N.t("flow.files.run")));
      files.append(list);
      for (const f of g.files) {
        list.append(node("p", [f.file, U.words.role(f.role), U.words.state(f.state)].filter(Boolean).join(" · ")));
        if (f.state !== "error") continue;
        const why = node("p", [I18N.t("flow.page.omitted"), f.file, f.step, U.reason(f.error_key)].filter(Boolean).join(" · "));
        why.className = "flow-problem flow-omitted";
        host.append(why);
      }
      const prefix = g.state === "partial" ? "partial-" : "";
      const group = result.groups.find((/** @type {any} */ x) => x.group === g.group);
      outputs += (group?.files || []).length + (group?.record ? 1 : 0);
      out.append(saver(F, g, group, prefix));
      out.append(...outcomes(group?.files || [], prefix, F, plans.find(p => p.id === g.group)?.plan.steps || []));
      if (!g.table) continue;
      try {
        const plan = plans.find(p => p.id === g.group), { doc, samples, files: names, bytes } = await shown(host, view.panel("identify"), F, g, group, plan, prefix, found, result.libraries);
        if (!host.isConnected) return;
        tables.push(doc);
        if (!group?.origin) U.programs.mztab(out, F, { name: g.group, label: result.doc.groups.length > 1 ? U.words.group(g, result.doc.groups) : "", files: names, samples, prefix, table: bytes, pol: polarityOf(plan) });
        U.reportPicker(host, { doc, group, samples, prefix, batch: result.json, F, digits: group?.unit || UNIT.includes(g.preset) ? 1 : 4, saved: () => packed(F, g, group) });
      } catch (error) { host.append(node("p", I18N.t("flow.start.cannot.read.attribution") + String(error))); }
    }
    found();
    U.mass = 0;
    const rows = tables.flatMap(t => t.rows);
    if (rows.length && !rows.some(r => r.tp && r.tp !== "none")) host.prepend(button(I18N.t("flow.goal.again"), () => newRun("molecule")));
    function found() { U.steps.found(view, result.doc, tables, outputs); }
  }
  U.results = results;
})();
