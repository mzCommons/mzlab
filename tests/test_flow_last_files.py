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
  "tp-hypotheses.json": "[]",
  "other.tp-hypotheses.json": "[{}]"
};
const disk = new Map(Object.entries(fresh).map(([name, body]) => ["study/run/" + name, body]));
disk.set("batch.json", JSON.stringify({groups: [{group: "study"}]}));
disk.set("study/run/plan.json", JSON.stringify({
  steps: ["tpl", "other", "empty"].map(id => ({id, step: "tp.link@1"}))
}));
disk.set("study/run/prov.json", JSON.stringify({entity: {
  table: {label: "table.csv"}, scheme: {label: "tpd.svg"},
  binary: {label: "data.mzfeat"}, duplicate: {label: "other.tp-hypotheses.json"}
}}));
disk.set("study/run/data.mzfeat", "binary");
async function reload() {
  const guided = {};
  vm.runInNewContext(source, {window: {QTOOLS: {guided}}, TextEncoder, TextDecoder});
  const saved = await guided.package.last({
    liveJobs: {guard: run => run()},
    batch: {read: async path => disk.has(path) ? new TextEncoder().encode(disk.get(path)) : null}
  });
  const files = saved.result.groups[0].files;
  assert.deepEqual(Array.from(files, f => f.name).sort(), Object.keys(fresh).sort());
  for (const file of files) assert.equal(file.text, fresh[file.name]);
}
reload().catch(error => { console.error(error); process.exitCode = 1; });
"""],
        cwd=Path(__file__).resolve().parents[1],
        check=True,
    )
