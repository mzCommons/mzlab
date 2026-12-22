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
    start = worker.index("function serve(")
    serve = worker[start:worker.index("\n}", start) + 2]
    script = f"""
import assert from 'node:assert/strict';
import {{ earlyTicInputs }} from {(WEB / 'idx-aiuti.js').as_uri()!r};
import {{ createLr }} from {(WEB / 'lr.js').as_uri()!r};
import {{ createTicNativo }} from {(WEB / 'tic-nativo.js').as_uri()!r};
{scan_table}
{serve}
""" + DRIVER
    subprocess.run(["node", "--input-type=module", "-e", script], check=True)


DRIVER = """
let progress, prepares = 0, calls = 0, freed = 0;
const postMessage = (m, transfer) => { progress = structuredClone(m, { transfer }); };
const floats = values => new Uint8Array(Float64Array.from(values).buffer);
const rows = new Uint8Array([5, 6]), read = () => rows;
const inputs = [Uint8Array.of(1, 2, 1, 1), null, floats([1, 2, 3, 4]), floats([2, 99, 8, 8]), rows];
const prepare_upload = () => { prepares++; return inputs; };
let openTable = (size, table) => {
  calls++;
  assert.equal(size, 100); assert.equal(table, rows);
  return {
    scan(source, k) { assert.equal(source, read); assert.equal(k, 2); return Uint8Array.of(42); }, // first tied MS1 maximum, not the filtered offset or the MS2 maximum
    child(source, parent, k) { assert.equal(source, read); assert.deepEqual([parent, k], [2, -1]); return Uint8Array.of(43); },
    free() { freed++; },
  };
};
const run = () => scanTable({ prep: { prints: [] } }, { size: 100 }, { read });
assert.equal(run().ins[4], rows);
assert.deepEqual([prepares, calls, freed], [1, 1, 1]);
assert.deepEqual(progress.early_tic.rt, [1, 3, 4]);
assert.equal(progress.early_tic.apex.rt, 3); assert.equal(progress.early_tic.apex.k, 2);
assert.deepEqual(new Uint8Array(progress.rows), rows); // a copy for the scans asked later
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
    assert.deepEqual(new Uint8Array(await lr.earlyScan(m.name, { parent: 2 })), Uint8Array.of(43)); // the first MS2 came with the scan
    assert.equal(native, 0);
    for (const q of [{ rt: 4 }, { k: 2 }, { parent: 2, k: 3 }, { parent: 0 }]) await lr.earlyScan(m.name, q);
    assert.equal(native, 4); native = 0; // the others are read by the worker beside the builder
    assert.equal(await lr.earlyScan('other.mzML', { rt: 3 }), null);
  }
  if (m.op === 'natscan') native++;
  return { info: '{}' };
} } });
await lr.handle('POST', '/api/upload?name=a.mzML', { body: new Blob(['x']) });
assert.equal(native, 1);
assert.equal(await lr.earlyScan('a.mzML', { rt: 3 }), null);
assert.equal(native, 2);

// the scan without an MS2, then the TIC alone: an older engine, a scan it cannot say, a table that traps
const none = new Uint8Array(0), table = (scan, child) => () => ({ scan, child, free() { freed++; } });
openTable = table(() => Uint8Array.of(42), () => none); run();
assert.equal(progress.early_tic.apex.child, null);
for (const open of [() => undefined, table(() => none), table(() => { throw Error('unreadable'); })]) {
  openTable = open; run();
  assert.deepEqual(progress.early_tic.y, [2, 8, 8]); assert.ok(!progress.early_tic.apex); assert.equal(progress.rows, undefined);
}
openTable = () => { calls++; };
inputs[3] = floats([0, 9, 0, 0]); run();
inputs[0].fill(2); run();
assert.equal(calls, 1);

// the table kept by the engine's worker: one worker beside the pool, started at the first question, ended when the file is open
const jobs = [], ended = [];
const early = createTicNativo(() => ({ build: job => new Promise(ok => { jobs.push(job); job.end = ok; serve(job.msg.port, (k, rt) => rt > 9 ? null : Uint8Array.of(k + 2, rt).buffer, (p, k) => Uint8Array.of(p, k + 2)); }),
  cancel: n => { ended.push(n); jobs.at(-1)?.end({ ok: false, reason: 'cancelled' }); } }), () => {});
early.table('a.mzML', new Blob(['x']), Uint8Array.of(5, 6).buffer);
assert.equal(jobs.length, 0);
const ask = async q => { const b = await early.scan('a.mzML', q); return b && [...new Uint8Array(b)]; };
assert.deepEqual(await Promise.all([ask({ rt: 4 }), ask({ parent: 7 }), ask({ parent: 7, k: 8 }), ask({ rt: 10 }), ask({ parent: 7, k: 7 })]), [[1, 4], [7, 1], [7, 10], null, null]);
assert.equal(jobs.length, 1); assert.ok(jobs[0].side); assert.equal(jobs[0].msg.op, 'table');
early.drop('a.mzML');
assert.deepEqual(ended.length, 1); assert.equal(await ask({ rt: 4 }), null);
"""
