"""The floor of aquatic toxicity in the browser: `baseline` of the molkit .wasm (through Node) gives the bytes of `mzlab-cli mol baseline --json` and of
tests/dati/baseline.json (which the app route `feat/grafo` kind `baseline` reads too, crates/mzlab-desktop/tests/baseline.rs): the estimate of each structure and
the joined table; a table with no SMILES column is a keyed error. Skipped on a machine without cargo, wasm-bindgen or node, never in CI."""
import json
import subprocess
from pathlib import Path

import pytest
from cargo_util import build, cli, wasm_leg

ROOT = Path(__file__).resolve().parents[1]
FX = json.loads((ROOT / "tests" / "dati" / "baseline.json").read_text(encoding="utf-8"))
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


def run(*a):
    return subprocess.run(a, cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout


def text(rel):
    return (ROOT / rel).read_text(encoding="utf-8")


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    out = tmp_path_factory.mktemp("molkit")
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-mol-wasm", runner=run)
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(out), "target/wasm32-unknown-unknown/release/mzlab_mol_wasm.wasm")
    return out


def site(pkg, tmp_path, request):
    f = tmp_path / "req.json"
    f.write_text(json.dumps(request), encoding="utf-8")
    return run("node", "tests/molkit_wasm_node.js", str(pkg), f"@{f}", "baseline").rstrip("\n")


def test_the_estimate_through_wasm_equals_the_cli_and_the_fixture(pkg, tmp_path):
    structures = FX["estimate"]["file"]
    got = site(pkg, tmp_path, {"structures": text(structures)})
    assert got == FX["estimate"]["list"]
    assert cli("mol", "baseline", str(ROOT / structures), "--json", runner=run).rstrip("\n") == got


def test_the_joined_table_through_wasm_equals_the_cli_and_the_fixture(pkg, tmp_path):
    structures, table = FX["estimate"]["file"], FX["table"]["file"]
    joined = site(pkg, tmp_path, {"structures": text(structures), "table": text(table), "id": "Feature"})
    assert joined == FX["table"]["out"]
    assert cli("mol", "baseline", str(ROOT / structures), "--table", str(ROOT / table), "--id", "Feature", "--json", runner=run).rstrip("\n") == joined


def test_a_table_with_no_smiles_column_is_a_keyed_error(pkg, tmp_path):
    f = tmp_path / "bad.json"
    f.write_text(json.dumps({"structures": "a,b\n1,2\n"}), encoding="utf-8")
    r = subprocess.run(["node", "tests/molkit_wasm_node.js", str(pkg), f"@{f}", "baseline"], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.returncode == 1 and json.loads(r.stderr)["error_key"] == "error.baseline.columns", r.stderr
