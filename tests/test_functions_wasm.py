"""The correction of a Waters function in the site: the lazy .wasm `functions` (mzlab-functions-wasm, through Node: the calls rust-functions.js makes for `api/functions`) writes the index
`mzlab-cli file index` builds for the same correction, byte for byte, in both directions, and gives the automatic index back. The app: `crates/mzlab-desktop/tests/parity_functions.rs`.
Skipped on a machine without cargo, wasm-bindgen or node; in CI (GITHUB_ACTIONS) those are required and a missing one fails."""
import json
import subprocess
import sys
from pathlib import Path

import pytest
from cargo_util import build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NODE = """const [dir, path, name, set] = process.argv.slice(2);
const m = require(dir + '/mzlab_functions_wasm.js'), fs = require('fs'), fd = fs.openSync(path, 'r+');
const read = (at, n) => { const b = Buffer.alloc(n); return new Uint8Array(b.subarray(0, fs.readSync(fd, b, 0, n, at))); };
const write = (at, b) => { fs.writeSync(fd, b, 0, b.length, at); };
let out; try {
  if (set !== undefined) fs.ftruncateSync(fd, m.functions_apply(fs.fstatSync(fd).size, read, write, name, set));
  out = { s: m.functions_list(fs.fstatSync(fd).size, read) };
} catch (x) { out = { e: String(x) }; }
process.stdout.write(JSON.stringify(out));"""


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    w = tmp_path_factory.mktemp("functions")
    build("-p", "mzlab-cli")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(w / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-functions-wasm")))
    (w / "run.js").write_text(NODE, encoding="utf-8")
    return w


def index(file: Path, folder: Path, *flags: str) -> Path:
    """The index the CLI keeps for `file`."""
    cli("file", "index", str(file), "--cache", str(folder), *flags)
    return next(folder.rglob("*.mzidx"))


@pytest.mark.parametrize("reference", [True, False])
def test_the_wasm_writes_the_correction_as_the_engine(work, tmp_path, reference):
    file = tmp_path / "waters.mzML"
    subprocess.run([sys.executable, str(ROOT / "tools" / "waters_mzml.py"), str(file), *(["--reference"] if reference else [])], check=True)
    idx = index(file, tmp_path / "cache")
    auto = idx.read_bytes()

    def wasm(*args: str) -> dict:
        p = subprocess.run(["node", str(work / "run.js"), str(work / "pkg"), str(idx), file.name, *args], capture_output=True, encoding="utf-8", check=True)
        return json.loads(p.stdout)

    assert wasm()["s"] + "\n" == cli("file", "functions", str(file)).stdout
    word = "ms2" if reference else "lock"
    assert wasm(f"2={word}")["s"] + "\n" == cli("file", "functions", str(file), "--function", f"2={word}").stdout
    assert idx.read_bytes() != auto
    assert json.loads(wasm("9=ms2")["e"])["error_key"] == "err.function.unknown"
    wasm("")
    assert idx.read_bytes() == auto, "the automatic index is not back"
