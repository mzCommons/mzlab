"""The Flow package (`flowpkg/1`) and the long CSV in the browser: `flow_package` of the flowtab .wasm (through Node) gives the bytes of the native example `flow_package`, the engine function
the app calls (`crates/mzlab-desktop/tests/flow_package.rs`), and Python's `zipfile` opens the package with every member as it went in. Invented values only.
Skipped without cargo, wasm-bindgen or node on a local machine; in CI it fails instead."""
import csv
import hashlib
import io
import json
import struct
import zipfile
from pathlib import Path

import pytest
from cargo_util import CI, build, example_argv, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

PLAN = json.dumps({"format": "mzflow/2", "inputs": [], "steps": []}).encode()
PROV = json.dumps({"schema": "prov/1", "plan_sha256": hashlib.sha256(PLAN).hexdigest(),
                   "entity": {"file:a.mzML": {"sha256": "aa", "bytes": 10, "type": "mzml"}, "file:s.json": {"sha256": "cc", "type": "samples"}}}).encode()
CELL = {"state": "absent", "area": None, "height": None, "apex": None, "width": None, "snr": None}
ATTRIB = json.dumps({
    "schema": "attrib/1", "files": [{"file": "a.mzML", "file_uid": "f1"}, {"file": "a.mzML", "file_uid": "f2"}],
    "rows": [{"id": 1, "row_uid": "r1", "level": "L2", "name": "=1+1, \"µ\"", "alternatives": ["Beta"], "mz": 200.125, "rt": 5.25, "adduct": "[M+H]+"}],
    "measures": [{"id": 1, "cells": [{**CELL, "state": "detected", "area": 0, "height": 1.5e6}, CELL]}],
    "keys": {"rows": [{"id": 1, "row_uid": "r1"}]},
    "decisions": {"schema": "attrib-decisions/1", "decisions": [{"row_uid": "r1", "proposed": "L2", "before": "L2", "level": "L3", "reason": "a, b\nc", "date": "2026-12-21", "actor": "user", "evidence": "e1"}]},
}).encode()
SAMPLE = {"blank_kind": None, "compound": "", "concentration": None, "concentration_unit": None, "istd": False, "kind": "sample", "note": "", "replicate": 1, "series": "",
          "sha256": "00" * 32, "time": None, "time_confirmed": False, "time_min": None, "time_unit": "min"}
HITS = json.dumps({"format": "candidates/1", "hits": [{"query": "1", "program": "SIRIUS", "name": "Gamma"}], "report": []}).encode()
MEMBERS = {"plan.json": PLAN, "prov.json": PROV, "tables/ali.mzfeat": bytes(range(256)), "attrib/ali.json": ATTRIB, "hits/ali.json": HITS}


def packed(files):
    return b"".join(struct.pack("<HI", len(n.encode()), len(b)) + n.encode() + b for n, b in files.items())


@pytest.fixture(scope="module")
def ask(tmp_path_factory):
    """`ask(op, params, body)`: the bytes of the .wasm, which must be those of the native engine."""
    d = tmp_path_factory.mktemp("flowpkg")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_tab")))

    def both(op, params, body, *tables):
        import subprocess
        (d / "body").write_bytes(body)
        run("node", str(ROOT / "tests" / "flow_package_node.js"), str(d / "pkg"), op, json.dumps(params), str(d / "body"), str(d / "out"), *map(str, tables))
        native = subprocess.run(example_argv("mzlab-ops", "flow_package", op, json.dumps(params), str(d / "body"), features="table"), cwd=ROOT, capture_output=True, check=True).stdout
        got = (d / "out").read_bytes()
        assert got == native
        return got
    return both


def test_the_package_goes_out_and_back(ask):
    pkg = ask("write", {}, packed(MEMBERS))
    with zipfile.ZipFile(io.BytesIO(pkg)) as z:
        assert z.testzip() is None
        assert {n: z.read(n) for n in z.namelist() if n != "manifest.json"} == MEMBERS
        listed = {f["path"]: f["sha256"] for f in json.loads(z.read("manifest.json"))["files"]}
    assert listed == {n: hashlib.sha256(b).hexdigest() for n, b in MEMBERS.items()}
    assert ask("write", {}, ask("read", {}, pkg)) == pkg
    for have, traces in [([], "none"), (["aa"], "all")]:
        info = json.loads(ask("info", {"have": have}, pkg))
        assert (info["traces"], info["decisions"], len(info["inputs"])) == (traces, 1, 2)


def test_a_deflated_package_opens_as_the_stored_one(ask):
    """The kind of the members is checked, not the size of the file: zlib-ng (Python 3.14 on Windows) can pack a small package larger than the engine does."""
    pkg = ask("write", {}, packed(MEMBERS))

    def again(kind):
        out = io.BytesIO()
        with zipfile.ZipFile(io.BytesIO(pkg)) as z, zipfile.ZipFile(out, "w", kind) as o:
            for n in z.namelist():
                o.writestr(n, z.read(n))
        with zipfile.ZipFile(out) as z:
            assert {i.compress_type for i in z.infolist()} == {kind}
        return out.getvalue()
    stored, deflated = again(zipfile.ZIP_STORED), again(zipfile.ZIP_DEFLATED)
    for op, params in [("read", {}), ("info", {"have": ["aa"]})]:
        assert ask(op, params, deflated) == ask(op, params, stored) == ask(op, params, pkg)


@pytest.mark.parametrize("tab", [False, True])
def test_the_long_files_read_back_with_a_csv_reader(ask, tab):
    def rows(kind):
        text = ask("long", {"kind": kind, "tab": tab}, ATTRIB).decode("utf-8")
        return list(csv.DictReader(io.StringIO(text, newline=""), delimiter="\t" if tab else ","))
    wide = rows("areas")[0]
    assert (wide["a.mzML [f1] area_counts_s"], wide["a.mzML [f2] area_counts_s"], wide["name"]) == ("0", "", "'=1+1, \"µ\"")
    assert [(c["file_uid"], c["state"], c["height_counts"]) for c in rows("cells")] == [("f1", "detected", "1500000"), ("f2", "absent", "")]
    assert [c["name"] for c in rows("candidates")] == ["'=1+1, \"µ\"", "Beta"]
    assert (rows("decisions")[0]["decided"], rows("decisions")[0]["reason"]) == ("L3", "a, b\nc")
    assert rows("fbmn") == [{"row ID": "1", "FEATURE_ID": "1", "SCANS": "1", "row_uid": "r1"}]


def test_a_run_folder_is_saved_with_the_attribution_table_of_the_other_wasm(ask, tmp_path):
    """`flow_package_save` asks the `table` .wasm for the attribution (worker-flow-package.js): the package is the one the native engine writes, and gives the files back."""
    if not CI:
        pytest.importorskip("numpy")      # tools/feat_mirato.py
    run("python3", "tools/feat_mirato.py", "--seed", "2", "--profile", "piccolo", "--scale", "1.0", "--out", str(tmp_path / "ser"))
    build("-p", "mzlab-feat-wasm", "--example", "native")
    idx, series = sorted(str(p) for p in (tmp_path / "ser").glob("*.mzidx")), tmp_path / "series"
    series.mkdir()
    run("target/release/examples/native", str(series), *idx)
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(tmp_path / "table"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-table-wasm")))
    table, samples = (series / "series.mzfeat").read_bytes(), json.dumps({"schema": "samples/1", "columns": [], "samples": [{**SAMPLE, "file": Path(i).stem + ".mzML", "injection_order": n + 1} for n, i in enumerate(idx)]}).encode()
    prov = json.dumps({"schema": "prov/1", "plan_sha256": hashlib.sha256(PLAN).hexdigest(), "entity": {
        "ali.table": {"label": "ali.mzfeat", "type": "table", "sha256": hashlib.sha256(table).hexdigest()},
        "file:samples.json": {"label": "samples.json", "type": "samples", "sha256": hashlib.sha256(samples).hexdigest()}}}).encode()
    folder = {"plan.json": PLAN, "prov.json": prov, "../samples.json": samples, "ali.mzfeat": table}
    pkg = ask("save", {}, packed(folder), tmp_path / "table")
    with zipfile.ZipFile(io.BytesIO(pkg)) as z:
        assert (z.read("tables/ali.mzfeat"), z.read("samples.json")) == (table, samples)
        doc = json.loads(z.read("attrib/ali.json"))
    assert doc["schema"] == "attrib/1" and doc["rows"] and json.loads(ask("info", {}, pkg))["shown"] == "attrib/ali.json"
