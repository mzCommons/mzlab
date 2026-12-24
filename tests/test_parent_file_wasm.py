"""A structure file on the Flow parent card: open/1 of the molkit .wasm, then parent/1 of the same .wasm (tests/parent_file_wasm_node.js, the
route of flow/lazy/flow-parent-card.js) gives every card of tests/dati/parent_file.json byte for byte like `mzlab-cli mol parent FILE --json` and the
app (crates/mzlab-desktop/tests/parent_file.rs); and a stored card made again with new settings (request key `card`) gives every card of
tests/dati/parent_kept.json like `mzlab-cli mol parent --card FILE` and the app. Skipped without cargo, wasm-bindgen or node on a machine, never in CI."""
import base64
import json
from pathlib import Path

import pytest
from cargo_util import cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("parentfile")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-mol-wasm")))
    return d


def test_a_structure_file_through_the_wasm_equals_the_cli_and_the_app_fixture(pkg, tmp_path):
    fx = json.loads((ROOT / "tests" / "dati" / "parent_file.json").read_text(encoding="utf-8"))
    assert {c["name"] for c in fx["cases"]} >= {"sdf_two_records", "utf16_molfile"}
    for c in fx["cases"]:
        f = tmp_path / c["file"]
        f.write_bytes(base64.b64decode(c["bytes_b64"]))
        site = run("node", "tests/parent_file_wasm_node.js", str(pkg), str(f)).stdout
        assert site.strip() == c["parent"], c["name"]
        assert site == cli("mol", "parent", str(f), "--json", runner=lambda *a: run(*a).stdout), c["name"]
    two = json.loads(next(c["parent"] for c in fx["cases"] if c["name"] == "sdf_two_records"))
    assert two["schema"] == "parent/1" and two["input"]["kind"] == "molfile" and any(w["key"] == "records" for w in two["warnings"])


def test_a_stored_card_made_again_through_the_wasm_equals_the_cli_and_the_app_fixture(pkg, tmp_path):
    fx = json.loads((ROOT / "tests" / "dati" / "parent_kept.json").read_text(encoding="utf-8"))
    assert {c["name"] for c in fx["cases"]} >= {"sdf_records_ion_rt", "reordered_atoms"}
    for c in fx["cases"]:
        request = {**c["settings"], "card": json.loads(c["card"])}
        site = run("node", "tests/parent_wasm_node.js", str(pkg), json.dumps(request)).stdout
        assert site.strip() == c["parent"], c["name"]
        f = tmp_path / "card.json"
        f.write_text(c["card"], encoding="utf-8")
        assert site == cli("mol", "parent", "--card", str(f), *c["cli"], "--json", runner=lambda *a: run(*a).stdout), c["name"]
    kept = json.loads(next(c["parent"] for c in fx["cases"] if c["name"] == "sdf_records_ion_rt"))
    assert kept["input"]["kind"] == "molfile" and kept["adduct"] == "[M-H]-" and any(w["key"] == "records" for w in kept["warnings"])
