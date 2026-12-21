"""Flow plan compiler: the flowplan .wasm (`flow_facts`, `flow_auto`, through Node) gives the bytes of `mzlab-cli flow auto --json` on the anonymous example files, for
several presets, a file order, an edit (`--set`) and a library. Skipped without cargo, wasm-bindgen or node."""
import hashlib
import json
import subprocess
from pathlib import Path

import pytest
from cargo_util import cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
EX = ROOT / "mzlab" / "web" / "esempi"

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("flowplan")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-flowplan-wasm")))
    steps = d / "steps.json"
    steps.write_text(cli("flow", "steps", "--json").stdout, encoding="utf-8")
    return d


def lenient(*a):
    """`flow auto` exits 1 or 3 when nothing is planned or a plan fails the check: the bytes are still the answer."""
    return subprocess.run(a, cwd=ROOT, capture_output=True, encoding="utf-8")


def infos(tmp_path, names):
    out = []
    for n in names:
        f = tmp_path / (n + ".info.json")
        f.write_text(cli("file", "info", "--json", str(EX / n)).stdout, encoding="utf-8")
        out.append({"path": str(EX / n), "info": str(f)})
    return out


CASES = [
    (["FullScan-0min.mzML", "FullScan-5min.mzML", "FullScan-10min.mzML"], "auto", [], None),
    (["FullScan-10min.mzML", "FullScan-0min.mzML", "FullScan-5min.mzML"], "auto", [], None),
    (["HRMS-0min.mzML", "HRMS-10min.mzML"], "auto", [], None),
    (["MRM-Sample-0min.mzML", "MRM-Sample-10min.mzML"], "mrm", [], None),
    (["FullScan-0min.mzML", "HRMS-0min.mzML", "GC-EI.mzML"], "auto", [], None),
    (["FullScan-0min.mzML", "FullScan-5min.mzML"], "q1", ["det.max_gap=2"], None),
    (["HRMS-0min.mzML", "HRMS-10min.mzML"], "hrms", [], "FullScan-0min.mzML"),
]


@pytest.mark.parametrize("names,preset,sets,lib", CASES)
def test_wasm_and_cli_give_the_same_bytes(pkg, tmp_path, names, preset, sets, lib):
    files = infos(tmp_path, names)
    args = ["flow", "auto", "--json", "--dry-run", "--preset", preset, *[x for s in sets for x in ("--set", s)], *(["--lib", str(EX / lib)] if lib else []), *[str(EX / n) for n in names]]
    want = cli(*args, runner=lenient).stdout
    libs = [{"name": lib, "sha256": hashlib.sha256((EX / lib).read_bytes()).hexdigest(), "bytes": (EX / lib).stat().st_size}] if lib else []
    job = tmp_path / "job.json"
    job.write_text(json.dumps({"files": files, "preset": preset, "libraries": libs, "sets": sets, "steps": str(pkg / "steps.json")}), encoding="utf-8")
    got = run("node", str(ROOT / "tests" / "flowplan_node.js"), str(pkg / "pkg"), str(job)).stdout
    assert got == want
    assert want.startswith('{"schema":"flowauto/1"')
