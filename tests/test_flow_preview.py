"""`mzlab-cli flow preview` (`flowpreview/1`, the Preview box of Flow) on invented Orbitrap-like series: the total signal, the parent along the time, the
changes between two times and the file that differs in a group of replicates. Every number is invented."""
import json
import sys
from pathlib import Path

import pytest
import subprocess

from cargo_util import cli, cli_argv

ROOT = Path(__file__).resolve().parents[1]
PARENT = 301.1234
PRODUCT = 417.2222


def features(parent: float, product: float, extra: float = 0.0):
    """Forty ions in every file (the scale and the floor read them), the parent, a product that appears and, in a file that differs, ions of its own."""
    base = [(150.0 + 17.31 * i, 1.0 + (i % 9) * 0.9, 0.08, 3.0e5 + (i % 5) * 2.0e5) for i in range(40)]
    out = base + [(PARENT, 6.0, 0.08, parent), (PRODUCT, 7.5, 0.08, product)]
    out += [(500.0 + 9.13 * i, 1.0 + (i % 9), 0.08, extra) for i in range(30)]
    return out


@pytest.fixture(scope="module")
def series(tmp_path_factory):
    np = pytest.importorskip("numpy")
    sys.path.insert(0, str(ROOT / "tools"))
    import dati_sintetici as d

    out = tmp_path_factory.mktemp("preview")
    spec = {"t0": features(4.0e6, 0.0), "t0b": features(4.0e6, 0.0), "t0c": features(4.0e6, 0.0), "t30": features(1.0e6, 3.0e6), "t0odd": features(4.0e6, 0.0, 2.0e6)}
    for i, (name, f) in enumerate(spec.items()):
        d.hr_series(out / f"{name}.mzML", np.random.default_rng(10 + i), f, rt_end=10.0)
    return out


def run(series, *args):
    r = cli("flow", "preview", *[str(series / a) if a.endswith(".mzML") else a for a in args])
    assert r.returncode == 0, r.stderr
    return json.loads(r.stdout)


def test_the_parent_goes_down_and_the_signal_is_a_number_per_file(series):
    p = run(series, "parent", "t0.mzML", "t30.mzML", "--mz", str(PARENT))
    h = [f["height"] for f in p["files"]]
    assert h[0] > 2.5 * h[1] > 0
    assert abs(p["rt"] - 6.0) < 0.3
    s = run(series, "signal", "t0.mzML", "t30.mzML")
    assert [f["k"] for f in s["files"]] == [0, 1] and all(f["signal"] > 0 for f in s["files"])


def test_the_new_product_is_found_against_the_first_time_and_replicates_have_no_change(series):
    c = run(series, "changes", "t30.mzML", "t0.mzML")
    assert c["hr"] is True and c["new"]["blobs"] >= 1
    top = c["new"]["top"][0]
    assert abs(top["mz"] - PRODUCT) < 0.01 and abs(top["rt"] - 7.5) < 0.3
    same = run(series, "changes", "t0b.mzML", "t0.mzML")
    assert same["new"]["blobs"] == 0 and same["gone"]["blobs"] == 0


def test_the_gone_side_holds_what_only_the_reference_has(series):
    c = run(series, "changes", "t0.mzML", "t30.mzML")
    assert c["gone"]["blobs"] >= 1 and any(abs(b["mz"] - PRODUCT) < 0.01 for b in c["gone"]["top"])


def test_the_file_that_differs_in_a_group_of_replicates_is_told(series):
    g = run(series, "group", "t0.mzML", "t0b.mzML", "t0c.mzML", "t0odd.mzML")
    assert [f["odd"] for f in g["files"]] == [False, False, False, True]


def test_usage_errors_exit_2(series):
    for args in (["changes", "t0.mzML"], ["parent", "t0.mzML"], ["group", "t0.mzML", "t0b.mzML"], ["nothing", "t0.mzML"]):
        r = subprocess.run(cli_argv("flow", "preview", *[str(series / a) if a.endswith(".mzML") else a for a in args]), capture_output=True, text=True)
        assert r.returncode == 2
