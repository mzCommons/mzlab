"""`file sequence` in the site: the lazy .wasm `search` (mzlab-search-wasm, through Node: `sequence(bytes, name)`, the call rust-sequence.js makes for `api/sequence`) gives
byte for byte what `mzlab-cli file sequence` prints for the synthetic v66 sequence file; a file that is not a sequence gives the engine's error key. The app answers the same op
(`crates/mzlab-desktop/tests/parity_sequence.rs`). Skipped on a machine without cargo, wasm-bindgen or node; in CI (GITHUB_ACTIONS) those are required and a missing one fails."""
import json
import subprocess
from pathlib import Path

import pytest
from cargo_util import build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
FILE = ROOT / "crates" / "mzlab-cli" / "tests" / "data" / "sequence" / "synthetic-v66.sld"
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NODE = """const [dir, path, name] = process.argv.slice(2);
const { sequence } = require(dir + '/mzlab_search_wasm.js'), fs = require('fs');
let out; try { out = { s: sequence(new Uint8Array(fs.readFileSync(path)), name) }; } catch (x) { out = { e: String(x) }; }
process.stdout.write(JSON.stringify(out));"""


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    w = tmp_path_factory.mktemp("sequence")
    build("-p", "mzlab-cli")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(w / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-search-wasm")))
    (w / "run.js").write_text(NODE, encoding="utf-8")
    return w


def wasm(work, path: Path, name: str) -> dict:
    p = subprocess.run(["node", str(work / "run.js"), str(work / "pkg"), str(path), name], capture_output=True, encoding="utf-8", check=True)
    return json.loads(p.stdout)


def test_the_wasm_gives_the_bytes_of_file_sequence(work):
    got = wasm(work, FILE, FILE.name)
    want = cli("file", "sequence", str(FILE)).stdout
    assert "e" not in got, got
    assert got["s"] + "\n" == want
    assert json.loads(want)["schema"] == "sequence/1"
    assert len(json.loads(want)["rows"]) == 3


def test_the_wasm_gives_the_run_order_of_file_method(work, tmp_path):
    run_file = tmp_path / "sample_a.mzML"
    run_file.write_bytes((ROOT / "mzlab" / "web" / "esempi" / "FullScan-0min.mzML").read_bytes())
    want = cli("file", "method", str(run_file), "--sequence", str(FILE)).stdout.rstrip("\n")
    doc = json.loads(want)["run_order"]
    assert doc["position"] == 3 and [a["role"] for a in doc["around"]] == ["blank", "standard"]
    script = (work / "run.js").read_text(encoding="utf-8").replace("const { sequence }", "const { sequence_run }").replace(
        "sequence(new Uint8Array(fs.readFileSync(path)), name)", "sequence_run(new Uint8Array(fs.readFileSync(path)), name, 'sample_a.mzML')")
    (tmp_path / "order.js").write_text(script, encoding="utf-8")
    p = subprocess.run(["node", str(tmp_path / "order.js"), str(work / "pkg"), str(FILE), FILE.name], capture_output=True, encoding="utf-8", check=True)
    got = json.loads(p.stdout)
    assert "e" not in got, got
    assert want.endswith(',"run_order":' + got["s"] + "}")


def test_a_file_that_is_not_a_sequence_is_the_engine_error(work, tmp_path):
    junk = tmp_path / "x.sld"
    junk.write_bytes(b"not a sequence")
    got = wasm(work, junk, "x.sld")
    assert json.loads(got["e"])["error_key"] == "err.file.notSld", got
