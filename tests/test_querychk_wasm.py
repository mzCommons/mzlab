"""The formulas of library query checks in the site: the lazy .wasm `querychk` (crates/mzlab-spectrum-wasm, `query_checks`, the call rust-querychk.js makes for
`api/querychk`) answers tests/dati/query_checks.json byte for byte, the file that the app and the core are held to (crates/mzlab-desktop/tests/parity_querychk.rs)
and that `mzlab-cli ms2 checks --request` reproduces. The wasm leg must fail, not skip, in CI when its tools are missing (the canary below)."""
import json
import subprocess
from pathlib import Path

import pytest
from cargo_util import build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
FIXTURE = ROOT / "tests" / "dati" / "query_checks.json"


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("querychk")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-spectrum-wasm")))
    return d / "pkg"


def test_the_wasm_answers_the_fixture_byte_for_byte(pkg):
    cases = json.loads(FIXTURE.read_text(encoding="utf-8"))["cases"]
    assert len(cases) >= 8
    for c in cases:
        r = subprocess.run(["node", "tests/querychk_wasm_node.js", str(pkg), c["request"]], cwd=ROOT, capture_output=True, encoding="utf-8")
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
        assert cli("ms2", "checks", "--request", str(f)).stdout == c["answer"] + "\n", c["request"]
