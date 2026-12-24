"""prov/1 of a run over two unit-resolution files whose detection estimates its own mass defect: the browser's record (`flow_job_meta` of the feature .wasm per file, then
`record_prov` of the rotte .wasm, through Node) is the `prov.json` of `mzlab-cli flow run` byte for byte, apart from what only the CLI writes (modules, commit, citation) and the
times, and both hold one entry per file under `by_file` (the first file used to stand for the series). Skipped without cargo, wasm-bindgen or node on a local machine, never in CI."""
import json
import sys
from pathlib import Path

import numpy as np
import pytest
from cargo_util import cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
ROOTS = ["d10", "d40"]


def series(path: Path, defect: float, seed: int):
    """Centroid Q1 scans of unit-resolution ions at an integer plus `defect`, with the baseline peaks at the same fractional mass."""
    from dati_sintetici import _spec, _write
    rng = np.random.default_rng(seed)
    specs = []
    for i, rt in enumerate(0.5 + 0.05 * np.arange(200)):
        mz = [200.0 + 37.0 * k + defect + rng.normal(0, 0.003) for k in range(4)] + [110.0 + 9.0 * j + defect + rng.normal(0, 0.003) for j in range(30)]
        it = [2.0e5 * np.exp(-0.5 * ((rt - c) / 0.1) ** 2) + 800.0 for c in (4.0, 5.0, 6.0, 7.0)] + list(900 + 40 * rng.integers(0, 11, 30))
        o = np.argsort(mz)
        specs.append(_spec(i, rt, np.array(mz)[o], np.array(it, dtype=float)[o], filt="+ p ESI Q1MS [100.000-400.000]"))
    _write(path, specs, [])


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    d = tmp_path_factory.mktemp("provest")
    data = d / "data"
    data.mkdir()
    for root, defect, seed in zip(ROOTS, (0.10, 0.40), (1, 2)):
        series(data / (root + ".mzML"), defect, seed)
    plan = {"format": "mzflow/2", "inputs": [{"name": r + ".mzML", "type": "raw"} for r in ROOTS],
            "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + r + ".mzML" for r in ROOTS]}},
                      {"id": "det", "step": "features.detect@3", "in": {"index": ["idx.index"]}}]}
    (d / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(d / "plan.json"), "--in", str(data), "--out", str(d / "out"))
    (d / "registry.json").write_text(cli("flow", "steps", "--json").stdout, encoding="utf-8")
    feat = d / "feat"
    rotte = d / "rotte"
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(feat), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm")))
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(rotte), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-rotte-wasm")))
    return d


def untimed(doc):
    """The record without what only the CLI writes (modules, commit, citation) and the declared fields that change from run to run."""
    for key in ("modules", "commit", "citation"):
        doc.pop(key, None)
    for key in ("agent", "started", "finished"):
        doc.pop(key, None)
    for a in doc["activity"].values():
        for key in ("ms", "heap_peak_bytes"):
            a.pop(key, None)
    return doc


def test_the_page_and_flow_run_write_the_same_record_with_one_entry_per_file(built):
    native = json.loads((built / "out" / "prov.json").read_text(encoding="utf-8"))
    cmd = ["node", str(ROOT / "tests" / "flow_prov_estimates_node.js"), str(built / "feat"), str(built / "rotte"), str(built / "out" / "plan.json"),
           str(built / "registry.json"), str(built / "out"), *ROOTS]
    page = json.loads(run(*cmd).stdout)
    for doc in (native, page):
        by_file = doc["activity"]["det"]["by_file"]["mass_defect"]
        assert [e["file"] for e in by_file] == [r + ".mzML" for r in ROOTS]
        assert abs(by_file[0]["value"] - 0.10) < 0.01 and abs(by_file[1]["value"] - 0.40) < 0.01
        assert "mass_defect" not in doc["activity"]["det"]["params"]
        # each value is proved on the file it stands beside, not on the first file of the series
        assert [e["proof"] for e in by_file] == ["profile of the file it detects"] * len(ROOTS)
    assert json.dumps(untimed(page)["activity"], sort_keys=False) == json.dumps(untimed(native)["activity"], sort_keys=False)
