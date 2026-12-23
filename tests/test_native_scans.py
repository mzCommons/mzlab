"""A click on the TIC of a maker's file before its index (`NativeScans`, kept open by the worker of tic-nativo.js): any scan in any order, the bytes of a new opening
(`native_early_scan`, whose points are those of the index: crates/mzlab-core/tests/early_scan.rs). Synthetic SCIEX pairs of tools/wiff_riferimento.py."""
import json
import subprocess
import sys
from pathlib import Path

import pytest
from cargo_util import build, run, wasm_leg, with_sciex

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    d = tmp_path_factory.mktemp("native_scans")
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), "target/wasm32-unknown-unknown/release/mzlab_wasm.wasm")
    with_sciex(d)   # the engine has no .wiff reader: the `sciex` module opens the pair
    subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_riferimento.py"), str(d / "ref")], check=True, capture_output=True)
    return d


@pytest.mark.parametrize("name, scans", [("totale", 3), ("ida", 9)])
def test_a_kept_reader_gives_any_scan_the_bytes_of_a_new_opening(work, name, scans):
    ref = work / "ref"
    p = subprocess.run(["node", str(ROOT / "tests" / "native_scans_node.js"), str(work / "pkg"), "0", str(ref / f"{name}.wiff"), str(ref / f"{name}.wiff.scan")],
                       cwd=ROOT, capture_output=True, encoding="utf-8", check=False)
    assert p.returncode == 0, p.stderr[-2000:]
    assert json.loads(p.stdout) == {"scans": scans, "same": scans + 1, "outside": "err.scan.outside", "near": 0}
