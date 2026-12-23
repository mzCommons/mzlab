"""The row whose traces the page asks for reaches the engine (TP_Mine/files/feat-worker.js, run by node with a Worker that runs the real op): the number of a message to the worker is also
called `id`, and a row sent under that name was replaced by it, so the page drew the XIC and the spectra of another row."""
import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

JS = Path(__file__).resolve().parent.parent / "TP_Mine" / "files" / "feat-worker.js"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")

BODY = """
import { readFileSync } from "node:fs";
import { createFeatPool } from %(uri)r;
const source = /async (rowtraces\\(m\\) \\{.*?finally \\{ f\\.close\\(\\); \\} \\})/.exec(readFileSync(%(path)r, "utf8"))[1];
const asked = [];
const mods = { table: { table_row_traces: (read, size, samples, row, more, sizes, ppm) => { asked.push([row, samples, ppm]); return "{}"; } } };
const openAll = async () => ({ read() {}, sizes: [], close() {} }), u8 = b => b;
const op = new Function("mods", "openAll", "u8", "return { async " + source + " }")(mods, openAll, u8).rowtraces;
class Real {
  async postMessage(m) { this.onmessage({ data: { id: m.id, ok: true, ...(m.op === "rowtraces" ? await op(m) : {}) } }); }
  terminate() {}
}
const pool = createFeatPool({ workerUrl: "x", size: 1, idleMs: 0, wasm: { table: { jsUrl: "j", wasmUrl: "w" } }, WorkerClass: Real });
for (const id of [41, 7, 7]) await pool.rowTraces({ table: new Uint8Array(4), samples: "s", id, ppm: 5, paths: ["a.mzidx"] });
console.log(JSON.stringify(asked));
"""


def test_the_engine_gets_the_row_the_page_asked_for():
    r = subprocess.run(["node", "--input-type=module", "-e", BODY % {"uri": JS.as_uri(), "path": str(JS)}], capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    assert json.loads(r.stdout.strip().splitlines()[-1]) == [[41, "s", 5], [7, "s", 5], [7, "s", 5]]


def test_no_message_to_the_worker_carries_a_field_that_its_number_replaces():
    calls = re.findall(r"call\(slot, (\{ op: .*?\})[,)]", JS.read_text(encoding="utf-8"))
    assert len(calls) > 20
    assert [c for c in calls if re.search(r"[{,] id[,:} ]", c)] == []
