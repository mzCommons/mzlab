"""`api/xic` with `smooth` of the engine .wasm (mzlab-wasm, through Node, the generic `route` the site calls) gives the same numbers, token for token, as
`mzlab-cli trace xic` (single ion, --smooth, a list, the wide CSV) on a public synthetic full-scan file. Skipped without cargo, wasm-bindgen or node."""
import json
import re
import subprocess
import sys
from pathlib import Path
from urllib.parse import quote

import numpy as np
import pytest
from cargo_util import build, build_example, cli, cli_argv, example, run, wasm_leg

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici as ds

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

ION, TOL = "241.3", "0.4"


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    d = tmp_path_factory.mktemp("xic")
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), "target/wasm32-unknown-unknown/release/mzlab_wasm.wasm")
    build("-p", "mzlab-cli")
    build_example("mzlab-core", "mzidx")
    ds.full_scan(d / "scan.mzML", 10.0, np.random.default_rng(7))
    ds.full_scan(d / "small.mzML", 10.0, np.random.default_rng(7), scale=1e-6)
    return d


def wasm_xic(work, mz, smooth, name="scan"):
    mzml = work / f"{name}.mzML"
    idx = work / f"{name}.mzidx"
    if not idx.exists():
        example("mzlab-core", "mzidx", str(mzml), str(idx))
    query = f"mz={mz}&tol={TOL}&level=1&smooth={smooth}"
    plan = [{"op": "idxopen", "slot": 0, "name": mzml.name}, {"op": "route", "slot": 0, "path": "/api/xic", "query": query}]
    (work / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    out = json.loads(run("node", str(ROOT / "tests" / "rotte_wasm_node.js"), str(work / "pkg"), str(idx), str(mzml), str(work / "plan.json")).stdout)
    assert "s" in out[1], out[1]
    return out[1]["s"]


def tokens(text, key):
    body = re.search(rf'"{key}":\[(.*?)\]', text).group(1)
    return body.split(",") if body else []


def cli_points(work, *args, name="scan"):
    doc = cli("trace", "xic", str(work / f"{name}.mzML"), "--da", TOL, *args).stdout
    return [m.groups() for m in re.finditer(r"\[([-0-9.e]+),([-0-9.e]+)\]", doc.split('"points":')[1])]


@pytest.mark.parametrize("smooth", [3, 5])
def test_wasm_route_and_cli_give_the_same_trace(work, smooth):
    got = wasm_xic(work, ION, smooth)
    want = cli_points(work, "--mz", ION, "--smooth", str(smooth))
    assert list(zip(tokens(got, "rt"), tokens(got, "y"))) == want
    assert len(want) > 10


def test_small_intensities_give_the_same_trace_scaled(work):
    """The same file x 1e-6: the page and the CLI write the same digits, and the trace is the one of the large values."""
    ion = "305.3"
    got = tokens(wasm_xic(work, ion, 3, "small"), "y")
    assert got == [y for _, y in cli_points(work, "--mz", ion, "--smooth", "3", name="small")]
    large = np.array(tokens(wasm_xic(work, ion, 3), "y"), float)
    np.testing.assert_allclose(np.array(got, float) * 1e6, large, atol=1e-5 * large.max())


def test_wasm_route_and_cli_give_the_same_wide_csv(work):
    ions = ["241.3", "300"]
    csv = cli("trace", "xic", str(work / "scan.mzML"), "--da", TOL, "--mz", ",".join(ions), "--smooth", "5", "--format", "csv").stdout.splitlines()
    assert csv[0] == "rt_min,xic:241.3,xic:300"
    rows = [r.split(",") for r in csv[1:]]
    for col, mz in enumerate(ions, 1):
        got = wasm_xic(work, mz, 5)
        assert [(r[0], r[col]) for r in rows] == list(zip(tokens(got, "rt"), tokens(got, "y")))


def wasm_sweep(work, spec, smooth):
    mzml = work / "scan.mzML"
    idx = work / "scan.mzidx"
    if not idx.exists():
        example("mzlab-core", "mzidx", str(mzml), str(idx))
    query = f"sweep={spec}&tol={TOL}&level=1&smooth={smooth}"
    plan = [{"op": "idxopen", "slot": 0, "name": mzml.name}, {"op": "route", "slot": 0, "path": "/api/xic", "query": query}]
    (work / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    out = json.loads(run("node", str(ROOT / "tests" / "rotte_wasm_node.js"), str(work / "pkg"), str(idx), str(mzml), str(work / "plan.json")).stdout)
    assert "s" in out[1], out[1]
    return out[1]["s"]


def test_wasm_sweep_route_and_cli_give_the_same_wide_csv(work):
    spec = "240:243:1"
    csv = cli("trace", "xic", str(work / "scan.mzML"), "--da", TOL, "--sweep", spec, "--smooth", "5", "--format", "csv").stdout.splitlines()
    assert csv[0] == "rt_min,xic:240,xic:241,xic:242,xic:243"
    rows = [r.split(",") for r in csv[1:]]
    got = wasm_sweep(work, spec, 5)
    assert got.startswith('{"schema":"trace-set/1","n_traces":4,')
    members = got.split('{"id":')[1:]
    assert len(members) == 4
    for col, m in enumerate(members, 1):
        assert [(r[0], r[col]) for r in rows] == list(zip(tokens(m, "rt"), tokens(m, "y")))
    # and the sweep is the list: the CLI with the expanded --mz gives the same table
    assert cli("trace", "xic", str(work / "scan.mzML"), "--da", TOL, "--mz", "240,241,242,243", "--smooth", "5", "--format", "csv").stdout.splitlines() == csv


def wasm_route(work, path, query, name="scan", pol=0):
    mzml = work / f"{name}.mzML"
    idx = work / f"{name}.mzidx"
    if not idx.exists():
        example("mzlab-core", "mzidx", str(mzml), str(idx))
    plan = [{"op": "idxopen", "slot": 0, "name": mzml.name, "pol": pol}, {"op": "route", "slot": 0, "path": path, "query": query}]
    (work / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    out = json.loads(run("node", str(ROOT / "tests" / "rotte_wasm_node.js"), str(work / "pkg"), str(idx), str(mzml), str(work / "plan.json")).stdout)
    assert "s" in out[1], out[1]
    return out[1]["s"]


def evidence(text):
    """The `"mz_offset":{...}` object of an output (no nested braces)."""
    return re.search(r'"mz_offset":(\{[^{}]*\})', text).group(1)


@pytest.mark.parametrize("spec", ["0.24", "-0.31", "auto:229.1", "auto:229.1@7.0"])
def test_wasm_mzoff_route_and_cli_give_the_same_trace_and_evidence(work, spec):
    ion = "229.1"
    got = wasm_route(work, "/api/xic", f"mz={ion}&tol={TOL}&level=1&mzoff={spec}")
    doc = cli("trace", "xic", str(work / "scan.mzML"), "--da", TOL, "--mz", ion, "--mz-offset", spec).stdout
    want = [m.groups() for m in re.finditer(r"\[([-0-9.e]+),([-0-9.e]+)\]", doc.split('"points":')[1])]
    assert list(zip(tokens(got, "rt"), tokens(got, "y"))) == want
    assert evidence(got) == evidence(doc)
    assert re.search(r'"mz_offset_da":(-?[0-9.]+)', got).group(1) == re.search(r'"mz_offset_da":(-?[0-9.]+)', doc).group(1)


def test_wasm_mzcal_route_is_the_evidence_of_the_cli_estimate(work):
    got = wasm_route(work, "/api/mzcal", "mz=229.1&rt=7.0")
    plan = cli("trace", "xic", str(work / "scan.mzML"), "--da", TOL, "--mz", "229.1", "--mz-offset", "auto:229.1@7.0", "--dry-run").stdout
    assert evidence(got) == evidence(plan)
    assert got == "{" + re.search(r'("mz_offset_da":.*?"mz_offset":\{[^{}]*\})', plan).group(1) + "}"


@pytest.mark.parametrize("pol,ion", [(1, "364.4"), (-1, "362.4")])
def test_wasm_and_cli_read_a_per_polarity_offset_with_the_side_of_the_polarity(work, pol, ion):
    """`+:A,-:B` on a file whose positive and negative scans alternate: the side of the polarity asked is measured and named the same way by the
    .wasm (`mzoff=` with the slot's polarity) and by `trace xic --polarity`; with no polarity both refuse it with `err.mz.offset.polarity`."""
    mixed = work / "mixed.mzML"
    if not mixed.exists():
        ds.mixed_polarity(mixed, np.random.default_rng(3))
    spec = "+:auto:364.4,-:auto:362.4"
    q = f"mz={ion}&tol={TOL}&level=1&mzoff={quote(spec)}"   # a bare + of a query is a space
    got = wasm_route(work, "/api/xic", q, name="mixed", pol=pol)
    sign = "+" if pol > 0 else "-"
    doc = cli("trace", "xic", str(mixed), "--da", TOL, "--mz", ion, "--polarity", sign, "--mz-offset", spec).stdout
    want = [m.groups() for m in re.finditer(r"\[([-0-9.e]+),([-0-9.e]+)\]", doc.split('"points":')[1])]
    assert list(zip(tokens(got, "rt"), tokens(got, "y"))) == want and len(want) > 10
    assert evidence(got) == evidence(doc)
    assert evidence(doc).endswith(f'"polarity":"{sign}","polarity_from":"asked"}}')
    assert re.search(r'"mz_offset_da":(-?[0-9.]+)', got).group(1) == re.search(r'"mz_offset_da":(-?[0-9.]+)', doc).group(1)
    plan = [{"op": "idxopen", "slot": 0, "name": mixed.name}, {"op": "route", "slot": 0, "path": "/api/xic", "query": q}]
    (work / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    out = json.loads(run("node", str(ROOT / "tests" / "rotte_wasm_node.js"), str(work / "pkg"), str(work / "mixed.mzidx"), str(mixed), str(work / "plan.json")).stdout)
    assert "err.mz.offset.polarity" in json.dumps(out[1]), out[1]
    refused = subprocess.run(cli_argv("trace", "xic", str(mixed), "--da", TOL, "--mz", ion, "--mz-offset", spec), capture_output=True, text=True)
    assert refused.returncode == 2 and "err.mz.offset.polarity" in refused.stderr
