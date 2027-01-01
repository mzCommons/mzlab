"""Reload Last results from a synthetic batch folder without the live session."""

import subprocess
from pathlib import Path


def test_last_results_restore_scheme_and_link_sidecars():
    subprocess.run(
        ["node", "-e", r"""
const assert = require("node:assert/strict");
const vm = require("node:vm");
const source = require("node:fs").readFileSync("flow/lazy/flow-button-package.js", "utf8");
const fresh = {
  "table.csv": "sample,area",
  "tpd.svg": "<svg/>",
  "levels.mzTab": "MTD",
  "report.html": "<p/>",
  "tp-hypotheses.json": "[]",
  "other.tp-hypotheses.json": "[{}]"
};
const disk = new Map(Object.entries(fresh).map(([name, body]) => ["study/run/" + name, body]));
disk.set("batch.json", JSON.stringify({groups: [{group: "study"}]}));
disk.set("study/run/plan.json", JSON.stringify({
  steps: ["tpl", "other", "empty"].map(id => ({id, step: "tp.link@1"}))
}));
disk.set("study/run/prov.json", JSON.stringify({entity: {
  table: {label: "table.csv"}, scheme: {label: "tpd.svg"}, levels: {label: "levels.mzTab"}, report: {label: "report.html"},
  book: {label: "formulas.classes.xlsx"},
  binary: {label: "data.mzfeat"}, duplicate: {label: "other.tp-hypotheses.json"}
}}));
disk.set("study/run/data.mzfeat", "binary");
// not UTF-8, as a workbook is not: reading it as text would change its bytes
const book = Uint8Array.from([80, 75, 3, 4, 255, 0, 254]);
disk.set("study/run/formulas.classes.xlsx", book);
async function reload() {
  const guided = {};
  vm.runInNewContext(source, {window: {QTOOLS: {guided}}, TextEncoder, TextDecoder});
  const saved = await guided.package.last({
    liveJobs: {guard: run => run()},
    batch: {read: async path => disk.has(path) ? typeof disk.get(path) === "string" ? new TextEncoder().encode(disk.get(path)) : disk.get(path) : null}
  });
  const files = Array.from(saved.result.groups[0].files);
  assert.deepEqual(files.map(f => f.name).sort(), [...Object.keys(fresh), "formulas.classes.xlsx"].sort());
  for (const file of files) {
    if (file.name in fresh) assert.equal(file.text, fresh[file.name]);
    else assert.deepEqual(Array.from(file.text), Array.from(book));
  }
}
reload().catch(error => { console.error(error); process.exitCode = 1; });
"""],
        cwd=Path(__file__).resolve().parents[1],
        check=True,
    )


def test_open_package_keeps_the_bytes_of_the_workbook():
    subprocess.run(
        ["node", "-e", r"""
const assert = require("node:assert/strict");
const vm = require("node:vm");
const source = require("node:fs").readFileSync("flow/lazy/flow-button-package.js", "utf8");
const book = Uint8Array.from([80, 75, 3, 4, 255, 0, 254]);
const enc = new TextEncoder();
const info = {shown: "attrib/one.json", inputs: [], problem: null, files: [{role: "output", path: "outputs/formulas.classes.xlsx"}, {role: "output", path: "outputs/table.csv"}]};
const guided = {};
const FLOW = {};
vm.runInNewContext(source, {window: {QTOOLS: {guided}, MZLAB_DESKTOP: true}, FLOW, TextEncoder, TextDecoder});
FLOW.desktopRaw = async route => route.startsWith("flow/package?op=info") ? enc.encode(JSON.stringify(info)) : guided.package.pack([
  ["attrib/one.json", enc.encode('{"files":[]}')], ["plan.json", enc.encode('{"steps":[]}')],
  ["outputs/formulas.classes.xlsx", book], ["outputs/table.csv", enc.encode("sample,area")]
]);
(async () => {
  const F = {batch: {fromData: async () => ({files: []})}};
  const opened = await guided.package.open(F, {name: "one.flowpkg", arrayBuffer: async () => new ArrayBuffer(0)});
  const [workbook, table] = Array.from(opened.result.groups[0].files);
  assert.deepEqual(Array.from(workbook.text), Array.from(book));
  assert.equal(table.text, "sample,area");
})().catch(error => { console.error(error); process.exitCode = 1; });
"""],
        cwd=Path(__file__).resolve().parents[1],
        check=True,
    )
