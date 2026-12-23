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
  llmFacts: { aliases: async () => [["blank run.mzML", "f1"], ["day 5.mzML", "f2"]] },
};
for (const f of ["flow-llm-tools.js", "flow-llm-results.js", "flow-llm-show.js"]) { const p = path.join(root, "flow", "lazy", f); if (fs.existsSync(p)) require(p); }
const F = G.FLOW, ctx = /** @type {any} */ ({
  S, runs: { running: false, states: {} }, select() {}, propose: async () => true, edited() {}, context: async () => "{}", llmRef: async () => ({}), chart: async () => ({ ok: true, chart: { error: "no_view" } }), chartViews: async () => [], showChart() {},
  facts: async () => ({ inspection: '{"files":[]}', proposal: '{"proposals":[]}' }), askUser: async (/** @type {any} */ q) => ({ answers: { [q[0].id]: q[0].options[0] } }),
});
let hidden = false;
const csv = async (/** @type {string} */ text) => { const l = text.trim().split("\n"); return { rows: l.length - 1, columns: { a: { filled: l.length - 1 } }, top: l.slice(1).map(x => ({ a: x })) }; };
if (F.llmResults) ctx.results = F.llmResults.make({ S, runs: ctx.runs, hidden: () => hidden, csv });

/** a table of three rows in two files; `null` = no peak */
const SHEET = [["id", "mz", "rt", "charge", "blank run area", "blank run state", "day 5 area", "day 5 state"],
  [1, 210.123456, 4.56789, 1, null, "ABSENT", 81234.5, "DETECTED"], [2, 305.2, 7.1, 1, 500, "DETECTED", 900, "FILLED"], [3, 410.3, 9.9, null, 70000, "DETECTED", null, "ABSENT"]];
const CHECK = { schema: "tabcheck/1", table: { high_resolution: false }, checks: [{ id: "blank", files: ["blank run"], rows: [3] }, { id: "size", files: [], rows: [] }] };
const withTable = () => {
  let opened = 0;
  Object.assign(G, { ATTRIBUTIO_CORE: {}, QTOOLS: { ctx: { base: "" } }, PIPEV: { readFeat: () => ({ meta: { inputs: [], names: ["blank run", "day 5"], pol: 1 } }) },
    PIPEQC: { open: async () => { opened++; return { samples: JSON.stringify({ samples: [{ kind: "blank" }, { kind: "sample" }] }), rows: async () => SHEET, check: async () => CHECK }; } } });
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
    hidden = true;
    out.hidden = [await call("table_rows", { limit: 1 }), await call("table_check", {}), await call("flow_read_result", { instance: "vars", port: "stats", rows: 1 })];
  }
  console.log(JSON.stringify({ errors, names: T.names || [], out }));
})();
