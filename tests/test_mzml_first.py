"""Drive the mzML worker's prepared-table path and the page's early scan lookup with a synthetic decoder."""
import shutil
import subprocess
from pathlib import Path

import pytest

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"


@pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
def test_mzml_first():
    worker = (WEB / "idx-worker.js").read_text(encoding="utf-8")
    start = worker.index("function scanTable(")
    scan_table = worker[start:worker.index("\n}", start) + 2]
    script = f"""
import assert from 'node:assert/strict';
import {{ earlyTicInputs }} from {(WEB / 'idx-aiuti.js').as_uri()!r};
import {{ createLr }} from {(WEB / 'lr.js').as_uri()!r};
{scan_table}
""" + DRIVER
    subprocess.run(["node", "--input-type=module", "-e", script], check=True)


DRIVER = """
let progress, prepares = 0, calls = 0;
const postMessage = (m, transfer) => { progress = structuredClone(m, { transfer }); };
const floats = values => new Uint8Array(Float64Array.from(values).buffer);
const rows = new Uint8Array([5, 6]), read = () => rows;
const inputs = [Uint8Array.of(1, 2, 1, 1), null, floats([1, 2, 3, 4]), floats([2, 99, 8, 8]), rows];
const prepare_upload = () => { prepares++; return inputs; };
const wasm = { early_mzml_scan(size, source, table, k, write) {
  calls++;
  assert.equal(size, 100); assert.equal(source, read); assert.equal(table, rows);
  assert.equal(k, 2); // first tied MS1 maximum, not the filtered offset or the MS2 maximum
  const view = Uint8Array.of(42); write(0, view); view.fill(0); return true;
} };
const run = () => scanTable({ prep: { prints: [] } }, { size: 100 }, { read });
assert.equal(run().ins[4], rows);
assert.equal(prepares, 1); assert.equal(calls, 1);
assert.deepEqual(progress.early_tic.rt, [1, 3, 4]);
assert.equal(progress.early_tic.apex.rt, 3);
assert.equal(rows.byteLength, 2); // the index still owns its table

globalThis.window = globalThis;
globalThis.CustomEvent = class { constructor(type, { detail }) { this.detail = detail; } };
let answer;
globalThis.dispatchEvent = e => {
  if (e.detail.early_tic) {
    assert.ok(!e.detail.early_tic.apex);
    answer = lr.earlyScan(e.detail.name, { rt: 3 });
  }
};
let native = 0;
const lr = createLr({ rb: { async rpc(m, onp) {
  if (m.op === 'lr_index') {
    onp(progress);
    assert.deepEqual(new Uint8Array(await answer), Uint8Array.of(42));
    for (const q of [{ rt: 4 }, { k: 2, rt: 3 }, { parent: 2, rt: 3 }])
      assert.equal(await lr.earlyScan(m.name, q), null);
    assert.equal(native, 0);
    assert.equal(await lr.earlyScan('other.mzML', { rt: 3 }), null);
  }
  if (m.op === 'natscan') native++;
  return { info: '{}' };
} } });
await lr.handle('POST', '/api/upload?name=a.mzML', { body: new Blob(['x']) });
assert.equal(native, 1);
assert.equal(await lr.earlyScan('a.mzML', { rt: 3 }), null);
assert.equal(native, 2);

for (const decode of [undefined, () => false, () => { throw Error('unreadable'); }]) {
  wasm.early_mzml_scan = decode;
  run();
  assert.deepEqual(progress.early_tic.y, [2, 8, 8]); assert.ok(!progress.early_tic.apex);
}
wasm.early_mzml_scan = () => { calls++; };
inputs[4] = new Uint8Array((8 << 20) + 1); run();
inputs[4] = rows; inputs[3] = floats([0, 9, 0, 0]); run();
inputs[0].fill(2); run();
assert.equal(calls, 1);
"""
