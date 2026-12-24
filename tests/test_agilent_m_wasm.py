"""An Agilent method folder *.m in the site: the lazy .wasm `filemethod` (mzlab-filemethod-wasm, through Node: `agilent_m_metodo` and `agilent_m_check`, the two calls rust-metodo.js
makes) gives byte for byte the rows `mzlab-cli method check FOLDER.m RUN` writes, on a made-up folder and two made-up runs (tools/agilent_sintetico.py): one acquired with that
method, one with another. A broken document gives the engine's error. Skipped on a machine without cargo, wasm-bindgen or node; in CI those are required and a missing one fails."""
import html
import json
import re
import subprocess
import sys
from pathlib import Path

import pytest
from cargo_util import build, cli, cli_argv, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import agilent_sintetico  # noqa: E402

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NODE = """const [dir, folder, name, runDoc] = process.argv.slice(2);
const { agilent_m_metodo, agilent_m_check } = require(dir + '/mzlab_filemethod_wasm.js'), fs = require('fs'), path = require('path');
const names = fs.readdirSync(folder, { recursive: true }).filter(n => fs.statSync(path.join(folder, n)).isFile()).sort(), parts = names.map(n => fs.readFileSync(path.join(folder, n)));
const doc = agilent_m_metodo(name, names.map(n => n.replaceAll('\\\\', '/')).join('\\n'), new Uint32Array(parts.map(p => p.length)), new Uint8Array(Buffer.concat(parts)));
let out; try { out = { doc, rows: agilent_m_check(name, doc, fs.readFileSync(runDoc, 'utf8')) }; } catch (x) { out = { doc, e: String(x) }; }
process.stdout.write(JSON.stringify(out));"""
METHOD = "Test method.m"


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    w = tmp_path_factory.mktemp("agilentm")
    build("-p", "mzlab-cli")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(w / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-filemethod-wasm")))
    (w / "run.js").write_text(NODE, encoding="utf-8")
    agilent_sintetico.write_method_m(w, METHOD)
    return w


def wasm(work, run_doc: str) -> dict:
    (work / "run.json").write_text(run_doc, encoding="utf-8")
    p = subprocess.run(["node", str(work / "run.js"), str(work / "pkg"), str(work / METHOD), METHOD, str(work / "run.json")], capture_output=True, encoding="utf-8", check=True)
    return json.loads(p.stdout)


@pytest.mark.parametrize("method_file", ["C:\\Methods\\Test method.M", "C:\\Methods\\Another.M"])
def test_the_wasm_gives_the_rows_of_method_check(work, tmp_path, method_file):
    d = agilent_sintetico.write(tmp_path, "one.D", 40, method_file, (108.1, 111.0, 200.0))
    cli("file", "convert", str(d), "--out", str(tmp_path / "conv"), "--json")
    mzml = next((tmp_path / "conv").rglob("*.mzML"))
    doc = html.unescape(re.search(r'userParam name="mzLab method/1" value="([^"]*)"', mzml.read_text(encoding="utf-8")).group(1))
    got = wasm(work, doc)
    assert "e" not in got, got
    assert [c["name"] for c in json.loads(got["doc"])["quantification"]["compounds"]], "the compounds of the folder are read"
    p = subprocess.run(cli_argv("method", "check", str(work / METHOD), str(mzml)), cwd=ROOT, capture_output=True, encoding="utf-8")
    assert p.returncode in (0, 1), p.stderr      # 1 = a row differs: the document is written all the same
    want = p.stdout
    assert got["rows"] in want
    assert len(json.loads(got["rows"])) == len(json.loads(want)["checks"][0]["rows"]) > 0


def test_a_broken_document_is_the_engine_error(work):
    assert "error_key" in json.loads(wasm(work, "{")["e"])
