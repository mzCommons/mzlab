"""`mzlab-cli estimate --optimize` on synthetic Orbitrap-like files: six invented ions, noise below the measured floor, two QC files and an empty blank.
The measured minimum height comes from the noise and finds all ions but the weakest; a height twice as large finds fewer, and the answer says so with every trial and
its components."""
import json
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "tests"))
from cargo_util import cli_bin  # noqa: E402

IONS = [(200.1, 3.0, 0.08, 6e5), (250.2, 4.0, 0.08, 3e5), (300.3, 5.0, 0.08, 1.5e5), (350.4, 6.0, 0.08, 8e4), (410.5, 7.0, 0.08, 4e4), (450.6, 8.0, 0.08, 2e4)]
NAMES = ["a1", "a2", "a3", "qc1", "qc2", "blank"]


@pytest.fixture(scope="module")
def files(tmp_path_factory):
    np = pytest.importorskip("numpy")
    import dati_sintetici as ds
    d = tmp_path_factory.mktemp("opt")
    out = []
    for i, n in enumerate(NAMES):
        ds.hr_series(d / f"{n}.mzML", np.random.default_rng(10 + i), [(m, c, s, 0.0) for m, c, s, _ in IONS] if n == "blank" else IONS)
        out.append(str(d / f"{n}.mzML"))
    return out


def run(files, *args, code=0):
    p = subprocess.run([str(cli_bin()), "estimate", *files, "--optimize", *args], capture_output=True, text=True, encoding="utf-8")
    assert p.returncode == code, p.stderr
    return p


def test_every_trial_is_ranked_with_its_components_and_a_higher_height_loses(files):
    doc = json.loads(run(files, "--files", "5", "--json").stdout)
    assert doc["schema"] == "estimate-opt/1" and doc["done"] == doc["planned"] == len(doc["trials"]) == 1 + 11 + 2 + 2 and doc["stopped"] is False
    assert [t["rank"] for t in doc["trials"]] == list(range(1, len(doc["trials"]) + 1))
    scores = [t["score"] for t in doc["trials"]]
    assert scores == sorted(scores, reverse=True)
    assert {"rows_rel", "shape", "iso", "blank", "qc_cv"} <= set(doc["trials"][0]["components"])
    assert set(doc["weights"]) == {"rows", "shape", "iso", "blank", "cv"}
    best = doc["trials"][0]
    measured = next(t for t in doc["trials"] if t["label"] == "measured")
    assert best["params"]["min_height"] <= measured["params"]["min_height"] and best["rows"] == len(IONS) > measured["rows"] == len(IONS) - 1
    higher = next(t for t in doc["trials"] if t["label"] == "floor x1 min_height x2")
    assert higher["rows"] < measured["rows"] and higher["rank"] > measured["rank"]
    assert best["components"]["blank"] == 0 and doc["best"]["set"][1] == f"--set detect.min_height={best['params']['min_height']:g}"
    roles = {f["file"]: f["role"] for f in doc["subset"]["files"]}
    assert roles["blank.mzML"] == "blank" and roles["qc1.mzML"] == "qc" and len(roles) == 5


def test_the_same_files_give_the_same_bytes_and_the_weights_change_only_the_scores(files):
    a, b = run(files, "--files", "3", "--json").stdout, run(files, "--files", "3", "--json").stdout
    assert a == b
    flat = json.loads(run(files, "--files", "3", "--weights", "rows=0,shape=0,iso=0,blank=0,cv=0", "--json").stdout)
    assert {t["score"] for t in flat["trials"]} == {0}


def test_a_budget_stops_between_trials_with_exit_9_and_the_measured_trial_done(files):
    p = run(files, "--files", "3", "--budget", "0.01s", "--json", code=9)
    err = json.loads(p.stdout)
    assert err["schema"] == "error/1" and err["error_key"] == "err.cli.timeout"
    doc = err["report"]                      # the exit-9 envelope of the CLI carries the answer under `report`
    assert doc["stopped"] is True and 1 <= doc["done"] < doc["planned"] and doc["trials"][0] and "label" in doc["trials"][0]


@pytest.mark.parametrize("opt", [("--files", "0"), ("--budget", "5"), ("--weights", "speed=1")])
def test_a_bad_option_is_a_usage_error(files, opt):
    p = subprocess.run([str(cli_bin()), "estimate", *files, "--optimize", *opt], capture_output=True, text=True, encoding="utf-8")
    assert p.returncode == 2 and p.stdout == ""


def test_repeated_weights_match_one_list_in_cli_and_mcp(tmp_path):
    source = ROOT / "tests/data/groups/Air_t0_r1.mzML"
    sample = tmp_path / "sample.mzML"
    sample.write_bytes(source.read_bytes())
    expected = json.loads(run([str(sample)], "--weights", "shape=2,blank=0.5", "--json").stdout)
    assert expected["weights"]["shape"] == 2 and expected["weights"]["blank"] == 0.5
    for weights in (["shape=2", "blank=0.5"], ["blank=0.5", "shape=2"]):
        actual = json.loads(run([str(sample)], "--weights", weights[0], "--weights", weights[1], "--json").stdout)
        request = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
            "name": "estimate", "arguments": {"args": [sample.name], "flags": {"optimize": True, "weights": weights}}}}
        response = subprocess.run([str(cli_bin()), "mcp", "--root", str(tmp_path), "--share", "tables"],
                                  input=json.dumps(request) + "\n", capture_output=True, text=True, encoding="utf-8", check=True)
        result = json.loads(response.stdout)["result"]
        assert not result.get("isError")
        for report in (actual, json.loads(result["content"][0]["text"])):
            assert report["weights"] == expected["weights"]
            assert report["trials"] == expected["trials"]
    run([str(sample)], "--weights", "unknown=1", "--weights", "shape=2", code=2)
