"""The plan saved by the «Feature table» of the map names the files the user has on disk (mappa-tabella-plan.js), so `mzlab-cli flow run` finds them; the plan of an mzML keeps its bytes."""
import subprocess
from pathlib import Path

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"
CODE = r"""
import assert from "node:assert/strict";
const stubs = { "after.mzML": { mzlab: "mzlab/nat1", id: 2, members: [{ name: "Series.wiff" }, { name: "Series.wiff.scan" }], pad: "x".repeat(70000) }, "plain.mzML": null };      // a stub over 64 KB is still a stub
const dir = { getDirectoryHandle: async () => dir, getFileHandle: async n => { if (!(n in stubs)) throw new Error("none"); const t = stubs[n] ? JSON.stringify(stubs[n]) : "<mzML/>"; return { getFile: async () => new Blob([t]) }; } };
Object.defineProperty(globalThis, "navigator", { value: { storage: { getDirectory: async () => dir } }, configurable: true });
globalThis.CONV = { meta: new Map([
  ["blank.mzML", { members: [{ name: "Series.wiff" }, { name: "Series.wiff.scan" }], c: 0, id: 1 }],
  ["one.mzML", { members: [{ name: "one.raw" }], c: 0, id: 1 }],
  ["run.mzML", { members: [{ name: "run.D/AcqData/MSScan.bin" }], c: 0, id: 1 }],
  ["np.mzML", { members: [{ name: "np.mzML" }], c: 0, id: 1 }]]) };
const { planText } = await import(process.argv[1]);
const F = { exportText: p => JSON.stringify(p) };
for (const [part, file] of [["one.mzML#MS1", "one.raw"], ["after.mzML#MS1", "Series.wiff@2"], ["plain.mzML#MS1", "plain.mzML"]]) {
  const text = await planText({ exportText: p => JSON.stringify(p) }, { inputs: [{ name: part, type: "mzml" }], steps: [{ id: "a", in: { source: "file:" + part } }] });
  const got = JSON.parse(text);
  assert.deepEqual([got.inputs[0].name, got.steps[0].in.source], [file, "file:" + file], "a part of a data-dependent file is the file on disk");
}
const names = ["blank.mzML", "after.mzML", "one.mzML", "run.mzML", "np.mzML", "plain.mzML", "gone.mzML"];
const plan = { inputs: [...names.map(name => ({ name, sha256: "", type: "mzml" })), { name: "marked.csv", sha256: "ab", type: "table" }],
  steps: [{ id: "cen", in: { source: names.map(n => "file:" + n) } }, { id: "one", in: { source: "file:after.mzML", list: "file:marked.csv" } }, { id: "det", in: { index: ["cen.mzml"] } }] };
const before = JSON.stringify(plan), out = JSON.parse(await planText(F, plan));
const want = ["Series.wiff@1", "Series.wiff@2", "one.raw", "run.D", "np.mzML", "plain.mzML", "gone.mzML"];
assert.deepEqual(out.inputs.map(i => i.name), [...want, "marked.csv"]);
assert.deepEqual(out.inputs.map(i => i.type), ["raw", "raw", "raw", "raw", "mzml", "mzml", "mzml", "table"]);
assert.deepEqual(out.steps[0].in.source, want.map(n => "file:" + n));
assert.deepEqual(out.steps[1].in, { source: "file:Series.wiff@2", list: "file:marked.csv" });
assert.deepEqual(out.steps[2].in, { index: ["cen.mzml"] });
assert.equal(JSON.stringify(plan), before, "the plan of the page keeps its names");
const mz = { inputs: [{ name: "plain.mzML", type: "mzml" }], steps: [{ id: "a", in: { source: "file:plain.mzML" } }] };
assert.equal(await planText(F, mz), F.exportText(mz));
"""


def test_the_saved_plan_names_the_files_on_disk():
    r = subprocess.run(["node", "--input-type=module", "-e", CODE, (WEB / "mappa-tabella-plan.js").as_uri()], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr[-1500:]
