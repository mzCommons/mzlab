"""The molkit .wasm (crates/mzlab-mol-wasm, `parent`, the card of the Flow input) gives the `parent/1` of tests/dati/parent_card.json byte for byte
like `mzlab-cli mol parent` and the app (crates/mzlab-desktop/tests/labels.rs), and a bad request as a keyed JSON error. Skipped without cargo, wasm-bindgen
or node on a machine, never in CI."""
import json
import subprocess
from pathlib import Path

import pytest
from cargo_util import cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("parentcard")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-mol-wasm")))
    return d / "pkg"


def test_parent_card_through_wasm_equals_the_cli_and_the_app_fixture(pkg, tmp_path):
    fx = json.loads((ROOT / "tests" / "dati" / "parent_card.json").read_text(encoding="utf-8"))
    assert any("ms2" in c["request"] for c in fx["cases"]) and any(c["request"]["spec"].startswith("molfile:") for c in fx["cases"])
    for c in fx["cases"]:
        site = run("node", "tests/parent_wasm_node.js", str(pkg), json.dumps(c["request"])).stdout
        assert site.strip() == c["parent"], c["name"]
        args = ["mol", "parent", *c["cli"], "--json"]
        if "ms2_name" in c:
            ms2 = tmp_path / c["ms2_name"]
            ms2.write_bytes(c["ms2_bytes"].encode("utf-8"))  # bytes: Windows write_text would turn LF into CRLF
            args += ["--ms2", str(ms2)]
        assert site == cli(*args, runner=lambda *a: run(*a).stdout), c["name"]


def test_a_bad_request_is_a_keyed_error(pkg):
    for req, key in (({"spec": "smiles:CCO", "adduct": "[M+X]+"}, "err.parent.adduct"), ({"spec": "smiles:C(("}, "err.mol.draw.smiles")):
        r = subprocess.run(["node", "tests/parent_wasm_node.js", str(pkg), json.dumps(req)], cwd=ROOT, capture_output=True, encoding="utf-8")
        assert r.returncode == 1 and json.loads(r.stderr)["error_key"] == key, r.stderr
