"""The reader of typed text in the site: the lazy .wasm `search` (crates/mzlab-search-wasm, `read`, the call rust-textread.js makes for `api/read`) answers
tests/dati/text_read.json byte for byte, the file that the app and the core are held to (crates/mzlab-desktop/tests/parity_read.rs). The wasm leg must fail, not
skip, in CI when its tools are missing (the canary below); a machine without cargo, wasm-bindgen or node skips it."""
import json
import subprocess
from pathlib import Path

import pytest
from cargo_util import run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
FIXTURE = ROOT / "tests" / "dati" / "text_read.json"


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("textread")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-search-wasm")))
    return d / "pkg"


def test_the_wasm_answers_the_fixture_byte_for_byte(pkg):
    cases = json.loads(FIXTURE.read_text(encoding="utf-8"))["cases"]
    assert len(cases) >= 40
    for c in cases:
        r = subprocess.run(["node", "tests/text_read_wasm_node.js", str(pkg), c["request"]], cwd=ROOT, capture_output=True, encoding="utf-8")
        if c["answer"] is not None:
            assert r.returncode == 0 and r.stdout == c["answer"], c["request"]
        else:
            assert r.returncode == 1 and r.stderr == c["error"], c["request"]
