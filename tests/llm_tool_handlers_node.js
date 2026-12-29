// The tools of the assistant on the Flow page (flow/lazy/flow-llm-tools.js, flow-llm-results.js) through Node, with a stub page and invented numbers.
// `node llm_tool_handlers_node.js ROOT NAMES` prints {errors: {tool: error_key of a call}, names, table}: tests/test_llm_tool_handlers.py compares them with the two catalogs.
"use strict";
const fs = require("fs"), path = require("path"), root = process.argv[2], names = JSON.parse(process.argv[3]);
const G = /** @type {any} */ (globalThis);
const table = { id: "gap", step: "features.gapfill@1" }, filter = { id: "vars", step: "stats.volcano@1" };
const S = {
  plan: { steps: [{ id: "ali", step: "features.align@1" }, table, filter] }, history: [], problems: [], refresh() {},
  reg: { steps: [], byId: new Map([["features.gapfill", { out: [{ name: "table", type: "table" }] }], ["stats.volcano", { out: [{ name: "stats", type: "stats" }, { name: "log", type: "log" }] }]]) },
  results: /** @type {any} */ ({}), samples: {},
};
G.FLOW = {
  ports: (/** @type {any} */ o) => o, instanceOf: (/** @type {any} */ p, /** @type {string} */ id) => p.steps.find((/** @type {any} */ i) => i.id === id), validate: () => [], exportText: () => "{}",
  runners: {}, webTableStep: () => null, featMeta: (/** @type {any} */ m) => m, samplesFor: () => ({ cs: null }), current: S,
};
for (const f of ["flow-llm-tools.js", "flow-llm-quality.js", "flow-llm-evidence.js", "flow-llm-libraries.js", "flow-llm-results.js", "flow-llm-show.js", "flow-llm-ui.js"]) { const p = path.join(root, "flow", "lazy", f); if (fs.existsSync(p)) require(p); }
const F = G.FLOW, ctx = /** @type {any} */ ({
  S, runs: { running: false, states: {} }, select() {}, propose: async () => true, edited() {}, context: async () => "{}", llmRef: async () => ({}), chart: async () => ({ ok: true, chart: { error: "no_view" } }), chartViews: async () => [], showChart() {},
  facts: async () => ({ inspection: '{"files":[]}', proposal: '{"proposals":[]}' }), askUser: async (/** @type {any} */ q) => ({ answers: { [q[0].id]: q[0].options[0] } }),
});
const csv = async (/** @type {string} */ text) => { const l = text.trim().split("\n"); return { rows: l.length - 1, columns: { a: { filled: l.length - 1 } }, top: l.slice(1).map(x => ({ a: x })) }; };
/** the consent «peaks»: `grant.on` says whether the user agrees; `grant.asked` counts the questions */
const grant = { on: false, asked: 0, rows: true }, put = { fn: (/** @type {any} */ _) => {} };
if (F.llmResults) ctx.results = F.llmResults.make({ S, runs: ctx.runs, csv, put: (/** @type {any} */ c) => put.fn(c), peaks: async () => { grant.asked++; return grant.on; }, rows: async () => grant.rows });

/** a table of three rows in two files; `null` = no peak */
const SHEET = [["id", "mz", "rt", "charge", "blank run area", "blank run state", "day 5 area", "day 5 state"],
  [1, 210.123456, 4.56789, 1, null, "ABSENT", 81234.5, "DETECTED"], [2, 305.2, 7.1, 1, 500, "DETECTED", 900, "FILLED"], [3, 410.3, 9.9, null, 70000, "DETECTED", null, "ABSENT"]];
const CHECK = { schema: "tabcheck/1", table: { high_resolution: false }, checks: [{ id: "blank", files: ["blank run"], rows: [3] }, { id: "size", files: [], rows: [] }] };
const joined = /** @type {any[]} */ ([]);
const withTable = () => {
  let opened = 0;
  Object.assign(G, { ATTRIBUTIO_CORE: {}, QTOOLS: { ctx: { base: "" } }, PIPEV: { readFeat: () => ({ meta: { inputs: [], names: ["blank run", "day 5"], pol: 1 } }) },
    PIPEQC: { open: async () => { opened++; return { samples: JSON.stringify({ samples: [{ kind: "blank" }, { kind: "sample" }] }), rows: async () => SHEET, check: async () => CHECK, row: async (/** @type {number} */ id) => ({ schema: "row/2", id, mz: 210.123456, rt: 4.56789, charge: 1, quality: { shape: 0.9, snr: 50, fwhm: 0.1, flags: [] }, iso_m1: null, ms2: { file: "day 5", purity: 0.9 }, ident: { neutral: 209.11, adduct: "[M+H]+", sources: ["detected"] }, cells: [{ file: "blank run", type: "blank", time: null, area: null, height: null, apex_rt: null, width: null, state: "ABSENT" }, { file: "day 5", type: "sample", time: 120, area: 81234.5, height: 9000.123, apex_rt: 4.5612, width: 0.1, state: "DETECTED" }] }),
      seriesQc: async (/** @type {any} */ asked) => ({ schema: "series-qc/1", files: [{ file: "day 5", flags: ["control"] }], blanks: { rows: [3] }, control: asked.control === undefined ? null : { id: asked.control, change_limit: asked.control_change } }),
      evidence: async (/** @type {any} */ asked) => { joined.push(asked); const rows = (/** @type {number[]} */ l) => l.map(id => ({ id, mz: 200 + id, rt: id })), keep = asked.keep || [];
        return asked.shortlist ? { schema: "row-evidence/1", sources: {}, shortlist: { considered: 3, limits: {}, kept: rows([1, ...keep]), left_out: keep.includes(2) ? [] : [{ reason: "same_ion", rows: [{ id: 2, mz: 202, rt: 2, kept_id: 1 }] }] } } : { schema: "row-evidence/1", sources: {}, rows: rows(asked.ids) }; },
      tpTable: async () => ({ rows: [{ id: 1, status: 0, kinship: 2, via: 1, notes: 0, change: "+O", in_t0: false, in_blank: false, t0_ratio: 0, blank_ratio: 0, tmax: 120 }] }),
      traces: async (/** @type {number} */ id) => ({ xic: [{ file: "blank run", rt: [4, 5, 6], y: [0, 0, 0] }, { file: "day 5", rt: [4, 4.5, 5], y: [0, 100, 0] }], ms2: id === 1 ? { file: "day 5", prec: 210.123456, own: true, mz: [60.1, 120.2, 150.55, 90.3], y: [10, 1000, 500, 250] } : null }) }; } } });
  const item = (/** @type {string} */ label) => ({ type: "table", label, load: async () => new Blob(["x"]) });
  S.results = { ali: [item("ali.mzfeat")], gap: [item("gap.mzfeat")], vars: [{ type: "stats", label: "vars.csv", text: async () => "# made by a test\na\n" + Array.from({ length: 80 }, (_, i) => "day 5 row " + i).join("\n") }, { type: "log", label: "vars.json", text: async () => "{}" }] };
  return () => opened;
};

(async () => {
  const T = F.llmTools(ctx), errors = /** @type {Record<string, string>} */ ({});
  for (const n of names) {
    const r = await T.call(n, n === "ask_user" ? { questions: [{ id: "goal", text: "Which goal?", options: ["screening", "quality"] }] } : {});
    const c = r.content || {};
    errors[n] = r.ok ? "" : c.error_key === "err.llm.tool.unavailable" && (c.params || {}).tool !== n ? "" : c.error_key;
  }
  /** @type {any} */ let out = {};
  if (ctx.results) {
    const opened = withTable(), call = async (/** @type {string} */ n, /** @type {any} */ a) => { const r = await T.call(n, a); return r.ok ? r.content : { bad: r.content }; };
    out = {
      all: await call("table_rows", {}), ids: await call("table_rows", { ids: ["3", "1", "99"] }), where: await call("table_rows", { where: { column: "mz", op: "gt", value: 300 }, limit: 1 }), wrong: await call("table_rows", { where: { column: "nope", op: "eq", value: 1 } }),
      checks: await call("table_check", {}), one: await call("table_check", { checks: ["size"] }), read: await call("flow_read_result", { instance: "gap", port: "table", rows: 2 }),
      csv: await call("flow_read_result", { instance: "vars", port: "stats", rows: 60 }), log: await call("flow_read_result", { instance: "vars", port: "log" }), port: await call("flow_read_result", { instance: "vars", port: "nope" }),
      source: await ctx.results.source(), opened: opened(),
    };
    out.ms2_refused = await call("table_ms2", { id: 1 }); out.asked_before = grant.asked; grant.on = true;
    out.ms2 = await call("table_ms2", { id: 1, limit: 3 }); out.row = await call("table_row", { id: 1 }); out.row_missing = await call("table_row", { id: 99 }); out.xic = await call("table_xic", { id: 1 }); out.ms2_none = await call("table_ms2", { id: 2 }); out.ms2_row = await call("table_ms2", { id: 99 });
    grant.rows = false; out.rows_refused = [await call("table_rows", {}), await call("table_row", { id: 1 }), await call("table_xic", { id: 1 }), await call("flow_read_result", { instance: "gap", port: "table" }), await call("flow_read_result", { instance: "vars", port: "stats" })]; out.log_allowed = await call("flow_read_result", { instance: "vars", port: "log" });
    out.quality_refused = await call("series_qc", { control: 1 }); grant.rows = true;
    out.quality = [await call("series_qc", {}), await call("series_qc", { control: 1, control_change: 0.3 }), await call("series_qc", { control: 99 })];
    // the record of the last run and a stub of the engine: it knows the number 5 only
    const shown = /** @type {any[]} */ ([]), asked = /** @type {any[]} */ ([]);
    put.fn = (/** @type {any} */ c) => shown.push(c);
    F.lastRunReport = async () => ({ text: async () => '{"schema":"run-report/2"}' });
    F.el = (/** @type {string} */ tag, /** @type {any} */ a, /** @type {any[]} */ ...kids) => ({ tag, text: a && a.text, kids }); F.btn = (/** @type {string} */ _, /** @type {string} */ name) => ({ tag: "button", text: name });
    F.runners.web = { kit: { getPool: async () => ({ ident: async (/** @type {string} */ mod, /** @type {string} */ fn, /** @type {any} */ m) => {
      asked.push([mod, fn, new TextDecoder().decode(m.run), JSON.parse(new TextDecoder().decode(m.samples)).samples.length]);
      if (fn === "flow_methods_facts") return "- ppm 5";
      const own = (m.written.match(/\d+/g) || []).filter((/** @type {string} */ n) => n !== "5");
      return JSON.stringify({ ok: !own.length, numbers: 1, unknown_total: own.length, unknown: own.map((/** @type {string} */ value) => ({ value, line: m.written })) });
    } }) } };
    out.methods = [await call("methods_text", {}), await call("methods_text", { text: "A tolerance of 5 ppm." }), await call("methods_text", { text: "A tolerance of 7 ppm." })];
    out.methods_shown = JSON.stringify(shown); out.methods_asked = asked;
    out.read_names = ctx.results.names();
    // a run of the browser: the empty sample list is written from Data, the library candidates are kept, a step that waited is said with its reason
    const hit = (/** @type {number} */ query, /** @type {string} */ name, /** @type {number} */ score, more = {}) => ({ query, name, score, ...more });
    const text = JSON.stringify({ format: "candidates/1", hits: [hit(1, "Quillfeather acid", 0.7, { formula: "C8H8O4", shared: 6, mass_ppm: 1.234 }), hit(2, "Mosswort lactone", 0.9), hit(1, "Thistledown amine", 0.4)] });
    S.plan.inputs = [{ name: "input1.samples", sha256: "", type: "samples" }, { name: "mine.samples", sha256: "ab", type: "samples" }, { name: "typed.samples", sha256: "", type: "samples" }];
    S.plan.steps.push({ id: "match", step: "table.match@1" }); S.reg.byId.set("table.match", { out: [{ name: "hits", type: "candidates" }] });
    S.samples = { "typed.samples": { samples: ["typed"] } };
    const filled = /** @type {string[]} */ ([]);
    Object.assign(F, { held: (/** @type {any} */ _, /** @type {string} */ n) => n === "mine.samples", samplesFromData: () => ({ samples: [{}] }), samplesSet: async (/** @type {any} */ _, /** @type {any} */ i, /** @type {any} */ d) => { filled.push(i.name + (d.samples[0] === "typed" ? " as typed" : " from Data")); },
      liveView: { jobsOf: () => [{ state: "blocked" }], look: () => ({ title: "Needs a run first" }) } });
    F.runners.web = { available: () => true, run: async (/** @type {any} */ _, /** @type {any} */ o) => { o.onEvent({ passo: "vars", stato: "skipped" }); return { steps: ["match"], files: [{ id: "match", name: "match.json", text }, { id: "match", name: "log.json", text: "{}" }] }; } };
    const hits = { instance: "match", port: "hits" };
    out.run = await call("flow_run", {}); out.filled = filled; out.kept = S.results.match.map((/** @type {any} */ r) => r.label); out.hits = await call("flow_read_result", hits);
    grant.rows = false; out.hits_refused = await call("flow_read_result", hits); grant.rows = true;
    // the rows of the last table joined with the library matches of the run
    grant.rows = false; out.evidence_refused = await call("row_evidence", { ids: [1] }); grant.rows = true; put.fn = () => {};
    F.ariaName = (/** @type {string} */ n) => n; F.el = () => ({ append() {}, addEventListener() {}, replaceChildren() {} });
    out.evidence = [await call("row_evidence", { ids: [1] }), await call("row_evidence", { ids: [99] }), await call("row_shortlist", {}), await call("row_shortlist", { keep: [2] })];
    out.evidence_asked = joined.map(a => ({ ...a, candidates: a.candidates.map((/** @type {any} */ c) => [c.name, c.doc.hits.length]) }));
    S.results.match = [{ type: "candidates", label: "screen.json", text: async () => '{"format":"screen/1","hits":[{}]}' }]; out.screen = await call("flow_read_result", hits);
  }
  console.log(JSON.stringify({ errors, names: T.names || [], out }));
})();
