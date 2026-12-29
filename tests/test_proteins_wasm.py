"""Label-free proteins in the site: the lazy .wasm `proteins` (crates/mzlab-proteins-wasm, run by mzlab/web/pepsearch-worker.js) gives the bytes of `mzlab-cli quant proteins`
on the two invented runs of tests/data/proteins: the answer, both tables, mzIdentML and mzTab. What was put in those runs (tests/proteins_data.py) comes out. The app is held to
the core by crates/mzlab-desktop/tests/parity_proteins.rs. The wasm leg must fail, not skip, in CI when its tools are missing (the canary below)."""
import json
import math
import subprocess
from pathlib import Path

import pytest
from cargo_util import cli_bin, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
RUNS = [ROOT / "tests" / "data" / "proteins" / f"{n}.mzML" for n in "ab"]
FASTA = ROOT / "tests" / "data" / "pepsearch" / "proteins.fasta"
ASKED = {"q": "0.05", "protq": "0.1"}
SETS = [a for k, v in ASKED.items() for a in ("--set", f"{k}={v}")]


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("proteins")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-proteins-wasm")))
    for file in RUNS:
        key = json.loads(cli("file", "index", "--cache", str(d / "cache"), str(file)))["files"][0]["key"]
        (d / "cache" / key).rename(d / f"{file.name}.mzidx")
    return d


def cli(*args):
    r = subprocess.run([str(cli_bin()), *args], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    return r.stdout


def site(d, query, what):
    runs = [f"{f.name}={d / f.name}.mzidx" for f in RUNS]
    return subprocess.run(["node", "tests/proteins_wasm_node.js", str(d / "pkg"), str(FASTA), query, what, *runs], cwd=ROOT, capture_output=True, encoding="utf-8")


def test_the_wasm_and_the_command_give_the_same_bytes(pkg):
    query = "&".join(f"{k}={v}" for k, v in ASKED.items())
    command = ["quant", "proteins", *map(str, RUNS), "--fasta", str(FASTA), *SETS]
    out = {e: pkg / f"out.{e}" for e in ("mzid", "mztab")}
    want = {"json": cli(*command, "--mzid", str(out["mzid"]), "--mztab", str(out["mztab"]))}
    want |= {e: p.read_text(encoding="utf-8") for e, p in out.items()}
    want |= {t: cli(*command, "--format", "csv", "--set", f"table={t}") for t in ("proteins", "ions")}
    for what, text in want.items():
        got = site(pkg, query, what)
        assert got.returncode == 0, got.stderr
        assert got.stdout.rstrip("\n") == text.rstrip("\n"), what
        assert text.count("\n") > 15 or what == "json"


def test_what_was_put_in_the_runs_comes_out():
    d = json.loads(cli("quant", "proteins", *map(str, RUNS), "--fasta", str(FASTA), *SETS))
    a, b = d["runs"]
    assert a["factor"] / b["factor"] == pytest.approx(1.5, rel=0.01)
    ratio = {p["accessions"][0]: p["abundance"] for p in d["proteins"]}
    assert len(ratio) == 16
    assert ratio.pop("INV05")[1] is None
    logs = {n: math.log2(y / x) for n, (x, y) in ratio.items()}
    assert logs.pop("INV03") == pytest.approx(2, abs=0.02)
    assert max(map(abs, logs.values())) < 0.15


def test_a_refusal_is_the_json_of_the_engine(pkg):
    r = site(pkg, "enzyme=nosuch", "json")
    assert r.returncode == 1 and json.loads(r.stderr) == {"error_key": "err.request.badValue", "params": {"name": "enzyme", "value": "nosuch"}}
