"""What the workers of a Flow run measured on the files goes from one to the others (TP_Mine/files/feat-known.js, run by node with scripted .wasm modules and a fake Worker)."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

FILES = Path(__file__).resolve().parent.parent / "TP_Mine" / "files"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")

PRELUDE = f"""
import {{ knownHere, knownStore }} from {(FILES / 'feat-known.js').as_uri()!r};
import {{ createFeatPool }} from {(FILES / 'feat-worker.js').as_uri()!r};
// a .wasm that keeps what it is given and has measured `fresh`
const wasm = () => ({{ got: [], fresh: [], known_put(k) {{ this.got.push(...k); }}, known_take() {{ const f = Float64Array.from(this.fresh); this.fresh = []; return f; }} }});
"""


def run(body):
    r = subprocess.run(["node", "--input-type=module", "-e", PRELUDE + body], capture_output=True, encoding="utf-8", timeout=60)
    assert r.returncode == 0, r.stderr
    return json.loads(r.stdout.strip().splitlines()[-1])


def test_a_worker_takes_the_numbers_of_the_others_once_and_tells_its_own():
    assert run("""
const store = knownStore(), a = {}, b = {}, feat = wasm(), late = wasm(), mods = [feat, feat, { other: 1 }], here = knownHere(() => mods);
store.add([Float64Array.of(1, 2)]); store.add(undefined);
const first = store.next(a), none = store.next(a);
feat.fresh = [7];
const r = await here.around(first, async () => ({ json: feat.got.join() }));      // given before the job
store.add(r.known);
const quiet = await here.around(undefined, () => ({ x: 1 }));
mods.push(late);                                                                  // a module loaded later gets what the worker has
await here.around(store.next(a), () => ({}));
console.log(JSON.stringify([r.json, r.known.map(k => [...k]), none === undefined, quiet, feat.got, late.got, store.next(b).map(k => [...k])]));""") == [
        "1,2", [[7]], True, {"x": 1}, [1, 2, 7], [1, 2, 7], [[1, 2], [7]]]


def test_the_pool_hands_the_numbers_of_a_detection_to_its_other_workers():
    assert run("""
const seen = [];
let n = 0;
class W {
  constructor() { this.k = n++; }
  postMessage(m) {
    if (m.op !== "init") seen.push([m.op, this.k, (m.known || []).map(k => [...k])]);
    setTimeout(() => this.onmessage({ data: { id: m.id, ok: true, bytes: new Uint8Array(1), mem: 1, ...(m.op === "detect" ? { known: [Float64Array.of(this.k + 1)] } : {}) } }), 1);
  }
  terminate() {}
}
const pool = createFeatPool({ workerUrl: "x", size: 2, idleMs: 0, wasm: { feat: { jsUrl: "j", wasmUrl: "w" } }, WorkerClass: W });
const files = ["a", "b"].map(f => ({ name: f, path: f, id: f }));
const out = await pool.detectAll(files, "{}");
await pool.align(out, ["a", "b"], "{}");
const align = seen.find(s => s[0] === "align");
console.log(JSON.stringify([seen.filter(s => s[0] === "detect").length, align[2].flat().sort(), pool.known.next({}).length]));
process.exit(0);""") == [2, [1, 2], 2]
