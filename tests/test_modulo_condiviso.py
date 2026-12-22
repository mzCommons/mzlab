"""compileOnce shares one compile per URL; qualita.js hands the compiled engine to the peaks worker before any operation (tests/modulo_condiviso_node.mjs)."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent


@pytest.fixture(scope="module")
def out():
    if shutil.which("node") is None:
        pytest.skip("node is not installed")
    r = subprocess.run(["node", str(ROOT / "tests" / "modulo_condiviso_node.mjs")], capture_output=True, text=True, check=False)
    assert r.returncode == 0, r.stderr[-2000:]
    return json.loads(r.stdout)


def test_two_callers_compile_once(out):
    assert out["shared"] == {"compiles": 1, "same": True}
    assert out["samePromise"] is True


def test_failed_compile_is_dropped_and_retried(out):
    assert out["retry"]["bad"] is None
    assert out["retry"]["retryIsModule"] is True
    assert out["retry"]["compiles"] == 3  # two attempts that fail, then one compile


def test_quality_posts_the_module_first_and_does_not_compile_again(out):
    q = out["qualita"]
    assert q["posted"][0] == "module" and q["posted"].count("module") == 1
    assert q["compiles"] == 1
    assert q["answered"]


WEBKIT = """
const ua = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) %s Safari/605.1.15";
Object.defineProperty(globalThis, "navigator", { value: { userAgent: ua }, configurable: true });
let compiles = 0; const sent = [];
globalThis.fetch = async () => ({ arrayBuffer: async () => new ArrayBuffer(8) });
globalThis.WebAssembly = { compileStreaming: async () => { compiles++; return { fake: 1 }; }, compile: async () => { compiles++; return { fake: 1 }; } };
const { compileOnce } = await import("%s/rust-supervisor.js"), { createPool } = await import("%s/idxpool.js");
const engine = await compileOnce(new URL("file:///site/e.wasm"))();
class W { constructor() { setTimeout(() => this.onmessage({ data: { op: "ready" } }), 1); } terminate() {}
  postMessage(m) { if (m.op === "module") sent.push(m.module && m.module.fake); else setTimeout(() => this.onmessage({ data: { op: "done", stats: {} } }), 2); } }
for (const module of [null, { fake: 2 }]) await createPool({ workerUrl: "w", size: 1, WorkerClass: W, moduleUrl: "file:///site/i.wasm", module }).build({ name: "a", blob: "a" });
console.log(JSON.stringify({ engine: engine && engine.fake, sent, compiles })); process.exit(0);
"""


@pytest.mark.parametrize("browser, want", [
    ("Version/26.2", {"engine": None, "sent": [None, None], "compiles": 0}),
    ("CriOS/143.0", {"engine": None, "sent": [None, None], "compiles": 0}),
    ("Chrome/143.0", {"engine": 1, "sent": [1, 2], "compiles": 2}),
])
def test_on_webkit_every_worker_compiles_its_own_module(browser, want):
    if shutil.which("node") is None:
        pytest.skip("node is not installed")
    web = (ROOT / "mzlab" / "web").as_uri()
    r = subprocess.run(["node", "--input-type=module", "-e", WEBKIT % (browser, web, web)], capture_output=True, text=True, check=False)
    assert r.returncode == 0, r.stderr[-2000:]
    assert json.loads(r.stdout) == want


def test_workers_parse():
    if shutil.which("node") is None:
        pytest.skip("node is not installed")
    for f in ("peaks-worker.js", "esporta-dati-worker.js"):
        r = subprocess.run(["node", "--check", "--input-type=module"], input=(ROOT / "mzlab" / "web" / f).read_text(), capture_output=True, text=True, check=False)
        assert r.returncode == 0, f + r.stderr[-500:]
