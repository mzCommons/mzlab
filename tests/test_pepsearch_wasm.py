"""The peptide search in the site: the lazy .wasm `pepsearch` (crates/mzlab-pepsearch-wasm, run by mzlab/web/pepsearch-worker.js) gives the bytes of
`mzlab-cli search peptides` on the invented run of tests/data/pepsearch; the CSV made from an answer is the one of a search asked as CSV. The app is held to the core by
crates/mzlab-desktop/tests/parity_pepsearch.rs. The wasm leg must fail, not skip, in CI when its tools are missing (the canary below)."""
import json
import subprocess
from pathlib import Path

import pytest
from cargo_util import cli_bin, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
DATA = ROOT / "tests" / "data" / "pepsearch"
RUN, FASTA = DATA / "run.mzML", DATA / "proteins.fasta"


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("pepsearch")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-pepsearch-wasm")))
    key = json.loads(cli("file", "index", "--cache", str(d / "cache"), str(RUN)))["files"][0]["key"]
    (d / "cache" / key).rename(d / "run.mzidx")
    return d


def cli(*args):
    r = subprocess.run([str(cli_bin()), *args], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    return r.stdout


def site(d, query, *table):
    return subprocess.run(["node", "tests/pepsearch_wasm_node.js", str(d / "pkg"), str(d / "run.mzidx"), str(FASTA), query, *table], cwd=ROOT, capture_output=True, encoding="utf-8")


@pytest.mark.parametrize("asked", [{}, {"variable": "Phospho@S,T;Oxidation@M", "maxvar": "1", "decoys": "1", "q": "0.5"}])
def test_the_wasm_and_the_command_give_the_same_bytes(pkg, asked):
    sets = [a for k, v in asked.items() for a in ("--set", f"{k}={v}")]
    query = "&".join(f"{k}={v}" for k, v in asked.items())
    command = ["search", "peptides", str(RUN), "--fasta", str(FASTA), *sets]
    got = site(pkg, query)
    assert got.returncode == 0, got.stderr
    assert got.stdout.rstrip("\n") == cli(*command).rstrip("\n")
    assert json.loads(got.stdout)["matches"]
    for table in ("spectra", "peptides"):
        want = cli(*command, "--format", "csv", "--set", f"table={table}")
        assert site(pkg, query, table).stdout == want, table
        assert want.count("\n") > 100


def test_a_refusal_is_the_json_of_the_engine(pkg):
    r = site(pkg, "enzyme=nosuch")
    assert r.returncode == 1 and json.loads(r.stderr) == {"error_key": "err.request.badValue", "params": {"name": "enzyme", "value": "nosuch"}}
