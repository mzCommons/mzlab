"""The msngrafo .wasm gives the expectations of the structure rules that the command line computes, and `msn_graph` fed with them (query key `attese`)
gives the same bytes as `mzlab-cli msn graph --rules --smiles` (the page = the command). Skipped without cargo, wasm-bindgen or node."""
import json
import subprocess
from pathlib import Path
from urllib.parse import quote

import pytest
from cargo_util import build, build_example, cli, example, run, wasm_leg

ROOT = Path(__file__).resolve().parents[1]
MZML = ROOT / "tests" / "golden" / "ref" / "msntree_rotta" / "msn.mzML"
SMILES = "CCOC(=O)c1c[nH]c2ccccc12"
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("msnregole")
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-msngrafo-wasm")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), "target/wasm32-unknown-unknown/release/mzlab_msngrafo_wasm.wasm")
    build_example("mzlab-core", "mzidx")
    example("mzlab-core", "mzidx", str(MZML), str(d / "msn.mzidx"))
    return d


def expectations(pkg, smiles):
    return run("node", str(ROOT / "tests" / "msnregole_wasm_node.js"), str(pkg / "pkg"), smiles).stdout


def test_expectations_are_a_list_of_rule_formula_ion(pkg):
    a = json.loads(expectations(pkg, SMILES))
    assert a and all(len(x) == 3 and x[2] in (0, 1) for x in a)


def test_a_bad_smiles_is_a_keyed_error(pkg):
    r = subprocess.run(["node", str(ROOT / "tests" / "msnregole_wasm_node.js"), str(pkg / "pkg"), "C(("], capture_output=True, encoding="utf-8")
    assert r.returncode != 0 and "error_key" in r.stderr


def test_graph_with_the_expectations_of_the_wasm_is_the_graph_of_the_command(pkg):
    base = f"formula=C14H15N3O5%2B&rules=1&smiles={quote(SMILES, safe='')}"
    query = f"{base}&expected={quote(expectations(pkg, SMILES), safe='')}"
    got = run("node", str(ROOT / "tests" / "msngrafo_wasm_node.js"), str(pkg / "pkg"), str(pkg / "msn.mzidx"), str(MZML), query).stdout
    want = cli("msn", "graph", str(MZML), "--formula", "C14H15N3O5+", "--smiles", SMILES, "--rules").stdout
    assert got + "\n" == want
    assert '"rules":' in got
