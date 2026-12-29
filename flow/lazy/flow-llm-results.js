// @ts-check
// Flow (administrator mode): what the assistant may read of the last run (`table_check`, `table_rows`, `flow_read_result` of the catalog `tools/1`) and the source of the «Table check» reader.
// The numbers are the engine's: the table session of the Feature table view (PIPEQC: `tabcheck/1`, the rows of the sheet) and `context/1` for a CSV. This file picks the table, cuts to at most
// 50 rows and says the file names it read, for «Hide file names» (the machine hides them, `names.rs`). Read only. Loaded with flow-llm-tools.js. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (globalThis);
  const bad = (/** @type {string} */ key, /** @type {any} */ params) => ({ ok: false, content: { error_key: key, params: params || {} } });
  const good = (/** @type {any} */ content) => ({ ok: true, content });
  /** the most rows of one answer, the rows without `limit`, and the numbers per file one answer may carry */
  const MAX = 50, FEW = 20, CELLS = 600;
  /** the longest answer about a CSV, in bytes (the 4000 tokens of `context/1`) */
  const BYTES = 12000;
  /** the most MS2 peaks of one answer, and the peaks without `limit` */
  const PEAKS = 50, SOME = 30;
  /** the pool of the engine, for the traces of a row (the .mzidx of the series): the same one the Feature table view reads @returns {Promise<any>} */
  const enginePool = async () => (G.MZLAB_DESKTOP ? G.ATTRIBUTIO_CORE.pool() : F.runners.web && F.runners.web.available() ? F.runners.web.kit.getPool() : null);
  const isTable = (/** @type {any} */ r) => /\.mzfeat$/i.test(r.label || "") && !!(r.file || r.load);
  const limitOf = (/** @type {any} */ n) => Math.min(MAX, Math.max(1, Math.round(+n || FEW)));
  const round = (/** @type {any} */ v, /** @type {number} */ d) => (typeof v === "number" ? +v.toFixed(d) : v);
  const sig4 = (/** @type {any} */ v) => (typeof v === "number" ? +v.toPrecision(4) : v);

  /** the rows of the sheet of the engine (`[header, row, …]`) as the assistant reads them: the numbers of the row, in how many files it has a peak, its largest area and the area per file @param {any[][]} sheet @param {any[]} files */
  const reduced = (sheet, files) => {
    const head = sheet[0], area = files.map(f => head.indexOf(f.name + " area")), per = new Set(files.flatMap(f => [f.name + " area", f.name + " state"]));
    const own = head.map((h, i) => /** @type {[string, number]} */ ([h, i])).filter(([h]) => !per.has(h));
    return sheet.slice(1).map(r => {
      const o = /** @type {any} */ ({}), areas = area.map(i => (i < 0 || r[i] === null ? null : r[i])), found = areas.filter(a => a !== null);
      for (const [h, i] of own) if (r[i] !== null) o[h] = h === "mz" ? round(r[i], 4) : h.startsWith("rt") ? round(r[i], 3) : sig4(r[i]);
      return { ...o, files_with_peak: found.length, max_area: found.length ? sig4(Math.max(...found)) : null, areas: areas.map(sig4) };
    });
  };
  const OPS = /** @type {Record<string, (a: any, b: any) => boolean>} */ ({ eq: (a, b) => a === b || String(a) === String(b), lt: (a, b) => a < b, le: (a, b) => a <= b, gt: (a, b) => a > b, ge: (a, b) => a >= b });
  /** the rows asked for: by id in the order asked, else those of the filter (all without one) from the largest area down @param {any[]} rows @param {any} a @returns {any[] | null} null = the column does not exist */
  const chosen = (rows, a) => {
    if (Array.isArray(a.ids) && a.ids.length) { const by = new Map(rows.map(r => [String(r.id), r])); return a.ids.map((/** @type {any} */ i) => by.get(String(i))).filter(Boolean); }
    const w = a.where; let out = rows;
    if (w) {
      if (!rows.some(r => w.column in r && w.column !== "areas")) return rows.length ? null : [];
      const num = w.op === "eq" ? w.value : +w.value;
      out = rows.filter(r => r[w.column] !== undefined && r[w.column] !== null && OPS[w.op](r[w.column], num));
    }
    return [...out].sort((x, y) => (y.max_area || 0) - (x.max_area || 0));
  };

  /** the answer of `table_ms2` from a `row_traces/2`: the most intense peaks (at most 50, 30 without `limit`) by m/z with the intensity relative to the largest, the precursor, and never the name of a file
   *  @param {any} head @param {any} tr @param {any} limit */
  const ms2Answer = (head, tr, limit) => {
    const m = tr && tr.ms2;
    if (!m || !m.mz || !m.mz.length) return { ...head, ms2: false, note: "No MS2 scan was read for this row." };
    const top = m.mz.map((/** @type {number} */ mz, /** @type {number} */ i) => [mz, m.y[i]]).sort((/** @type {number[]} */ x, /** @type {number[]} */ y) => y[1] - x[1]), big = top[0][1] || 1;
    const cut = top.slice(0, Math.min(PEAKS, Math.max(1, Math.round(+limit || SOME)))).sort((x, y) => x[0] - y[0]);
    return { ...head, ms2: true, precursor_mz: round(m.prec, 4), isolated_this_row: m.own !== false, peaks_total: top.length, peaks: cut.map(([mz, y]) => ({ mz: round(mz, 4), rel: round(100 * y / big, 1) })) };
  };

  /** candidates/1 for the model: the best candidate of each query, the highest score first; a value the file does not have stays null Null for another format of the same port (screen/1) @param {string} text @param {number} n */
  const candidatesOf = (text, n) => {
    const doc = JSON.parse(text); if (doc.format !== "candidates/1") return null;
    const best = new Map(), hits = doc.hits || [], v = (/** @type {any} */ x) => x ?? null;
    for (const h of hits) { const o = best.get(h.query); if (!o || h.score > o.h.score) best.set(h.query, { h, n: o ? o.n + 1 : 1 }); else o.n++; }
    const top = [...best.values()].sort((a, b) => b.h.score - a.h.score).slice(0, n);
    return { rows: hits.length, queries: best.size, top: top.map(({ h, n: of }) => ({ query: h.query, name: v(h.name), formula: v(h.formula), score: v(round(h.score, 3)), shared_peaks: v(h.shared), mass_error_ppm: v(round(h.mass_ppm, 2)), candidates: of })) };
  };

  /** a CSV of the run: rows, the range of each column and its first rows, within BYTES @param {(text: string) => Promise<any>} csv @param {string} text @param {number} n */
  const csvOf = async (csv, text, n) => {
    const f = await csv(text.replace(/^\uFEFF/, "").replace(/^(#.*\r?\n)+/, "")), out = { rows: f.rows, columns: f.columns, top: f.top.slice(0, n) };
    const long = () => JSON.stringify(out).length > BYTES;
    while (out.top.length && long()) out.top.length = Math.floor(out.top.length / 2);
    if (long()) out.columns = Object.keys(out.columns).slice(0, 200);
    return out.top.length < Math.min(n, f.top.length) || Array.isArray(out.columns) ? { ...out, truncated: true } : out;
  };

  /** the answer of `table_row` from a `row/2` and, for a product, its line of `tptab/1`: numbers only, the cells in the order of the files that `table_rows` names, never a file name or a spectrum
   *  @param {any} head @param {any} r @param {any} p */
  const rowAnswer = (head, r, p) => ({
    ...head, mz: round(r.mz, 4), rt: round(r.rt, 3), charge: r.charge, quality: r.quality, ms2_purity: r.ms2 ? r.ms2.purity : null, identity: r.ident ? { neutral_mass: round(r.ident.neutral, 4), adduct: r.ident.adduct, sources: r.ident.sources } : null,
    cells: (r.cells || []).map((/** @type {any} */ c) => ({ type: c.type, time: c.time, area: sig4(c.area), height: sig4(c.height), apex_rt: round(c.apex_rt, 3), state: c.state })),
    ...(p ? { product: { status: p.status, kinship: p.kinship, via: p.via, notes: p.notes, change: p.change, in_t0: p.in_t0, in_blank: p.in_blank, t0_ratio: sig4(p.t0_ratio), blank_ratio: sig4(p.blank_ratio), tmax: p.tmax } } : {}),
  });
  /** the answer of `table_xic` from a `row_traces/2`: per file the apex RT, the height and the area (trapezes) of its trace, no points @param {any} head @param {any} tr */
  const xicAnswer = (head, tr) => ({
    ...head, files: ((tr && tr.xic) || []).map((/** @type {any} */ x) => {
      let top = 0, apex = null, area = 0;
      x.y.forEach((/** @type {number} */ y, /** @type {number} */ i) => { if (y > top) { top = y; apex = x.rt[i]; } if (i) area += (y + x.y[i - 1]) / 2 * (x.rt[i] - x.rt[i - 1]) * 60; });
      return { points: x.y.length, apex_rt: apex === null ? null : round(apex, 3), height: sig4(top), area: sig4(area) };
    }),
  });

  /** the tools that read one row of the last table; `m` gives the helpers of `make` (`lastTable`, `hasRow`, `session`, `none`)
   *  @param {any} ctx @param {any} m */
  const rowTools = (ctx, m) => {
    /** the last table, the row `a.id` of it and its page session (after the consent of the rows when `gate`), or the error to give back @param {any} a @param {(last: any, t: any) => Promise<any>} f @param {boolean} [gate] */
    const onRow = async (a, f, gate = true) => {
      const last = await m.lastTable(); if (!last) return m.none();
      if (gate && !(await ctx.rows())) return bad("err.llm.rows.consent");
      if (!(await m.hasRow(last.item, a.id))) return bad("err.llm.show.row", { row: a.id, table: last.id });
      return f(last, (await m.session(last.item)).t);
    };
    const traces = (/** @type {any} */ a, /** @type {any} */ last, /** @type {any} */ t, /** @type {(tr: any) => any} */ f) => t.traces(a.id, 0).then((/** @type {any} */ tr) => good(f(tr)), () => bad("err.llm.tool.failed"));
    return {
      /** the MS2 of one row, only after the consent «peaks» (see `ms2Answer`) */
      table_ms2: async (/** @type {any} */ a) => {
        const last = await m.lastTable(); if (!last) return m.none();
        if (!(await ctx.peaks())) return bad("err.llm.peaks.consent");
        return onRow(a, (l, t) => traces(a, l, t, tr => ms2Answer({ instance: l.id, id: a.id }, tr, a.limit)), false);
      },
      /** one row, reduced: `row/2` and the line of the product table (see `rowAnswer`) */
      table_row: (/** @type {any} */ a) => onRow(a, async (last, t) => {
        const tp = await Promise.resolve(t.tpTable && t.tpTable()).catch(() => null);
        return good(rowAnswer({ instance: last.id, id: a.id }, await t.row(a.id), tp && (tp.rows || []).find((/** @type {any} */ x) => x.id === a.id)));
      }),
      /** the XIC of one row in each file, reduced to apex, height and area (see `xicAnswer`) */
      table_xic: (/** @type {any} */ a) => onRow(a, (last, t) => traces(a, last, t, tr => xicAnswer({ instance: last.id, id: a.id }, tr))),
    };
  };

  /** the tools of the results bound to one page; `ctx`: {S, runs, csv(text)} (`csv`: the `features` of `context/1` for a CSV text) @param {any} ctx */
  const make = ctx => {
    const S = ctx.S;
    /** the files of every table read here, open or not @type {Set<string>} */ const read = new Set();
    /** the feature table of the last run: the one of the last step of the plan that made one, or the one this browser kept @returns {Promise<{id: string, item: any} | null>} */
    const lastTable = async () => {
      const res = S.results || {};
      for (const i of [...S.plan.steps].reverse()) { const item = (res[i.id] || []).findLast(isTable); if (item) return { id: i.id, item }; }
      const step = F.webTableStep && F.webTableStep(S), item = step && F.webTableItem ? await F.webTableItem() : null;
      return item ? { id: step.id, item } : null;
    };
    /** the table session of an item, read once @type {WeakMap<any, Promise<any>>} */ const open = new WeakMap();
    const session = (/** @type {any} */ item) => {
      let s = open.get(item);
      if (!s) {
        s = (async () => {
          if (!(G.PIPEV && G.PIPEQC && G.ATTRIBUTIO_CORE && F.featMeta)) throw { key: "err.llm.tool.unavailable", params: { tool: "table" } };
          if (!item.file) item.file = await item.load();
          const bytes = new Uint8Array(await item.file.arrayBuffer()), { inputs, names, pol } = F.featMeta(G.PIPEV.readFeat(bytes).meta), { cs } = F.samplesFor(S, names);
          for (const n of names) read.add(n);
          const t = await G.PIPEQC.open({ base: G.QTOOLS.ctx.base, bytes, names, inputs, samples: cs, pol, pool: enginePool, paths: () => F.indexPaths(names) });   // the pool is asked for only by `table_ms2`
          const files = JSON.parse(t.samples).samples.map((/** @type {any} */ f, /** @type {number} */ i) => ({ name: names[i], kind: f.kind }));
          return { t, names, files };
        })();
        open.set(item, s); s.catch(() => open.delete(item));
      }
      return s;
    };
    const none = () => bad("err.llm.result.none");
    /** whether the table has this row; after it `item.file` is there @param {any} item @param {number} id */
    const hasRow = async (item, id) => { const { t } = await session(item); return (await t.rows("")).slice(1).some((/** @type {any[]} */ r) => r[0] === id); };

    /** the rows of one table for the model @param {string} id @param {any} item @param {any} a */
    const rowsOf = async (id, item, a) => {
      const { t, names, files } = await session(item), all = reduced(await t.rows(""), files), rows = chosen(all, a);
      if (!rows) return bad("err.llm.tool.args", { field: "where.column", columns: Object.keys(all[0]).filter(k => k !== "areas") });
      const cut = rows.slice(0, limitOf(a.limit)), wide = cut.length * files.length > CELLS;
      if (wide) for (const r of cut) delete r.areas;
      return good({ instance: id, rows: all.length, matching: rows.length, ...(wide ? { left_out: "areas per file" } : { files }), top: cut });
    };
    /** the checks of the table of the last run (`tabcheck/1`), all or those of `checks`; null without a table @param {string[]} [checks] */
    const checks = async checks => {
      const last = await lastTable(); if (!last) return null;
      const { t } = await session(last.item), c = await t.check(""), want = checks && checks.length ? new Set(checks) : null;
      return { instance: last.id, ...c, checks: want ? c.checks.filter((/** @type {any} */ x) => want.has(x.id)) : c.checks };
    };

    return {
      /** the names of the files of the tables read, for `host.names` */
      names: () => [...read],
      /** the table of a step of the plan when the run left one, else the last table (`lastTable`) @param {string} [id] */
      tableOf: async id => { const item = id && ((S.results || {})[id] || []).findLast(isTable); return item ? { id, item } : lastTable(); },
      /** whether the table has this row; after it `item.file` is there @param {any} item @param {number} id */
      hasRow,
      /** the input of the reader «Table check» (`interprete`), keyed by source; null without a table */
      source: async () => { const c = await checks().catch(() => null); return c ? { "tabcheck/1": c, resolution: c.table.high_resolution ? "high" : "unit" } : null; },
      /** @type {Record<string, (a: any) => Promise<any>>} */ tools: {
        table_check: async a => { const c = await checks(a.checks); return c ? good(c) : none(); },
        table_rows: async a => { const last = await lastTable(); return !last ? none() : await ctx.rows() ? rowsOf(last.id, last.item, a) : bad("err.llm.rows.consent"); },
        ...rowTools(ctx, { lastTable, hasRow, session, none }), ...F.llmQuality(ctx, { lastTable, hasRow, session, none }), ...F.llmEvidence(ctx, { lastTable, hasRow, session, none }),
        flow_read_result: async a => {
          const inst = F.instanceOf(S.plan, a.instance), step = inst && S.reg.byId.get(String(inst.step).split("@")[0]);
          if (!inst || !step) return bad("err.llm.tool.args", { field: "instance" });
          const ports = F.ports(step.out), port = ports.find((/** @type {any} */ p) => p.name === a.port);
          if (!port) return bad("err.llm.tool.args", { field: "port", ports: ports.map((/** @type {any} */ p) => p.name) });
          const made = ((S.results || {})[inst.id] || []).filter((/** @type {any} */ r) => r.type === port.type), status = ctx.runs.states[inst.id] || (made.length ? "done" : "");
          if (!status) return bad("err.llm.result.none", { instance: inst.id });
          const head = { instance: inst.id, port: port.name, type: port.type, status }, n = limitOf(a.rows), table = made.findLast(isTable), csv = made.findLast((/** @type {any} */ r) => /\.csv$/i.test(r.label || "") && r.text);
          const cand = port.type === "candidates" && made.findLast((/** @type {any} */ r) => /\.json$/i.test(r.label || "") && r.text);
          if ((table || csv || cand) && !(await ctx.rows())) return bad("err.llm.rows.consent");
          if (table) { const r = await rowsOf(inst.id, table, { limit: n }); return r.ok ? good({ ...head, ...r.content }) : r; }
          if (csv) return good({ ...head, ...(await csvOf(ctx.csv, await csv.text(), n)) });
          const hits = cand && candidatesOf(await cand.text(), n); if (hits) return good({ ...head, ...hits });
          return good({ ...head, rows: null, note: made.length ? "This output is not a table: only its state is given." : "The page holds no file of this output." });
        },
      },
    };
  };
  F.llmResults = { make, reduced, chosen };
})();
