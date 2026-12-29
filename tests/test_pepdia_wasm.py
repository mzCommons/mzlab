"""Peptides of DIA runs in the site: the lazy .wasm `pepdia` (crates/mzlab-pepdia-wasm, run by mzlab/web/pepsearch-worker.js) gives the bytes of `mzlab-cli quant dia` on the two
invented runs of tests/data/pepdia, with the library and with the FASTA file: the answer and the four tables. What was put in those runs (tests/pepdia_data.py) comes out. The app is
held to the core by crates/mzlab-desktop/tests/parity_pepdia.rs. The wasm leg must fail, not skip, in CI when its tools are missing (the canary below)."""
import json
import math
import statistics
import subprocess
from pathlib import Path

import pytest
from cargo_util import cli_bin, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
DATA = ROOT / "tests" / "data" / "pepdia"
RUNS = [DATA / f"run_{n}.mzML" for n in "ab"]
LIBRARY, FASTA = DATA / "library.tsv", DATA / "proteins.fasta"


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("pepdia")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-pepdia-wasm")))
    for file in RUNS:
        key = json.loads(cli("file", "index", "--cache", str(d / "cache"), str(file)))["files"][0]["key"]
        (d / "cache" / key).rename(d / f"{file.name}.mzidx")
    return d


def cli(*args):
    r = subprocess.run([str(cli_bin()), *args], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    return r.stdout


def site(d, known, query, what):
    runs = [f"{f.name}={d / f.name}.mzidx" for f in RUNS]
    return subprocess.run(["node", "tests/pepdia_wasm_node.js", str(d / "pkg"), str(known), query, what, *runs], cwd=ROOT, capture_output=True, encoding="utf-8")


@pytest.mark.parametrize("known,flag,query", [(LIBRARY, "--library", {"q": "0.05", "protq": "0.05"}), (FASTA, "--fasta", {"variable": "none", "missed": "0", "protq": "0.05"})])
def test_the_wasm_and_the_command_give_the_same_bytes(pkg, known, flag, query):
    command = ["quant", "dia", *map(str, RUNS), flag, str(known), *(a for k, v in query.items() for a in ("--set", f"{k}={v}"))]
    want = {"json": cli(*command)} | {t: cli(*command, "--format", "csv", "--set", f"table={t}") for t in ("precursors", "proteins", "runs", "library")}
    for what, text in want.items():
        got = site(pkg, known, "&".join(f"{k}={v}" for k, v in query.items()), what)
        assert got.returncode == 0, got.stderr
        assert got.stdout.rstrip("\n") == text.rstrip("\n"), what
        assert text.count("\n") > (20 if what == "proteins" else 200) or what == "json"


def test_what_was_put_in_the_runs_comes_out():
    there = {p["sequence"] for p in json.loads((DATA / "truth.json").read_text(encoding="utf-8"))}
    half = {f"INV{n:02d}" for n in range(1, 21)}
    d = json.loads(cli("quant", "dia", *map(str, RUNS), "--library", str(LIBRARY)))
    found = {p["sequence"]: p for p in d["precursors"]}
    assert len(there & set(found)) >= 0.9 * len(there) and len(set(found) - there) <= 0.03 * len(found)
    ratios = {True: [], False: []}
    for p in found.values():
        a, b = (r and r["quantity"] for r in p["runs"])
        if a and b and p["sequence"] in there:
            ratios[p["proteins"][0] in half].append(b / a)
    assert statistics.median(ratios[True]) == pytest.approx(0.5, abs=0.03)
    assert statistics.median(ratios[False]) == pytest.approx(1, abs=0.05)


def test_the_proteins_have_the_amounts_put_in():
    d = json.loads(cli("quant", "dia", *map(str, RUNS), "--library", str(LIBRARY), "--set", "protq=0.05", "--set", "normalize=none"))
    logs = {p["accessions"][0]: math.log2(p["abundance"][1] / p["abundance"][0]) for p in d["proteins"] if all(p["abundance"])}
    assert len(logs) >= 30
    half = [v for n, v in logs.items() if n <= "INV20"]
    same = [v for n, v in logs.items() if n > "INV20"]
    assert statistics.median(half) == pytest.approx(-1, abs=0.05) and statistics.median(same) == pytest.approx(0, abs=0.05)
    assert max(abs(v + 1) for v in half) < 0.5 and max(map(abs, same)) < 0.5


def test_a_refusal_is_the_json_of_the_engine(pkg):
    r = site(pkg, LIBRARY, "enzyme=trypsin", "json")
    assert r.returncode == 1 and json.loads(r.stderr) == {"error_key": "err.request.badValue", "params": {"name": "enzyme", "value": "trypsin"}}
