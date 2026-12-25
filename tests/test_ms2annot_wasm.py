"""The formulas of MS2 peaks in the site: the lazy .wasm `ms2annot` (crates/mzlab-spectrum-wasm, `ms2_annotate`, the call rust-ms2annot.js makes for
`api/ms2annot`) answers tests/dati/ms2_annot.json byte for byte, the file that the app and the core are held to (crates/mzlab-desktop/tests/parity_ms2annot.rs)
and that `mzlab-cli ms2 annotate --request` reproduces. The wasm leg must fail, not skip, in CI when its tools are missing (the canary below)."""
import json
import subprocess
from pathlib import Path

import pytest
from cargo_util import build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
FIXTURE = ROOT / "tests" / "dati" / "ms2_annot.json"


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("ms2annot")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-spectrum-wasm")))
    return d / "pkg"


def test_the_wasm_answers_the_fixture_byte_for_byte(pkg):
    cases = json.loads(FIXTURE.read_text(encoding="utf-8"))["cases"]
    assert len(cases) >= 8
    for c in cases:
        r = subprocess.run(["node", "tests/ms2annot_wasm_node.js", str(pkg), c["request"]], cwd=ROOT, capture_output=True, encoding="utf-8")
        if c["answer"] is not None:
            assert r.returncode == 0 and r.stdout == c["answer"], c["request"]
        else:
            assert r.returncode == 1 and r.stderr == c["error"], c["request"]


def test_the_cli_prints_the_same_bytes_for_the_same_request(tmp_path):
    build("-p", "mzlab-cli")
    for i, c in enumerate(json.loads(FIXTURE.read_text(encoding="utf-8"))["cases"]):
        if c["answer"] is None:
            continue
        f = tmp_path / f"r{i}.json"
        f.write_text(c["request"], encoding="utf-8")
        assert cli("ms2", "annotate", "--request", str(f)).stdout == c["answer"] + "\n", c["request"]
