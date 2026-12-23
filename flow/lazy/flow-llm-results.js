// @ts-check
// Flow (administrator mode): what the assistant may read of the last run (`table_check`, `table_rows`, `flow_read_result` of the catalog `tools/1`) and the source of the «Table check» reader.
// The numbers are the engine's: the table session of the Feature table view (PIPEQC: `tabcheck/1`, the rows of the sheet) and `context/1` for a CSV. This file picks the table, cuts to at most
// 50 rows and, when the names are hidden, puts the aliases of the inspection in place of the file names. Read only. Loaded with flow-llm-tools.js. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (globalThis);
  const bad = (/** @type {string} */ key, /** @type {any} */ params) => ({ ok: false, content: { error_key: key, params: params || {} } });
  const good = (/** @type {any} */ content) => ({ ok: true, content });
  /** the most rows of one answer, the rows without `limit`, and the numbers per file one answer may carry */
  const MAX = 50, FEW = 20, CELLS = 600;
  /** the longest answer about a CSV, in bytes (the 4000 tokens of `context/1`) */
  const BYTES = 12000;
  const isTable = (/** @type {any} */ r) => /\.mzfeat$/i.test(r.label || "") && !!(r.file || r.load);
  const limitOf = (/** @type {any} */ n) => Math.min(MAX, Math.max(1, Math.round(+n || FEW)));
  const round = (/** @type {any} */ v, /** @type {number} */ d) => (typeof v === "number" ? +v.toFixed(d) : v);
  const sig4 = (/** @type {any} */ v) => (typeof v === "number" ? +v.toPrecision(4) : v);

  /** every string of `v` (keys too) with the file names in place of which an alias goes; a name is replaced only as a whole word @param {any} v @param {[RegExp, string][]} names @returns {any} */
  const aliased = (v, names) => {
    if (typeof v === "string") return names.reduce((t, [re, a]) => t.replace(re, (_, before) => before + a), v);
    if (Array.isArray(v)) return v.map(x => aliased(x, names));
    if (v && typeof v === "object") return Object.fromEntries(Object.entries(v).map(([k, x]) => [aliased(k, names), aliased(x, names)]));
    return v;
  };
  const stem = (/** @type {string} */ n) => String(n || "").replace(/^.*[\\/]/, "").replace(/\.(mzidx|mzml|raw|wiff|d)$/i, "");
  /** [pattern, alias] of the open files (the aliases of the inspection) and of the other files of the table (`t1`, …), the longest name first @param {[string, string][]} open @param {string[]} table */
  const aliasesOf = (open, table) => {
    const by = new Map(open.map(([n, a]) => [stem(n), a]));
    table.forEach((n, i) => { if (!by.has(stem(n))) by.set(stem(n), "t" + (i + 1)); });
    return [...by].filter(([n]) => n).sort((a, b) => b[0].length - a[0].length)
      .map(([n, a]) => /** @type {[RegExp, string]} */ ([new RegExp("(^|[^\\p{L}\\p{N}])" + n.replace(/[.*+?^${}()|[\]\\]/g, "\\$&") + "(?![\\p{L}\\p{N}])", "gu"), a]));
  };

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

  /** the tools of the results bound to one page; `ctx`: {S, runs, hidden(), csv(text)} (`hidden`: the names are hidden; `csv`: the `features` of `context/1` for a CSV text) @param {any} ctx */
  const make = ctx => {
    const S = ctx.S;
    const named = async (/** @type {string[]} */ table) => (ctx.hidden() ? aliasesOf(F.llmFacts ? await F.llmFacts.aliases().catch(() => []) : [], table) : []);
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
          const t = await G.PIPEQC.open({ base: G.QTOOLS.ctx.base, bytes, names, inputs, samples: cs, pol, pool: G.ATTRIBUTIO_CORE.pool });
          const files = JSON.parse(t.samples).samples.map((/** @type {any} */ f, /** @type {number} */ i) => ({ name: names[i], kind: f.kind }));
          return { t, names, files };
        })();
        open.set(item, s); s.catch(() => open.delete(item));
      }
      return s;
    };
    const none = () => bad("err.llm.result.none");

    /** the rows of one table for the model @param {string} id @param {any} item @param {any} a */
    const rowsOf = async (id, item, a) => {
      const { t, names, files } = await session(item), all = reduced(await t.rows(""), files), rows = chosen(all, a);
      if (!rows) return bad("err.llm.tool.args", { field: "where.column", columns: Object.keys(all[0]).filter(k => k !== "areas") });
      const cut = rows.slice(0, limitOf(a.limit)), wide = cut.length * files.length > CELLS;
      if (wide) for (const r of cut) delete r.areas;
      return good(aliased({ instance: id, rows: all.length, matching: rows.length, ...(wide ? { left_out: "areas per file" } : { files }), top: cut }, await named(names)));
    };
    /** the checks of the table of the last run (`tabcheck/1`), all or those of `checks`; null without a table @param {string[]} [checks] */
    const checks = async checks => {
      const last = await lastTable(); if (!last) return null;
      const { t, names } = await session(last.item), c = await t.check(""), want = checks && checks.length ? new Set(checks) : null;
      return aliased({ instance: last.id, ...c, checks: want ? c.checks.filter((/** @type {any} */ x) => want.has(x.id)) : c.checks }, await named(names));
    };
    /** a CSV of the run: rows, the range of each column and its first rows, within BYTES @param {string} text @param {number} n */
    const csvOf = async (text, n) => {
      const f = await ctx.csv(text.replace(/^\uFEFF/, "").replace(/^(#.*\r?\n)+/, "")), out = { rows: f.rows, columns: f.columns, top: f.top.slice(0, n) };
      const long = () => JSON.stringify(out).length > BYTES;
      while (out.top.length && long()) out.top.length = Math.floor(out.top.length / 2);
      if (long()) out.columns = Object.keys(out.columns).slice(0, 200);
      return out.top.length < Math.min(n, f.top.length) || Array.isArray(out.columns) ? { ...out, truncated: true } : out;
    };

    return {
      /** the table of a step of the plan when the run left one, else the last table (`lastTable`) @param {string} [id] */
      tableOf: async id => { const item = id && ((S.results || {})[id] || []).findLast(isTable); return item ? { id, item } : lastTable(); },
      /** whether the table has this row; after it `item.file` is there @param {any} item @param {number} id */
      hasRow: async (item, id) => { const { t } = await session(item); return (await t.rows("")).slice(1).some((/** @type {any[]} */ r) => r[0] === id); },
      /** the input of the reader «Table check» (`interprete`), keyed by source; null without a table */
      source: async () => { const c = await checks().catch(() => null); return c ? { "tabcheck/1": c, resolution: c.table.high_resolution ? "high" : "unit" } : null; },
      /** @type {Record<string, (a: any) => Promise<any>>} */ tools: {
        table_check: async a => { const c = await checks(a.checks); return c ? good(c) : none(); },
        table_rows: async a => { const last = await lastTable(); return last ? rowsOf(last.id, last.item, a) : none(); },
        flow_read_result: async a => {
          const inst = F.instanceOf(S.plan, a.instance), step = inst && S.reg.byId.get(String(inst.step).split("@")[0]);
          if (!inst || !step) return bad("err.llm.tool.args", { field: "instance" });
          const ports = F.ports(step.out), port = ports.find((/** @type {any} */ p) => p.name === a.port);
          if (!port) return bad("err.llm.tool.args", { field: "port", ports: ports.map((/** @type {any} */ p) => p.name) });
          const made = ((S.results || {})[inst.id] || []).filter((/** @type {any} */ r) => r.type === port.type), status = ctx.runs.states[inst.id] || (made.length ? "done" : "");
          if (!status) return bad("err.llm.result.none", { instance: inst.id });
          const head = { instance: inst.id, port: port.name, type: port.type, status }, n = limitOf(a.rows), table = made.findLast(isTable), csv = made.findLast((/** @type {any} */ r) => /\.csv$/i.test(r.label || "") && r.text);
          if (table) { const r = await rowsOf(inst.id, table, { limit: n }); return r.ok ? good({ ...head, ...r.content }) : r; }
          if (csv) return good({ ...head, ...aliased(await csvOf(await csv.text(), n), await named([])) });
          return good({ ...head, rows: null, note: made.length ? "This output is not a table: only its state is given." : "The page holds no file of this output." });
        },
      },
    };
  };
  F.llmResults = { make, aliasesOf, aliased, reduced, chosen };
})();
