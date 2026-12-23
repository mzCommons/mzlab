"""The workers that answer the facts of the files of a Flow run (`kit.ask` of flow/lazy/flow-web-run.js, run by node with a scripted fake Worker): which questions run together, and which are asked once."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

JS = Path(__file__).resolve().parent.parent / "flow" / "lazy" / "flow-web-run.js"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")

PRELUDE = f"""
const {{ readFileSync }} = await import("node:fs");
let shared = true, busy = new Map(), most = 0, clash = 0, workers = 0; const seen = [];
// the fake worker: one question at a time, 5 ms each; it notes how many questions run together and the files two of them read at the same time
globalThis.Worker = class {{
  constructor() {{ workers++; this.on = new Map(); this.line = Promise.resolve(); }}
  addEventListener(k, f) {{ this.on.set(f, k); }}
  removeEventListener(k, f) {{ this.on.delete(f); }}
  terminate() {{}}
  postMessage(m) {{ this.line = this.line.then(() => this.work(m)); }}
  async work(m) {{
    seen.push([m.op, ...m.paths]);
    if (m.paths.some(p => [...busy.values()].flat().includes(p))) clash++;
    busy.set(m, m.paths); most = Math.max(most, busy.size);
    await new Promise(r => setTimeout(r, 5));
    busy.delete(m);
    const bad = m.op === "bad", data = bad ? {{ id: m.id, error: {{ key: "error.x", params: {{}}, text: "x" }} }} : {{ id: m.id, ok: true, json: JSON.stringify(m.op === "shared" ? shared : {{ op: m.op, paths: m.paths, mb: m.budgetMb }}) }};
    for (const [f, k] of [...this.on]) if (k === "message") f({{ data }});
  }}
}};
globalThis.window = globalThis; globalThis.FLOW = {{ runners: {{}} }}; globalThis.document = {{ baseURI: "http://x/" }};
globalThis.MZLAB_RUST = {{ choice: {{ mb: 1024, high_mb: 3072 }} }};
globalThis.QTOOLS = {{ ctx: {{ base: "http://x/", files: {{ "feat-worker.js": 1 }} }} }};
globalThis.fetch = async () => ({{ json: async () => ({{ feat: {{ js: "f.js", wasm: "f.wasm" }}, proofs: {{ js: "f.js", wasm: "f.wasm" }} }}) }});
const text = readFileSync({str(JS)!r}, "utf-8").replace(/await import\\([^)]*url\\)/, "({{ poolSize: () => 3, createFeatPool: () => ({{}}) }})");
(0, eval)(text);
const kit = FLOW.runners.web.kit, idx = (name, key = "1") => ({{ path: name, key }});
const out = v => {{ console.log(JSON.stringify(v)); process.exit(0); }};
"""


def run(body):
    r = subprocess.run(["node", "--input-type=module", "-e", PRELUDE + body], capture_output=True, encoding="utf-8", timeout=60)
    assert r.returncode == 0, r.stderr
    return json.loads(r.stdout.strip().splitlines()[-1])


ASK = """
const files = ["a", "b", "c", "d", "e", "f"], one = files.flatMap(f => [["sha", [f]], ["meta", [f, f]]]);
const asked = [...one.slice(0, 6), ["meta", files], ...one.slice(6)];
const got = await Promise.all(asked.map(([op, paths]) => kit.ask({ op, paths })));
out({ right: got.every((g, k) => g.op === asked[k][0] && g.paths.join() === asked[k][1].join()), most, clash, workers, order: seen.filter(s => s.length === 7).length });
"""


def test_files_are_read_in_parallel_and_every_answer_is_of_its_question():
    r = run(ASK)
    assert r["right"] and r["most"] == 3 and r["workers"] == 3 and r["order"] == 1, r


def test_without_shared_readers_no_file_is_open_twice():
    r = run("shared = false;" + ASK)
    assert r["right"] and r["clash"] == 0 and r["most"] == 3 and r["workers"] == 3, r


def test_a_job_that_opens_every_index_waits_only_without_shared_readers():
    body = """
await kit.ask({ op: "sha", paths: ["a"] });      // the workers know by now what the browser can do
let ended = 0;
const first = ["a", "b", "c"].map(p => kit.ask({ op: "sha", paths: [p] }).then(() => { ended++; }));
await new Promise(r => setTimeout(r, 1));      // the questions are with the workers, 5 ms each
const before = kit.inTurn(null, async () => ended);
await Promise.all(first); out(await before);"""
    assert run(body) == 0
    assert run("shared = false;" + body) == 3


def test_a_refused_question_does_not_stop_the_next_one():
    assert run("""
const bad = await kit.ask({ op: "bad", paths: ["a"] }).catch(e => e.key);
out([bad, (await kit.ask({ op: "sha", paths: ["a"] })).op]);""") == ["error.x", "sha"]


def test_the_estimate_of_a_detection_is_asked_once_and_with_the_memory_of_the_page():
    r = run("""
const a = await kit.stimaDetect(idx("a"), "r"), again = await kit.stimaDetect(idx("a"), "r", 1024);
const n = () => seen.filter(s => s[0] === "detect").length, once = n();
await kit.stimaDetect(idx("a", "2"), "r"); await kit.stimaDetect(idx("a"), "other"); await kit.stimaDetect(idx("a"), "r", 192);
out([a.mb, again.mb, once, n()]);""")
    assert r == [1024, 1024, 1, 4]
