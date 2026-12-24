"""draw-kit.js, the one instance of `molkit` in Draw: every part gets the same one; a trap in one function (a .wasm that stops) gives the next request a fresh
instance, an error of the engine keeps it, and a module of another build is refused. The module is a stand-in with the same exports."""
import hashlib
import json
import shutil
import subprocess
from pathlib import Path

import pytest

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")

MODULE = """
globalThis.started = (globalThis.started || 0) + 1;
const id = globalThis.started;
export default async () => {};
export const version = () => globalThis.bridge;
export const labels = () => "labels " + id;
export const check = () => { throw new WebAssembly.RuntimeError("unreachable"); };
export const cut = () => { throw '{"error_key":"error.grafo.cut.none","params":{}}'; };
"""

SCRIPT = """
import fs from "node:fs";
globalThis.fetch = async u => { const b = fs.readFileSync(new URL(u)); return { ok: true, json: async () => JSON.parse(b), arrayBuffer: async () => b }; };
const { molkit } = await import("./draw-kit.js");
const out = [], says = async f => { try { return (await molkit())[f](); } catch (e) { return e instanceof WebAssembly.RuntimeError ? "trap" : typeof e === "string" ? "error" : e.message; } };
globalThis.bridge = "molkit/0"; out.push(await says("labels"));
globalThis.bridge = VERSION;
out.push(await molkit() === await molkit());
for (const f of ["labels", "cut", "labels", "check", "labels", "labels"]) out.push(await says(f));
console.log(JSON.stringify(out));
"""


def test_a_trap_gives_a_fresh_instance_and_an_error_keeps_it(tmp_path):
    for f in ("draw-kit.js", "feat-manifesto.js"):
        shutil.copy(WEB / f, tmp_path / f)
    (tmp_path / "package.json").write_text('{"type":"module"}', encoding="utf-8")
    d = tmp_path / "wasm-feat"
    d.mkdir()
    (d / "molkit.js").write_text(MODULE, encoding="utf-8")
    (d / "molkit.wasm").write_bytes(b"x")
    entry = {"js": "molkit.js", "wasm": "molkit.wasm", "sha256": hashlib.sha256(b"x").hexdigest()}
    (d / "manifest.json").write_text(json.dumps({"molkit": entry}), encoding="utf-8")
    bridge = next(ln.split('"')[1] for ln in (WEB / "draw-kit.js").read_text(encoding="utf-8").splitlines() if ln.startswith("const VERSION"))
    (tmp_path / "t.js").write_text(SCRIPT.replace("VERSION", json.dumps(bridge)), encoding="utf-8")
    r = subprocess.run(["node", "t.js"], cwd=tmp_path, capture_output=True, encoding="utf-8", timeout=60)
    assert r.returncode == 0, r.stderr
    assert json.loads(r.stdout) == ["molkit version", True, "labels 1", "error", "labels 1", "trap", "labels 2", "labels 2"]


def test_the_page_and_the_crate_name_the_same_bridge():
    crate = (WEB.parents[1] / "crates" / "mzlab-mol-wasm" / "src" / "lib.rs").read_text(encoding="utf-8")
    bridge = crate.split('const BRIDGE: &str = "')[1].split('"')[0]
    for f in ("draw-kit.js", "reactivity-worker.js"):
        assert f'"{bridge}"' in (WEB / f).read_text(encoding="utf-8"), f
