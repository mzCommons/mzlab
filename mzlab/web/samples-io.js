// @ts-check
"use strict";
// The sample table as a file: the Rust of mzlab-core reads and writes it (api/samples/import, export), so the page, the app and mzlab-cli give the
// same columns, missing values and origins. Here only: which part of samples/1 each column of the loading table is (columns-samples.js, NB.sampleCols
// and NB.sampleEx), and what a table read back changes. Lazy (loadScript("samples-io.js")).
window.SAMPLE_IO = (() => {
  // a column of the loading table that samples/1 has as a field
  const FIELD = /** @type {Record<string, string>} */ ({ batch: "batch", matrix: "matrix", note: "note", acq: "acquired" });
  // the other preset columns: a free column under a name that is the same whatever the page language (name, type, unit)
  const NAMED = /** @type {Record<string, string[]>} */ ({ dil: ["dilution", "number"], vol: ["injection_volume", "number", "µL"], rep: ["replicate_label", "text"], vial: ["vial", "text"],
    operator: ["operator", "text"], instr: ["instrument", "text"], pol: ["polarity_label", "text"] });
  // a column of the user under one of these headers would be read back as the field
  const TAKEN = new Set(("filename file file_name name sample sample_name sample_id sample_type role type time time_min time_unit concentration concentration_unit replicate replicate_group " +
    "time_confirmed series condition polarity matrix batch acquired group note compound dose provenance sha256 sub_sample blank_kind injection_order istd reinjection phase reactor").split(" "));
  // the replicate written as a label (samples/1 numbers the replicates)
  const GROUP = "replicate_group";

  const state = () => /** @type {any} */ (NB.sampleCols || {});
  const customs = () => /** @type {any[]} */ (Array.isArray(state().custom) ? state().custom : []);
  const cellsOf = () => /** @type {Record<string, any>} */ (NB.sampleEx && typeof NB.sampleEx === "object" ? NB.sampleEx : {});
  const headerKey = (/** @type {string} */ name) => name.trim().split(/[\s-]+/).join("_").toLowerCase();
  const num = (/** @type {unknown} */ v) => { const s = String(v).trim().replace(",", "."); return s === "" ? NaN : Number(s); };
  const filled = (/** @type {unknown} */ v) => v != null && v !== "";

  /** the free columns: every one of the user, and each preset that is shown or holds a value @param {Set<string>} held */
  function specs(held) {
    const on = new Set(state().on || []), /** @type {any[]} */ out = [];
    for (const [id, [name, kind, unit]] of Object.entries(NAMED)) if (on.has(id) || held.has(id)) out.push({ id, name, kind, unit });
    for (const c of customs()) {
      const base = TAKEN.has(headerKey(c.name)) || Object.values(NAMED).some(x => x[0] === c.name) ? `${c.name} column` : c.name;
      let name = base, n = 2;
      while (out.some(o => o.name === name)) name = `${base} ${n++}`;
      out.push({ id: c.id, name, kind: c.type, unit: c.unit || undefined, values: c.values });
    }
    return out;
  }

  /** the date of acquisition as the table shows it: typed, or the one the file states */
  const acquired = (/** @type {any} */ f, /** @type {any} */ mine) => {
    const api = /** @type {any} */ (window).COLS?.api;
    return api && (state().on || []).includes("acq") ? api.acq(fileBase(f.file)) : mine.acq;
  };

  /** the samples/1 of the open files with every column of the loading table @param {any[]} files @param {string} [tunit] the unit the times are written in */
  function doc(files, tunit = "min") {
    const d = SAMPLES_DOC.doc(files), mine = files.map(f => cellsOf()[fileBase(f.file)] || {});
    const columns = specs(new Set(mine.flatMap(m => Object.keys(m).filter(k => filled(m[k]))))).map(s => {
      const values = mine.map(m => m[s.id]).filter(filled);
      // a number or a date column stays one only while every value fits
      const kind = (s.kind === "number" && values.some(v => !Number.isFinite(num(v)))) || (s.kind === "date" && values.some(v => !/^\d{4}-\d\d-\d\d/.test(String(v)))) ? "text" : s.kind;
      return { ...s, kind, values: kind === "category" ? [...new Set([...(s.values || []), ...values.map(String)])] : undefined };
    });
    let grouped = false;
    d.samples.forEach((/** @type {any} */ s, /** @type {number} */ i) => {
      const f = files[i], m = mine[i], /** @type {Record<string, unknown>} */ extra = {}, missing = { ...s.missing };
      for (const [id, field] of Object.entries(FIELD)) {
        const v = id === "acq" ? acquired(f, m) : m[id];
        if (filled(v)) s[field] = String(v);
      }
      for (const c of columns) {
        const v = m[c.id];
        if (!filled(v)) continue;
        extra[c.name] = c.kind === "number" ? num(v) : String(v);
        delete missing[c.name];
      }
      if (f.rep) {
        if (/^[1-9]\d{0,8}$/.test(f.rep)) s.replicate = +f.rep;
        else { extra[GROUP] = f.rep; grouped = true; }
      }
      // the place of the «Order» column, when it is shown
      const order = /** @type {any} */ (window).ORDER;
      const at = m.injection_order ?? (order?.shown() ? Number(order.value(fileBase(f.file))) : 0);
      if (Number.isInteger(at) && at >= 1) s.injection_order = at;
      // a blank or a standard that was given a time keeps it in the table
      if (s.time == null && f.time != null) Object.assign(s, { time: +f.time, time_min: +f.time, time_unit: "min", time_confirmed: f.tconf !== false });
      if (s.time != null) delete missing.time;
      if (s.concentration != null) delete missing.concentration;
      if (tunit !== "min" && s.time != null && s.time_unit === "min") { s.time /= TIME_UNITS[/** @type {keyof typeof TIME_UNITS} */ (tunit)]; s.time_unit = tunit; }
      if (Object.keys(extra).length) s.extra = extra; else delete s.extra;
      if (Object.keys(missing).length) s.missing = missing; else delete s.missing;
    });
    const declared = columns.map(({ id, ...c }) => c);
    if (grouped) declared.push({ name: GROUP, kind: "text" });
    return { ...d, ...(declared.length ? { columns: declared } : {}) };
  }

  /** an answer of the engine, or its error thrown */
  async function call(/** @type {string} */ op, /** @type {any} */ body) {
    const r = await SAMPLES_DOC.post(op, body);
    if (r.error_key) throw r;
    return r;
  }
  /** the table of the open files as `mzlab-cli sample export` writes it */
  const text = async (/** @type {any[]} */ files, separator = "\t") => (await call("export", { samples: doc(files, tunitGet()), separator })).text;
  /** a table to fill in: the files and what is already known of them */
  async function template(/** @type {any[]} */ files) {
    const keys = ["file", "kind", "time", "time_unit", "time_min", "time_confirmed", "concentration", "concentration_unit", "replicate", "series", "injection_order"];
    const samples = doc(files, tunitGet()).samples.map((/** @type {any} */ s) => Object.fromEntries(keys.map(k => [k, s[k]])));
    return (await call("export", { samples: { schema: "samples/1", samples } })).text;
  }
  /** the samples/1 of the open files as the engine writes it back */
  const current = async (/** @type {any[]} */ files) => JSON.parse((await SAMPLES_DOC.canonical(doc(files, tunitGet()))).json);

  /** what `got` (a samples/1) says that `sent` does not: the entries for SAMPLES.apply, the cells and the columns of the loading table
   *  @param {any} sent @param {any} got @param {any[]} files */
  function changes(sent, got, files) {
    const by = (/** @type {any} */ d) => new Map((d.samples || []).map((/** @type {any} */ s) => [s.file, s]));
    const was = by(sent), now = by(got), columns = [...customs()], on = new Set(/** @type {string[]} */ (state().on || []));
    const ids = new Map(specs(new Set(Object.keys(NAMED))).map(s => [s.name, s.id])), /** @type {string[]} */ added = [];
    const preset = new Map(Object.entries(NAMED).map(([id, [name]]) => [name, id]));
    for (const c of got.columns || []) {
      if (c.name === GROUP || ids.has(c.name)) continue;
      let id = preset.get(c.name);
      if (!id) {
        id = "c" + Date.now().toString(36) + columns.length;
        columns.push({ id, name: c.name, type: c.kind, unit: c.unit || "", ...(c.values ? { values: c.values } : {}) });
        added.push(c.name); on.add(id);
      }
      ids.set(c.name, id);
    }
    const /** @type {any[]} */ entries = [], /** @type {[string, string, any][]} */ cells = [];
    for (const f of files) {
      const a = /** @type {any} */ (was.get(f.file)), b = /** @type {any} */ (now.get(f.file));
      if (!a || !b || JSON.stringify(a) === JSON.stringify(b)) continue;
      const differ = (/** @type {(s: any) => any} */ pick) => JSON.stringify(pick(a) ?? null) !== JSON.stringify(pick(b) ?? null);
      const x = SAMPLES_DOC.fields(b), /** @type {any} */ e = { file: f.file, cx: x.cx };
      if (differ(s => s.kind)) e.role = x.role;
      if (differ(s => s.kind) || differ(s => s.time) || differ(s => s.time_unit) || differ(s => s.time_confirmed)) {
        e.time = x.time; e.tconf = x.tconf;
        // a blank or a standard keeps the time the table states
        if (!SAMPLES_DOC.TIMED.has(x.role)) { e.time = b.time_min ?? null; e.tconf = e.time == null || b.time_confirmed !== false; }
      }
      if (differ(s => s.concentration) || differ(s => s.concentration_unit)) {
        e.conc = x.conc; e.cunit = x.conc == null ? null : x.cunit || f.cunit || "mg/L";
      }
      if (differ(s => s.extra?.[GROUP])) e.rep = b.extra?.[GROUP] ?? "";
      else if (differ(s => s.replicate)) e.rep = String(b.replicate);
      entries.push(e);
      if (differ(s => s.injection_order)) cells.push([fileBase(f.file), "injection_order", b.injection_order]);
      const put = (/** @type {string | undefined} */ id, /** @type {any} */ v) => { if (!id) return; cells.push([fileBase(f.file), id, v]); if (filled(v)) on.add(id); };
      for (const [id, field] of Object.entries(FIELD)) if (differ(s => s[field] || null)) put(id, b[field] || null);
      for (const name of new Set([...Object.keys(a.extra || {}), ...Object.keys(b.extra || {}), ...Object.keys(b.missing || {})])) {
        if (name !== GROUP && (differ(s => s.extra?.[name]) || differ(s => s.missing?.[name]))) put(ids.get(name), b.extra?.[name] ?? null);
      }
    }
    return { entries, cells, columns, on: [...on], added };
  }

  /** what importing the table `from` would do; nothing is written until `apply` @param {string} from @param {string} name @param {boolean} add new columns too @param {any[]} files */
  async function plan(from, name, add, files) {
    const sent = await current(files);
    const r = await call("import", { text: from, name, add_columns: add, samples: sent });
    // the units read for a concentration written without one
    const bare = [...new Set(r.report.choices.filter((/** @type {any} */ c) => c.what === "bare_concentration").map((/** @type {any} */ c) => c.to || "mg/L"))];
    return { report: r.report, bare, ...changes(sent, r.samples, files) };
  }

  /** writes what `plan` or `changes` found @param {ReturnType<typeof changes>} c */
  function apply(c) {
    const all = { ...cellsOf() };
    for (const [base, id, v] of c.cells) {
      const mine = { ...all[base] };
      if (filled(v)) mine[id] = v; else delete mine[id];
      if (Object.keys(mine).length) all[base] = mine; else delete all[base];
    }
    NB.sampleEx = all;
    if (c.cells.length || c.added.length) NB.sampleCols = { ...state(), custom: c.columns, on: c.on };
    if (typeof nbSave === "function") nbSave();
    return OPENNOW.follow(() => SAMPLES.apply(c.entries));
  }

  /** a cell of the loading table was typed by hand: the record of what a table said of it goes */
  function edited(/** @type {any} */ f, /** @type {string} */ id) {
    const name = FIELD[id] || specs(new Set([id])).find(s => s.id === id)?.name;
    for (const key of ["missing", "provenance"]) {
      if (!name || !f.cx?.[key] || !(name in f.cx[key])) continue;
      const left = Object.fromEntries(Object.entries(f.cx[key]).filter(([n]) => n !== name));
      f.cx = { ...f.cx, [key]: Object.keys(left).length ? left : undefined };
    }
    // a matrix typed or cleared by hand wins over the one a table or the name gave
    if (name === "matrix" && f.cx?.matrix) f.cx = { ...f.cx, matrix: undefined };
    if (typeof uiSave === "function") uiSave();
  }

  return { doc, text, template, current, changes, plan, apply, edited };
})();
