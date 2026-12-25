"""`why-missing/1` (FLOW-WHY-MISSING, #7936): the same text from `flow_why` of the hr .wasm (through Node, as the page calls it), the native example `native` plus
`mzlab-cli flow missing`, and the CLI over a run folder that kept the table and the `.mzidx` of every file. The series is the synthetic one of tools/feat_mirato.py.
Skipped on a machine without cargo, wasm-bindgen, node or numpy; in CI it fails instead."""
import json
from pathlib import Path

import pytest
from cargo_util import CI, build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
HR = ("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "detect,proofs,finder_edge,flow_ms2")


def samples_json(idx):
    rows = [{"blank_kind": None, "compound": "", "concentration": None, "concentration_unit": None, "file": Path(p).stem + ".mzML", "injection_order": i + 1, "istd": False,
             "kind": "sample", "note": "", "replicate": 1, "series": "", "sha256": "00" * 32, "time": None, "time_confirmed": False, "time_min": None, "time_unit": "min"} for i, p in enumerate(idx)]
    return json.dumps({"schema": "samples/1", "samples": rows})


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    try:
        import numpy  # noqa: F401  (tools/feat_mirato.py needs it)
    except ImportError:
        if CI:
            raise
        pytest.skip("numpy not available")
    root = tmp_path_factory.mktemp("why")
    run("python3", "tools/feat_mirato.py", "--seed", "2", "--profile", "piccolo", "--scale", "1.0", "--out", str(root / "ser"))
    idx = sorted(str(p) for p in (root / "ser").glob("*.mzidx"))
    build("-p", "mzlab-feat-wasm", "--example", "native")
    series = root / "series"
    series.mkdir()
    run("target/release/examples/native", str(series), *idx)
    (root / "samples.json").write_text(samples_json(idx))
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(root / "pkg"), str(wasm_module(*HR)))
    folder = root / "run"
    folder.mkdir()
    (folder / "series.mzfeat").write_bytes((series / "series.mzfeat").read_bytes())
    for f in idx:
        (folder / Path(f).name).write_bytes(Path(f).read_bytes())
    return root, idx, folder


def wasm(root, idx, request, dets=()):
    return run("node", str(ROOT / "tests/flow_why_node.js"), str(root / "pkg"), str(root / "series/series.mzfeat"), str(root / "samples.json"), json.dumps(request), *idx, "--", *dets).stdout


def test_an_ion_with_no_signal_is_the_same_text_from_the_wasm_and_the_cli(built):
    root, idx, folder = built
    got = wasm(root, idx, {"mz": 1234.5678})
    doc = json.loads(got)
    assert doc["schema"] == "why-missing/1" and doc["case"] == "no_signal" and doc["files"] == len(idx)
    out = cli("flow", "missing", str(folder), "--mz", "1234.5678", "--samples", str(root / "samples.json"), "--json").stdout
    assert out.strip() == got


def test_a_table_row_is_found_by_the_wasm_and_the_cli_alike(built):
    root, idx, folder = built
    row = json.loads(cli("table", "row", str(folder / "series.mzfeat"), "--id", "1", "--samples", str(root / "samples.json")).stdout)
    mz = row["mz"]
    got = wasm(root, idx, {"mz": mz})
    out = cli("flow", "missing", str(folder), "--mz", repr(mz), "--samples", str(root / "samples.json"), "--json").stdout
    assert out.strip() == got
    assert json.loads(got)["row"] is not None


def test_the_detections_of_the_files_decide_alike_in_the_wasm_and_the_cli(built):
    """The isotope of row 1 is weak: only the detections say the floor they ran with."""
    root, idx, folder = built
    dets = []
    for f in idx:
        dets.append(str(folder / (Path(f).stem + ".mzfeatf")))
        Path(dets[-1]).write_bytes((root / "series" / (Path(f).name + ".mzfeatf")).read_bytes())
    row = json.loads(cli("table", "row", str(folder / "series.mzfeat"), "--id", "1", "--samples", str(root / "samples.json")).stdout)
    mz = row["mz"] + 1.00336
    got = wasm(root, idx, {"mz": mz}, dets)
    out = cli("flow", "missing", str(folder), "--mz", repr(mz), "--samples", str(root / "samples.json"), "--json").stdout
    assert out.strip() == got
    assert json.loads(got)["case"] == "below_floor" and json.loads(wasm(root, idx, {"mz": mz}))["case"] == "undecided"
