"""`mzlab-cli flow report` on a real run of a synthetic plan (files of tools/dati_sintetici.py, never lab data): the `run-report/2` text validates against
docs/schemi/run-report-2.json, comes out with the same bytes twice, carries the `report/2` of the table, and the SHA-256 of an input follows its bytes."""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

import numpy as np
import pytest
from cargo_util import cli_bin
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici  # noqa: E402

SCHEMA = json.loads((ROOT / "docs/schemi/run-report-2.json").read_text())
FLOWRUN = json.loads((ROOT / "docs/schemi/flowrun-1.json").read_text())
PLAN = {
    "format": "mzflow/2",
    "inputs": [{"name": f"{n}.mzML", "type": "mzml"} for n in "ab"],
    "steps": [{"id": "t", "step": "features.table@1", "in": {"source": [f"file:{n}.mzML" for n in "ab"]}, "params": {"polarity": 1}}],
}


def run(folder, tmp, seed):
    folder.mkdir()
    rng = np.random.default_rng(seed)
    for n, t in (("a", 0), ("b", 15)):
        dati_sintetici.full_scan(folder / f"{n}.mzML", t, rng)
    (folder / "plan.json").write_text(json.dumps(PLAN))
    work = tmp / (folder.name + "_work")
    work.mkdir()
    r = subprocess.run([str(cli_bin()), "flow", "run", str(folder / "plan.json"), "--out", str(work), "--workers", "1"], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr[-2000:]
    # the report/2 beside prov.json is included as it is
    (work / "report.json").write_text('{"schema":"report/2","rows":3}\n')
    cli = [str(cli_bin()), "flow", "report", str(work)]
    a = subprocess.run(cli, capture_output=True, text=True)
    assert a.returncode == 0, a.stderr[-2000:]
    return a.stdout, subprocess.run(cli, capture_output=True, text=True).stdout, (work / "plan.json").read_bytes()


@pytest.fixture(scope="module")
def corsa(tmp_path_factory):
    tmp = tmp_path_factory.mktemp("corsa")
    return run(tmp / "one", tmp, 7), run(tmp / "two", tmp, 8)


def test_validates_and_is_stable(corsa):
    first, again, _ = corsa[0]
    assert first == again
    c = json.loads(first)
    assert not list(Draft202012Validator(SCHEMA).iter_errors(c))
    assert c["steps"][0]["status"] == "ok" and [f["name"] for f in c["inputs"]] == ["a.mzML", "b.mzML"]


def test_includes_the_table_report(corsa):
    assert json.loads(corsa[0][0])["report"] == {"schema": "report/2", "rows": 3}


def test_an_input_that_changes_changes_its_sha256(corsa):
    one, two = (json.loads(c[0]) for c in corsa)
    assert one["inputs"][0]["sha256"] != two["inputs"][0]["sha256"]
    # the plan as run names the bytes it read, so its hash follows them too; without those fields the two plans are the same plan
    plans = [c[2] for c in corsa]
    assert [one["plan_sha256"], two["plan_sha256"]] == [hashlib.sha256(p).hexdigest() for p in plans]
    assert one["plan_sha256"] != two["plan_sha256"]
    bare = [json.loads(p) for p in plans]
    for p in bare:
        for i in p["inputs"]:
            assert i.pop("sha256") and i.pop("bytes") > 0
    assert bare[0] == bare[1]


def test_old_and_new_engine_both_validate():
    """The build keys of `engine` are optional: a report written before them is still valid, and one with all of them too."""
    old = {"schema": "run-report/2", "engine": {"name": "mzLab", "version": "1.0.0", "commit": "abc1234", "platform": "native"},
           "inputs": [], "lists": [], "steps": [], "total_ms": 0, "levels": {"files": 0, "rows": 0, "auto": {}, "other": {}}}
    sha = "a" * 64
    new = json.loads(json.dumps(old))
    new["engine"].update(commit="0123456789abcdef0123456789abcdef01234567", target="x86_64-linux", rustc="rustc 1.97.0", cargo_lock_sha256=sha, modules={"mzlab-cli": sha})
    bad = json.loads(json.dumps(new))
    bad["engine"]["modules"] = {"mzlab-cli": "not-a-hash"}
    v = Draft202012Validator(SCHEMA)
    assert not list(v.iter_errors(old)) and not list(v.iter_errors(new))
    assert list(v.iter_errors(bad))


ROOTS = ["s_t000", "s_t010", "s_t030"]
TALL = 300.1234
LOBES_PLAN = {
    "format": "mzflow/2",
    "inputs": [{"name": r + ".mzML", "type": "raw"} for r in ROOTS],
    "steps": [
        {"id": "idx", "step": "index.mzidx@1", "in": {"source": [f"file:{r}.mzML" for r in ROOTS]}},
        {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
        {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
    ],
}


def lobes_series(path, k):
    """80 FTMS scans: a tall ion, a weak co-eluter 100 ppm away with the same apex, a second ion alone (invented values)."""
    from dati_sintetici import _spec, _write

    specs = []
    for i in range(80):
        rt = 1.0 + 0.02 * i
        c = 1.8 + 0.01 * k
        g = lambda x: np.exp(-0.5 * ((rt - x) / 0.08) ** 2)  # noqa: E731
        mz = np.array([150.0, TALL, TALL * (1 + 100e-6), 512.2468])
        it = np.maximum([50.0, 2e8 * g(c), 2e6 * g(c), 5e6 * g(c + 0.3)], 50.0)
        specs.append(_spec(i, rt, mz, it, filt="FTMS + c ESI Full ms [100.0000-1000.0000]"))
    _write(path, specs, [])


@pytest.fixture(scope="module")
def lobes_run(tmp_path_factory):
    tmp = tmp_path_factory.mktemp("lobes")
    data = tmp / "data"
    data.mkdir()
    for k, r in enumerate(ROOTS):
        lobes_series(data / (r + ".mzML"), k)
    (tmp / "plan.json").write_text(json.dumps(LOBES_PLAN))
    out = tmp / "out"
    cli = str(cli_bin())
    done = subprocess.run([cli, "flow", "run", str(tmp / "plan.json"), "--in", str(data), "--out", str(out), "--json"], capture_output=True, text=True)
    assert done.returncode == 0, done.stderr[-2000:]
    rep = subprocess.run([cli, "flow", "report", str(out)], capture_output=True, text=True)
    assert rep.returncode == 0, rep.stderr[-2000:]
    return json.loads(done.stdout), json.loads(rep.stdout)


def test_a_run_with_side_lobes_validates_in_both_schemas(lobes_run):
    run_json, report = lobes_run
    ali = next(s for s in report["steps"] if s["instance"] == "ali")
    assert ali["files"][""]["side_lobes_dropped"] == [1, 1, 1]
    assert not list(Draft202012Validator(SCHEMA).iter_errors(report))
    assert not list(Draft202012Validator(FLOWRUN).iter_errors(run_json))


def test_a_partial_vendor_read_validates_and_a_wrong_shape_does_not(lobes_run):
    """The note of a cut file is `{declared, read, cause}` (`Losses::note`); here it is put into the record by hand, since a cut vendor file needs a vendor writer."""
    _, report = lobes_run
    doc = json.loads(json.dumps(report))
    idx = next(s for s in doc["steps"] if s["instance"] == "idx")
    idx["files"] = {"c.wiff@1": {"declared": 900, "read": 600, "cause": "warn.file.truncated"}}
    v = Draft202012Validator(SCHEMA)
    assert not list(v.iter_errors(doc))
    idx["files"]["c.wiff@1"]["traces"] = 2
    assert not list(v.iter_errors(doc))
    idx["files"] = {"c.wiff@1": {"spectrum_type": "centroid"}}
    assert not list(v.iter_errors(doc))
    note = {"method": "loess", "state": "off", "anchors": 0, "files": 2, "active_files": 2, "per_file": [0, 0]}
    idx["files"] = {"": {"rt_warp": note}}
    assert not list(v.iter_errors(doc))
    idx["files"] = {"": {"side_lobes_dropped": [1, 1], "rt_warp": note}}
    assert not list(v.iter_errors(doc))
    for bad in ({**note, "state": "maybe"}, {"state": "off"}):
        idx["files"] = {"": {"rt_warp": bad}}
        assert list(v.iter_errors(doc))
        idx["files"] = {"": {"side_lobes_dropped": [1, 1], "rt_warp": bad}}
        assert list(v.iter_errors(doc)), "the shape is checked beside the side lobes too"
    idx["files"] = {"c.wiff@1": {"declared": 900, "read": "all"}}
    assert list(v.iter_errors(doc))
    idx["files"] = {"": {"side_lobes_dropped": [1, "x"]}}
    assert list(v.iter_errors(doc))
