"""Protein amounts in the site, without a label and with TMT and SILAC: the lazy .wasm `proteins` (crates/mzlab-proteins-wasm, run by mzlab/web/pepsearch-worker.js) gives the bytes of `mzlab-cli quant proteins`
on the invented runs of tests/data/proteins: the answer, both tables, mzIdentML and mzTab. What was put in those runs (tests/proteins_data.py) comes out. The app is held to
the core by crates/mzlab-desktop/tests/parity_proteins.rs. The wasm leg must fail, not skip, in CI when its tools are missing (the canary below)."""
import json
import math
import subprocess
from pathlib import Path
from urllib.parse import urlencode

import jsonschema
import pytest
from cargo_util import cli_bin, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
RUNS = [ROOT / "tests" / "data" / "proteins" / f"{n}.mzML" for n in "ab"]
TMT, SILAC = (ROOT / "tests" / "data" / "proteins" / f"{n}.mzML" for n in ("tmt", "silac"))
FASTA = ROOT / "tests" / "data" / "pepsearch" / "proteins.fasta"
ASKED = {"q": "0.05", "protq": "0.1"}
SETS = [a for k, v in ASKED.items() for a in ("--set", f"{k}={v}")]
DESIGN = "channel,sample,role\n126,base,bridge\n127,two,\n128,four,\n129,same,\n130,half,\n131,,blank\n"
LOT = "channel,-1,+1\n126,0,1\n127,2,1\n128,2,1\n129,2,1\n130,2,1\n131,2,0\n"


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("proteins")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-proteins-wasm")))
    for file in [*RUNS, TMT, SILAC]:
        key = json.loads(cli("file", "index", "--cache", str(d / "cache"), str(file)))["files"][0]["key"]
        (d / "cache" / key).rename(d / f"{file.name}.mzidx")
    return d


def cli(*args):
    r = subprocess.run([str(cli_bin()), *args], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    return r.stdout


def site(d, query, what, files=RUNS):
    runs = [f"{f.name}={d / f.name}.mzidx" for f in files]
    return subprocess.run(["node", "tests/proteins_wasm_node.js", str(d / "pkg"), str(FASTA), query, what, *runs], cwd=ROOT, capture_output=True, encoding="utf-8")


def same_bytes(d, files, query, options):
    command = ["quant", "proteins", *map(str, files), "--fasta", str(FASTA), *SETS, *options]
    out = {e: d / f"out.{e}" for e in ("mzid", "mztab")}
    want = {"json": cli(*command, "--mzid", str(out["mzid"]), "--mztab", str(out["mztab"]))}
    want |= {e: p.read_text(encoding="utf-8") for e, p in out.items()}
    want |= {t: cli(*command, "--format", "csv", "--set", f"table={t}") for t in ("proteins", "ions")}
    jsonschema.validate(json.loads(want["json"]), json.loads((ROOT / "docs" / "schemi" / "protein-quant-1.json").read_text(encoding="utf-8")))
    for what, text in want.items():
        got = site(d, urlencode({**ASKED, **query}), what, files)
        assert got.returncode == 0, got.stderr
        assert got.stdout.rstrip("\n") == text.rstrip("\n"), what
        assert text.count("\n") > 15 or what == "json"


def test_the_wasm_and_the_command_give_the_same_bytes(pkg):
    same_bytes(pkg, RUNS, {}, [])


def test_the_same_with_reporters_a_design_and_a_lot(pkg):
    (pkg / "design.csv").write_text(DESIGN, encoding="utf-8")
    (pkg / "lot.csv").write_text(LOT, encoding="utf-8")
    query = {"label": "tmt6", "design": DESIGN, "impurities": LOT, "purity": "0.6"}
    same_bytes(pkg, [TMT], query, ["--label", "tmt6", "--design", str(pkg / "design.csv"), "--impurities", str(pkg / "lot.csv"), "--set", "purity=0.6"])


def test_the_same_with_silac_pairs(pkg):
    same_bytes(pkg, [SILAC], {"label": "silac:K8+R10", "reference": "INV0"}, ["--label", "silac:K8+R10", "--set", "reference=INV0"])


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


def test_the_amounts_of_the_channels_come_out(tmp_path):
    design = tmp_path / "design.csv"
    design.write_text(DESIGN, encoding="utf-8")
    d = json.loads(cli("quant", "proteins", str(TMT), "--fasta", str(FASTA), *SETS, "--label", "tmt6", "--design", str(design), "--set", "normalize=none"))
    found = {p["accessions"][0]: p["abundance"] for p in d["proteins"]}
    assert [s["name"] for s in d["samples"]] == ["base", "two", "four", "same", "half", "blank"] and len(found) == 16
    for name, v in found.items():
        want = [1, 2, 4, 1, 0.5] if name == "INV03" else [1] * 5
        assert [x / v[0] for x in v[:5]] == pytest.approx(want, rel=0.01), name
        assert v[5] is None


def test_the_amounts_of_the_pairs_come_out():
    d = json.loads(cli("quant", "proteins", str(SILAC), "--fasta", str(FASTA), *SETS, "--label", "silac:K8+R10", "--set", "normalize=none"))
    found = {p["accessions"][0]: p["abundance"] for p in d["proteins"]}
    assert found.pop("INV05")[1] is None
    ratio = {n: heavy / light for n, (light, heavy) in found.items()}
    assert ratio.pop("INV03") == pytest.approx(3, rel=0.03)
    assert list(ratio.values()) == pytest.approx([0.5] * 14, rel=0.06)


def test_a_refusal_is_the_json_of_the_engine(pkg):
    r = site(pkg, "enzyme=nosuch", "json")
    assert r.returncode == 1 and json.loads(r.stderr) == {"error_key": "err.request.badValue", "params": {"name": "enzyme", "value": "nosuch"}}
