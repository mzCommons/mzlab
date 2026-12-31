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
  /** @param {Uint8Array} data */
  const base64 = data => { let t = ""; for (let i = 0; i < data.length; i += 0x8000) t += String.fromCharCode.apply(null, Array.from(data.subarray(i, i + 0x8000))); return btoa(t); };
  /** Why an ion the table does not show is missing (`why-missing/1`): the engine reads what the run kept, the documents of the run inside the request, the index and the detections of each
   * file by itself. A file the run did not keep is sent as missing and the answer says so. @param {any} F @param {any} group @param {string} run the folder of the run @param {string[]} files
   * @param {Uint8Array} data the table @param {string} samples @param {any} query {mz, ppm or da, rt, parent: the parent.json of the plan} */
  async function why(F, group, run, files, data, samples, query) {
    const { pool } = await F.batch.tables();
    const bytes = (/** @type {string} */ name) => run ? F.batch.read(run + "/" + name).then((/** @type {Uint8Array} */ b) => b, () => null) : null;
    const text = async (/** @type {string} */ name) => { const kept = group?.files?.find((/** @type {any} */ f) => f.name === name)?.text; if (kept != null) return kept; const b = await bytes(name); return b ? new TextDecoder().decode(b) : null; };
    const roots = await U.programs.whyRoots(files, await text("plan.json"), await text("prov.json"));
    const estimates = await Promise.all(roots.map(n => n ? text("est-" + n + ".json") : null));
    const dets = await Promise.all(roots.map(async n => { const b = n ? await bytes("det-" + n + ".mzfeatf") : null; return b ? (G.MZLAB_DESKTOP ? base64(b) : b) : null; }));
    const paths = await Promise.all(files.map(async f => (await U.programs.indexes(F, [f])).paths[0] || ""));
    const request = JSON.stringify({ ...query, estimates, filter: await text("flt.json"), filter_products: await text("tpv.json"), hypotheses: await text("tpg.json"), parent: query.parent || await text("parent.json") });
    const sha = [...new Uint8Array(await crypto.subtle.digest("SHA-256", /** @type {BufferSource} */ (data)))].map(x => x.toString(16).padStart(2, "0")).join("");
    return JSON.parse(G.MZLAB_DESKTOP ? await pool.rowWhy({ table: data, samples, sha, request, paths, dets }) : await pool.ident("feat", "flow_why", { table: data, samples, request, paths, dets }));
  }
  // Keep the engine's row IDs and order. Only the current group's annot.level output applies: the regulatory step writes the same rows again, with their lists.
  /** @param {any[]} files */
  function annotation(files) {
    const all = files.filter(f => /^\s*\{\s*"format"\s*:\s*"annot\/1"/.test(f.text)), plain = all.filter(f => !U.lists.listed(f)), outputs = plain.length ? plain : all;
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
  /** The sampling time of each file, in the unit the samples share (minutes when they do not), and that unit. @param {string} text samples/1 */
  function times(text) {
    const timed = (text && JSON.parse(text).samples || []).filter((/** @type {any} */ s) => s.time_min != null), units = new Set(timed.map((/** @type {any} */ s) => s.time_unit)), own = units.size === 1 && timed.every((/** @type {any} */ s) => s.time != null);
    return { unit: own ? [...units][0] : "min", of: new Map(timed.map((/** @type {any} */ s) => [s.file, own ? s.time : s.time_min])) };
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
  /** A time course, else a bar per file. @param {any[]} files @param {string} samples the text of samples/1 */
  function trends(files, samples) {
    if (files.length < 2) return null;
    const { of: at, unit } = times(samples), places = inTime(files, samples);
    const controls = new Set((samples && JSON.parse(samples).samples || []).filter((/** @type {any} */ s) => /^(blank|dark)/i.test(s.kind || "")).map((/** @type {any} */ s) => s.file));
    const ordered = places.map(i => ({ i, file: files[i].file, time: controls.has(files[i].file) ? null : at.get(files[i].file) }));
    const series = [...new Set(ordered.map(f => f.time).filter(Number.isFinite))];
    const curve = series.length > 1, from = series[0], span = (series.at(-1) - from) || 1;
    const wide = Math.min(12, 88 / places.length), HIGH = 44, BASE = HIGH - 3;
    const x = (/** @type {any} */ p) => 4 + 88 * (p.time - from) / span;
    return {
      head: curve ? I18N.t("flow.trend.time", { from, to: series.at(-1), unit }) : I18N.t("flow.trend.files"),
      /** @param {any[]} [cells] */
      draw(cells = []) {
        const points = curve ? U.course.series(ordered, cells) : ordered.map(f => ({ ...f, area: cells[f.i]?.area }));
        const top = Math.max(...points.map((/** @type {any} */ p) => Number.isFinite(p.area) ? p.area : -Infinity));
        if (!Number.isFinite(top)) return document.createTextNode("—");
        const best = points.find((/** @type {any} */ p) => p.area === top);
        const said = I18N.t("flow.trend.top", { at: curve ? best.time + " " + unit : best.file });
        const svg = mark("svg", { height: HIGH, role: "img", "aria-label": said, class: "flow-trend" });
        const y = (/** @type {number} */ a) => BASE - (BASE - 5) * Math.max(0, a) / (top || 1);
        // The lines take the width of the cell, the points stay round.
        const plot = mark("svg", { viewBox: `0 0 96 ${HIGH}`, width: "100%", height: HIGH, preserveAspectRatio: "none" });
        svg.append(plot);
        if (curve) {
          U.course.shade(svg, plot, points, samples, unit, x, BASE);
          for (const part of U.course.segments(points, "plotted")) plot.append(mark("polyline", { points: part.map((/** @type {any} */ p) => x(p).toFixed(1) + "," + y(p.plotted).toFixed(1)).join(" ") }));
          for (const p of points) svg.append(U.course.marker(mark("circle", { cx: (x(p) / .96).toFixed(1) + "%", cy: y(p.plotted ?? 0), r: p.area == null ? 2.5 : 2 }), p));
          U.course.inspect(svg, points, unit, (/** @type {any} */ p) => x(p) / 96);
        } else {
          const title = Object.assign(mark("title", {}), { textContent: said });
          svg.prepend(title);
          for (const [n, p] of points.entries()) if (Number.isFinite(p.area)) plot.append(mark("rect", { x: 4 + wide * n, y: Math.min(BASE - .5, y(p.area)), width: Math.max(.5, wide - 1), height: Math.max(.5, BASE - y(p.area)) }));
        }
        return svg;
      },
    };
  }
  /** @param {string} tag @param {string} text */
  const number = (tag, text) => { const cell = node(tag, text); cell.className = "num"; return cell; };
  /** @param {HTMLElement} host @param {any} doc @param {any} find @param {HTMLElement} filters @param {(rows:any[])=>void} draw @param {boolean} unit unit resolution: the window is in Da
   * @param {((setting: {step: string, param: string}) => void) | null} change opens Advanced on a setting */
  function massSearch(host, doc, find, filters, draw, unit, change) {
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
    const search = document.createElement("details"), action = node("summary", I18N.t("flow.mass.find"));
    search.className = "flow-ion-search";
    search.append(action, form);
    host.append(search);
    function clear() {
      generation++;
      action.textContent = I18N.t("flow.mass.find");
      note.textContent = "";
      hits.clear();
    }
    form.oninput = () => {
      if (note.textContent) shown();
    };
    form.onsubmit = async event => {
      event.preventDefault();
      const run = ++generation;
      action.textContent = I18N.t("flow.mass.find") + " · " + mz.value;
      for (const el of filters.children) el.setAttribute("aria-pressed", "false");
      note.textContent = I18N.t("flow.mass.busy");
      try {
        const result = await find(mz.valueAsNumber, unit ? width.valueAsNumber / mz.valueAsNumber * 1e6 : width.valueAsNumber, rt.value ? rt.valueAsNumber : undefined);
        if (run !== generation || !form.isConnected) return;
        hits.clear();
        for (const row of result.rows) hits.set(String(row.id), row.ions);
        const rows = doc.rows.filter((/** @type {any} */ r) => hits.has(String(r.id)));
        const said = result.why?.message;
        if (rows.length !== hits.size && !said) throw Error();
        note.textContent = result.status !== "complete" ? I18N.t("flow.mass.unavailable") :
          rows.length ? I18N.t("flow.mass.count", { n: rows.length }) : said || I18N.t("flow.mass.none");
        draw(rows);
        // the sentence names a row of the table: one click shows it
        const at = doc.rows.find((/** @type {any} */ r) => result.why?.row != null && r.id === result.why.row);
        if (!rows.length && at) note.append(" ", button(I18N.t("flow.why.row", { id: at.id }), () => { hits.set(String(at.id), []); draw([at]); }));
        // the sentence names the setting that decided: Advanced opens on that field of the plan
        const set = result.why?.setting;
        if (!rows.length && set) {
          const go = button(I18N.t("flow.why.setting", { name: set.step + "." + set.param }), () => change?.(set));
          go.disabled = !change;
          if (!change) go.title = I18N.t("flow.why.files");
          note.append(" ", go);
        }
      } catch (_) {
        if (generation === run) { hits.clear(); draw([]); note.textContent = I18N.t("flow.mass.failed"); }
      }
    };
    /** the m/z typed in the settings in the place of a molecule */
    const start = () => { if (U.mass) { search.open = true; mz.value = U.mass; form.requestSubmit(); } };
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
  /** The molecule first, then its products. @param {any} doc */
  const products = doc => doc.rows.filter(product).sort((/** @type {any} */ a, /** @type {any} */ b) => Number(b.tp === "parent") - Number(a.tp === "parent") || (a.proposal?.place ?? 0) - (b.proposal?.place ?? 0));
  /** What a row is for the molecule, when its name does not say it already. @param {any} r */
  function role(r) {
    if (r.proposal?.possible) return I18N.t("flow.goal.role.possible");
    return !ROLES[r.tp] || product(r) && proposed(r) && !(U.steps.named(r) && r.name) ? "" : I18N.t(ROLES[r.tp]);
  }
  /** The row of the molecule takes the name it was searched with. @param {any} doc @param {string | null} [parent] the text of parent.json */
  function name(doc, parent) {
    const row = parent && doc.rows.find((/** @type {any} */ r) => r.tp === "parent"), { name: text, formula } = parent ? JSON.parse(parent) : /** @type {any} */ ({});
    if (row && text && text !== formula && !U.steps.named(row)) row.name = text;
  }
  /** The product proposed for a row: its name and formula, or nothing. A weak one is only a note, and a tentative formula waits in the page of the row. @param {any} r */
  const proposed = r => r.proposal && r.tp !== "weak" ? [r.proposal.name, !r.proposal.tentative && r.proposal.formula].filter(Boolean).join(", ") : "";
  /** What stands for a row without a name: its mass and time. @param {any} r */
  const placed = (/** @type {any} */ r, /** @type {number} */ digits) => r.mz == null || r.rt == null ? I18N.t("flow.start.signal") + " " + r.id : "m/z " + massOf(r, r.q3 ? 1 : digits) + ", " + r.rt.toFixed(2) + "\u00a0min";
  /** The name of a row and, apart, the formula proposed for it. @param {any} r @param {string} [status] of the library search @param {number} [digits] decimals of the m/z that stands for a missing name */
  const nameOf = (r, status, digits = 4) => ({ name: (U.steps.named(r) && r.name) || proposed(r) && r.proposal.name || status || placed(r, digits), formula: !r.proposal?.tentative && r.proposal?.formula || "" });
  /** The box of the table: on a narrow screen it scrolls sideways, also from the keyboard. */
  function sideways() {
    const box = Object.assign(node("div"), { className: "flow-table", tabIndex: 0 });
    box.setAttribute("role", "region");
    box.setAttribute("aria-label", I18N.t("flow.start.flow.results"));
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
  /** @param {HTMLElement} name @param {any} about @param {any} r */
  function evidenceLines(name, about, r) {
    if (about.suspects(r).length) name.append(U.suspects.line(about.suspects(r)));
    if (about.lists(r).length) name.append(U.lists.line(about.lists(r)));
    if (about.others(r).length) name.append(U.pairs.line(about.others(r)));
    name.append(U.traits.line(about.traits(r)) || "", U.course.line(about.course(r)) || "");
  }
  /** the column of the drawings of the structures */
  const DRAWN = { key: "structure", get head() { return U.productPreviews.heading(); }, value: (/** @type {any} */ r) => product(r) && r.proposal?.formula ? 1 : null, cell: () => node("td") };
  /** The cells after the name, each with the key of its column. @param {HTMLTableRowElement} tr @param {any[]} cols @param {any} r @param {(cell: HTMLTableCellElement) => void} draw */
  function cellsOf(tr, cols, r, draw) {
    for (const c of cols.slice(1)) {
      const cell = /** @type {HTMLTableCellElement} */ (c.cell(r));
      cell.dataset.col = c.key;
      tr.append(cell);
      if (c.key === "structure") draw(cell);
    }
  }
  /** @param {HTMLElement} host @param {any} doc @param {string} annot @param {number} digits decimals of m/z @param {Map<string, any>} other what SIRIUS and GNPS2 say of a row
   * @param {any} find the search by mass in the table @param {any} about what the page of a row needs of the run, and the bar of the filters (flow-button-find.js) @param {string} samples the text of samples/1 */
  function table(host, doc, annot, digits, other, find, about, samples) {
    const byId = matches(doc, annot);
    const filters = node("div"), view = sideways(), searched = doc.rows.some((/** @type {any} */ r) => r.tp && r.tp !== "none");
    const decisions = new Map(doc.review.map((/** @type {any} */ r) => [r.id, r]));
    const measures = new Map(doc.measures.map((/** @type {any} */ r) => [r.id, r.cells]));
    const map = about.parent && searched ? U.overview.overview(products(doc), about.parent, about.arcs, (/** @type {any} */ r) => nameOf(r).name) : null;
    about.controls = map && U.overview.controls(doc.files, samples, measures, about.polarity);
    if (map) host.append(map.box);
    const { hits, clear, start } = massSearch(host, doc, find, filters, draw, digits === 1, about.change);
    const trend = trends(doc.files, samples);
    /** @param {any} r */
    const levelOf = r => decisions.get(r.id)?.decided || (byId.get(String(r.id))?.state === "clue" || r.level === "0" ? null : r.level);
    const course = [...U.course.columns(doc.rows, about.course), ...U.conditions.columns(about.conditions)];
    const levels = doc.rows.some(levelOf), delta = (/** @type {any} */ r) => !isTp(r) || !about.parent ? null : r.mz - about.parent.mz, statusOf = (/** @type {any} */ r) => statusText(byId.get(String(r.id))?.state);
    /** @param {any} r */
    const known = r => ({ ...about, doc, digits, samples, measures, role, name: (/** @type {any} */ x) => nameOf(x, statusOf(x), digits), mass: (/** @type {any} */ x) => massOf(x, digits),
      info: { status: statusOf(r), rivals: byId.get(String(r.id))?.rivals || [], decision: decisions.get(r.id), level: levelOf(r), said: other.get(String(r.id)) } });
    const split = U.split.wrap(view, known), order = U.grid.order(), top = (/** @type {any} */ r) => largest(doc.files, measures.get(r.id));
    const data = U.grid.base({ levels, level: levelOf, mass: (/** @type {any} */ r) => massOf(r, digits), area: short, top, rows: doc.rows, trend, cells: (/** @type {any} */ r) => measures.get(r.id), delta, pair: (/** @type {any} */ r) => about.others(r)[0] && about.partner(about.others(r)[0]), side: (/** @type {any} */ r) => about.others(r)[0].side });
    host.append(U.conditions.about(about.conditions), U.grid.toolbar(filters, about.finder?.box), split.box);
    function draw(/** @type {any[]} */ every, extra = /** @type {any[]} */ ([]), tp = false) {
      let rows = about.finder ? about.finder.keep(every, doc.rows.length, () => draw(every, extra, tp)) : every;
      const named = { key: "name", head: I18N.t("flow.start.signal"), fixed: true, value: (/** @type {any} */ r) => nameOf(r, statusOf(r), digits).name, cell: () => node("td") };
      const drawn = tp && about.sites?.parent && about.previews ? [DRAWN] : [];
      const all = [named, data[0], ...drawn, ...U.chains.columns(doc.rows, about.chains), ...data.slice(1), ...course.map((c, i) => ({ key: "course" + i, ...c })), ...extra.map((c, i) => ({ key: "extra" + i, ...c }))];
      const cols = all.filter(U.grid.shown), grid = document.createElement("table"), head = grid.createTHead().insertRow();
      U.grid.place(view, about.finder?.columns, all, () => draw(every, extra, tp));
      order.head(head, cols, () => draw(every, extra, tp));
      rows = order.apply(all, rows);
      const previews = about.previews?.begin(drawn.length > 0);
      let limit = 0;
      const body = grid.createTBody(), more = button(I18N.t("flow.start.show.more"), page);
      map?.clear();
      view.replaceChildren(grid, more);
      function page() {
        for (const [i, r] of rows.slice(limit, limit + 100).entries()) {
          const tr = body.insertRow(), at = limit + i, said = other.get(String(r.id)), line = said && U.programs.line(said);
          tr.dataset.uid = r.row_uid;
          const show = button(nameOf(r, statusOf(r), digits).name, () => split.show(show, rows, at));
          if (product(r)) map?.bind(r, show);
          chem(show, show.textContent || "", { formulas: [r.proposal?.formula] });
          const name = tr.insertCell();
          ionNames(name, show, hits.get(String(r.id)) || [], r, digits);
          const note = role(r), detected = isTp(r) && about.controls?.summaryOf(r);
          if (note) name.append(node("small", note));
          if (detected) show.title = detected;
          if (line) name.append(line);
          evidenceLines(name, about, r);
          cellsOf(tr, cols, r, cell => previews?.(cell, r, known(r), show));
          if (i === 0 && more.matches(":focus-visible")) show.focus();
        }
        limit += 100;
        more.hidden = limit >= rows.length;
      }
      page();
      map?.refresh(rows, page);
    }
    /** @param {string} name @param {(r:any)=>boolean} match */
    function tab(name, match) {
      const rows = () => match === product ? U.order.sort(products(doc)) : doc.rows.filter(match);
      const mine = match === product ? U.order.columns(products(doc), () => draw(rows(), mine, true)) : [];
      const b = button(name + " (" + rows().length + ")", () => {
        clear();
        for (const el of filters.children) { el.setAttribute("aria-pressed", String(el === b)); el.classList.toggle("was", el === b); }
        draw(rows(), mine, match === product);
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
    for (const [word, of] of [["flow.both.tab", about.others], ["flow.lists.tab", about.lists], ["flow.suspects.tab", about.suspects]]) if (doc.rows.some((/** @type {any} */ r) => of(r).length)) tab(I18N.t(word), r => of(r).length > 0);
    for (const [tabs, of] of [[U.traits.TABS, about.traits], [about.courses, about.course], [U.conditions.TABS, about.conditions.of], [U.chains.TABS, about.chains.of]]) for (const [word, has] of tabs) if (doc.rows.some((/** @type {any} */ r) => has(of(r)))) tab(word, r => has(of(r)));
    if (searched && !doc.rows.some(isTp)) tab(I18N.t("flow.start.tp"), isTp);
    filters.querySelector("button")?.click();
    start();
    return U.rows.picker(doc, filters, view, clear, draw);
  }
  /** New run, with this part of the settings in view. @param {HTMLElement} host @param {string} part */
  function newRun(host, part) {
    U.first = part;
    /** @type {HTMLDialogElement | null} */ (host.closest("dialog"))?.close();
  }
  /** why a group has no table, or lacks a step: the name of the step and the text of the engine error @param {any} F @param {any} g @param {any} plan */
  function problem(F, g, plan) {
    const { instance, error_key: key, params } = g.problem, inst = plan?.plan.steps.find((/** @type {any} */ s) => s.id === instance);
    return [inst ? F.nameOf(inst.step.split("@")[0])[0] : instance, U.reason(key, params)].filter(Boolean).join(": ");
  }
  /** The package of a group: the one it was opened from, or a new one. @param {any} F @param {any} g @param {any} group @returns {Promise<Uint8Array>} */
  async function packed(F, g, group) {
    await G.TPLAZY.load("flow-button-package.js");
    return group.bytes || U.package.save(F, g, group);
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
   * @param {any} both what the run paired (flow-button-pairs.js) @param {any[]} [libraries] the library files of the run; a result that is opened again has none */
  async function shown(host, panel, F, g, group, plan, prefix, changed, both, libraries) {
    const box = node("div"), annot = annotation(group?.files || []);
    const path = group?.attrib ? "" : await tableOf(F, g, plan), beside = path.replace(/\.mzfeat$/, ".hits.json");
    const bytes = async () => group?.table || await F.batch.read(path);
    // The plan predates any per-file failure. Use the final engine pass for both consumers.
    const samples = group?.samples ?? plan?.samples, unit = group?.unit || UNIT.includes(g.preset);
    // The best rows are shown first. The document keeps the order of the table: the proposals and the reports count on it.
    const best = group?.attrib && !group.table ? {} : JSON.parse(await (await engine(F, await bytes(), samples)).attrib({ order: "evidence", ...(annot ? { annot } : {}) }));
    const doc = group?.attrib || inTable(best);
    const products = doc.rows.some((/** @type {any} */ r) => r.tp && r.tp !== "none");      // what the table itself says: `proposals` writes on the rows too
    U.rows.proposals(doc, group?.files || []);
    name(doc, plan?.parent);
    let hits = group?.hits || (path ? await F.batch.read(beside).then((/** @type {Uint8Array} */ b) => new TextDecoder().decode(b), () => null) : null);
    const files = doc.files.map((/** @type {any} */ f) => f.file), searched = plan?.plan.steps.find((/** @type {any} */ s) => s.step.startsWith("table.match@"));
    const row = async (/** @type {number} */ id) => (await engine(F, await bytes(), samples)).row(id);
    // a result saved before the tables were kept has rows and no table to search
    const find = async (/** @type {any[]} */ ...query) => {
      if (group?.attrib && !group.table) return { status: "members_unavailable", rows: [] };
      const found = await (await engine(F, await bytes(), samples)).find(...query);
      // nothing is shown for the search: say at which step the signal stops
      const shown = found.rows.some((/** @type {any} */ h) => doc.rows.some((/** @type {any} */ r) => String(r.id) === String(h.id) && (all || !kept || kept.has(r.id))));
      if (!shown && found.status === "complete") found.why = await why(F, group, g.run, files, await bytes(), samples, { mz: query[0], ...(unit ? { da: Math.round(query[0] * query[1]) / 1e6 } : { ppm: query[1] }), parent: plan?.parent, ...(query[2] == null ? {} : { rt: query[2] }) }).catch(() => null);
      return found;
    };
    const order = inTime(doc.files, samples), kept = U.rows.kept(group?.files || [], products), formulas = U.rows.formulas(group?.files || []), suspects = U.suspects.found(group?.files || []), traits = U.traits.found(group?.files || []);
    doc.leftOut = kept ? doc.rows.filter((/** @type {any} */ r) => !kept.has(r.id)).length : 0;
    let all = !doc.leftOut;
    const parent = doc.rows.find((/** @type {any} */ r) => r.tp === "parent"), json = (/** @type {string} */ sign) => JSON.parse((group?.files || []).find((/** @type {any} */ f) => /\.json$/.test(f.name) && f.text.includes(sign))?.text || "null");
    const schemeId = plan?.plan.steps.find((/** @type {any} */ s) => s.step.startsWith("tp.scheme@"))?.id, scheme = schemeId && (group?.files || []).find((/** @type {any} */ f) => f.name === schemeId + ".svg")?.text;
    // a new run with the same choices, and Advanced on the setting (flow-button-canvas.js); null when the files of this result are not open
    const open = F.dataFiles?.() || [], change = open.length && g.files?.every((/** @type {any} */ f) => open.includes(f.file) || open.includes(F.diskOf(f.file))) ? (/** @type {any} */ set) => { U.goal = { group: g.group, ...set }; newRun(host, "find"); } : null;
    if (group?.files?.some((/** @type {any} */ f) => f.name.endsWith(".pairing.json"))) {
      await G.TPLAZY.load("flow-button-canvas.js");
      U.canvas.parentChoices(host, group, plan, change);
    }
    const arcs = schemeId && group?.files?.find((/** @type {any} */ f) => f.name === schemeId + ".csv")?.text;
    const about = { finder: U.find.bar(group, { table: bytes, samples, parent: plan?.parent || "", prefix: () => prefix + U.saves.named(g.group, !!group?.bytes), leftOut: () => all }), previews: parent && U.productPreviews(), msn: async () => U.msn?.read(await bytes()) || [], F, arcs, polarity: U.words.polarity(plan), change, order, parent, imported: group?.origin, scheme, sites: json('"schema":"sites/1"'), family: json('"format":"ionnet/1"'), formulas, suspects, traits, course: U.course.found(group?.files || [], doc.rows), courses: U.course.tabs(group?.files || []), conditions: U.conditions.found(group?.files || [], doc.rows), lists: U.lists.found(group?.files || []), chains: U.chains.found(group?.files || []), others: both.found(g.group), partner: both.row, o: { files, samples, unit, table: bytes, row, libraries, search: searched } };
    let pick = (/** @type {(row: any) => boolean} */ _) => false; const draw = () => {
      const other = hits ? U.programs.index(hits) : new Map();
      doc.returned = other.size;
      box.replaceChildren(...(doc.parentMissing ? [node("p", I18N.t("flow.dig.parentMissing"))] : []));
      const rows = best.order ? best.order.map((/** @type {number} */ at) => doc.rows[at]) : doc.rows;
      pick = table(box, { ...doc, rows: all ? rows : rows.filter((/** @type {any} */ r) => kept.has(r.id)) }, annot, unit ? 1 : 4, other, find, about, samples);
    };
    /** @param {string | null} text */
    async function keep(text) {
      if (path) await F.batch.keep(beside, text);
      else group.bytes = await U.package.put(group.bytes, "hits/" + group.stem + ".json", text);
      hits = text;
      draw();
      changed();
    }
    both.shown(g.group, doc.rows, () => draw());
    if (doc.leftOut) host.append(U.rows.hidden(doc.leftOut, (/** @type {boolean} */ show) => { all = show; draw(); }));
    host.append(box);
    draw();
    const made = (group?.files || []).filter((/** @type {any} */ f) => /\.classes\.(samples|features)\.csv$/.test(f.name)); if (made.length) G.TPLAZY.load("flow-results.js", "flow-views-classes.js").then(() => G.FLOW.classesBox(host, made, (/** @type {any} */ row) => pick(U.rows.same.bind(null, row))));
    // SIRIUS and GNPS2 need accurate masses and the raw files: an imported table has no block, a unit-resolution group has the block only to show what a saved result holds.
    if (!group?.origin && (!unit || hits)) U.programs.mount(panel, F, { name: g.group, files, samples, prefix, hits, table: bytes, pol: U.words.polarity(plan), engine: async (/** @type {any} */ request) => (await engine(F, await bytes(), samples)).attrib(request), keep });
    return { doc, samples, files, bytes };
  }
  /** `group.attrib` is the table of a saved result: it is shown as it is.
   * @param {HTMLElement} host @param {any} result @param {any} F @param {any[]} plans */
  async function results(host, result, F, plans) {
    const view = U.steps.row(true), files = view.panel("files"), out = view.panel("export"), tables = [];
    view.box.classList.add("flow-complete");
    host.append(view.box);
    await G.TPLAZY.load("flow-button-overview.js", "flow-button-previews.js", "flow-button-programs.js", "flow-button-export.js", "flow-button-find.js", "flow-button-split.js", "flow-button-grid.js", "flow-button-chains.js", "flow-button-methods.js", "flow-button-pairs.js");
    const both = await U.pairs.read(F, result.doc);
    U.words.signs(result.doc, plans);
    const partial = result.doc.groups.some((/** @type {any} */ g) => g.state === "partial");
    if (partial) host.prepend(node("h3", I18N.t("flow.page.partial")));
    U.steps.used(F, view, plans);
    if (result.doc.groups.some((/** @type {any} */ g) => g.notes?.some(U.steps.unsearched))) view.panel("identify").prepend(U.steps.noLibrary(() => newRun(host, "identify")));
    for (const why of both.failed) host.append(Object.assign(node("p", I18N.t("flow.both.tab") + ": " + why), { className: "flow-problem" }));
    // a file that was gone at the start of the run is in no group: without this line only the number of files says it
    for (const f of result.doc.left_out || []) if (f.reason === "unreadable") host.append(Object.assign(node("p", U.words.left(f, result.doc.preset)), { className: "flow-problem flow-omitted" }));
    let outputs = (result.json ? 1 : 0) + both.files.length;
    for (const g of result.doc.groups) {
      const heading = [U.words.group(g, result.doc.groups), g.state === "complete" ? "" : U.words.state(g.state)].filter(Boolean).join(", ");
      files.append(node("p", heading));
      if (result.doc.groups.length > 1 || g.state === "stopped") host.append(node("h3", heading));
      if (g.problem) {
        const why = node("p", problem(F, g, plans.find(p => p.id === g.group)));
        why.className = "flow-problem";
        host.append(why);
      }
      const list = node("ul");
      files.append(list);
      for (const f of g.files) {
        list.append(node("li", [f.file, U.words.role(f.role), f.state === "done" ? "" : U.words.state(f.state)].filter(Boolean).join(", ")));
        if (f.state !== "error") continue;
        const why = node("p", [I18N.t("flow.page.omitted"), f.file, f.step, U.reason(f.error_key)].filter(Boolean).join(", "));
        why.className = "flow-problem flow-omitted";
        host.append(why);
      }
      const prefix = g.state === "partial" ? "partial-" : "";
      const group = result.groups.find((/** @type {any} */ x) => x.group === g.group);
      outputs += (group?.files || []).length + (group?.record ? 1 : 0) + (group?.record?.run_report && !group.origin ? 1 : 0);
      if (result.doc.groups.length > 1) out.append(node("p", U.words.group(g, result.doc.groups)));
      const saves = U.saves.files(F, g, group, plans.find(p => p.id === g.group)?.plan.steps || [], prefix, () => packed(F, g, group));
      out.append(...saves);
      // a table of another program had no run here
      if (!group?.origin) view.whenOpen("export", U.methods.mount(out, saves[0], F, group, { label: result.doc.groups.length > 1 ? U.words.group(g, result.doc.groups) : "", name: prefix + U.saves.named(g.group, !!group?.bytes) + "-methods.xlsx" }));
      if (!g.table) continue;
      try {
        const plan = plans.find(p => p.id === g.group), { doc, samples, files: names, bytes } = await shown(host, view.panel("identify"), F, g, group, plan, prefix, found, both, result.libraries);
        if (!host.isConnected) return;
        tables.push(doc);
        if (!group?.origin) saves[0].append(U.saves.mztab(F, { name: g.group, label: result.doc.groups.length > 1 ? U.words.group(g, result.doc.groups) : "", files: names, samples, prefix, table: bytes, pol: U.words.polarity(plan) }));
        U.reportPicker(host, { doc, group, samples, prefix, batch: result.json, F, digits: group?.unit || UNIT.includes(g.preset) ? 1 : 4, saved: () => packed(F, g, group) });
      } catch (error) { host.append(node("p", I18N.t("flow.start.cannot.read.attribution") + String(error))); }
    }
    if (result.json) {
      // one group: the last line of its list; more groups: a list of its own
      const lists = out.querySelectorAll(".flow-saves"), list = lists.length === 1 ? lists[0] : node("ul");
      list.className = "flow-saves";
      list.append(...U.pairs.lines(both, partial ? "partial-" : ""), U.saves.line(button(I18N.t("flow.start.save.batch.report"), () => save(partial ? "partial-batch.json" : "batch.json", result.json)), I18N.t("flow.export.batch")));
      if (lists.length !== 1) out.append(list);
    }
    found();
    U.mass = 0;
    const rows = tables.flatMap(t => t.rows);
    if (rows.length && !rows.some(r => r.tp && r.tp !== "none")) host.prepend(button(I18N.t("flow.goal.again"), () => newRun(host, "molecule")));
    function found() { U.steps.found(view, result.doc, tables, outputs); }
  }
  U.results = results;
  Object.assign(U, { times, tableOf });
})();
