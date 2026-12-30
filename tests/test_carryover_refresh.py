"""A delayed carry-over report must match the current sample order."""
from pathlib import Path
import subprocess


def test_reordered_samples_discard_the_pending_report():
    code = r"""
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
const document = new EventTarget();
let opened = 0;
document.getElementById = () => ({querySelector: () => ({addEventListener() {}}), showModal() { opened++; }});
Object.assign(globalThis, {
  window: globalThis, document, h: String.raw, raw: s => s, I18N: {t: k => k}, fileBase: s => s, COLS: {started: async () => null},
  E: {files: [{file:"A"}, {file:"B"}, {file:"W", role:"blank"}]},
  fetch: async () => ({ok:true, text:async () => '{"rows":[]}'})
});
for (const name of ["samples-doc", "carryover"]) new Function(readFileSync(name + ".js", "utf8"))();
const old = CARRYOVER.open(["table"]);
E.files.unshift(E.files.splice(1, 1)[0]);
document.dispatchEvent(new Event("filelist"));
await old;
assert.equal(opened, 0);
await CARRYOVER.open(["table"]);
assert.equal(opened, 1);
"""
    subprocess.run(["node", "--input-type=module", "-e", code], cwd=Path(__file__).resolve().parents[1] / "mzlab/web", check=True)
